//! iOS: the app's alternate icons in the asset catalog nsh compiles.
//!
//! nsh packs one icon and refuses `CFBundleIcons` in `ios.infoPlist`. It compiles that icon with `xcrun actool`, found
//! on `PATH`, merges the `Info.plist` entries actool writes and signs afterwards. So nsh is run with this program first
//! on `PATH` as `xcrun`: it adds the alternate icons to the catalog, names them to actool and passes every other call
//! on. Nothing changes after signing. A packaged app is then looked into, and one that lacks an icon is an error.

use std::{
    collections::BTreeSet,
    env,
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use anyhow::{Context as _, bail};
use serde_json::Value;

use crate::{config::Config, exit_code, picture};

const XCRUN: &str = "/usr/bin/xcrun";
/// The app's directory, for the stand-in.
const APP_ENV: &str = "NSH_APPICON_APP";
/// The file the stand-in writes the path of the app to, once its icons are compiled.
const ADDED_ENV: &str = "NSH_APPICON_ADDED";

/// One picture of 1024 points, from which actool makes every size: as nsh writes the app's own.
const CONTENTS: &str = r#"{"images":[{"filename":"icon.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"nsh-appicon","version":1}}"#;

/// Runs `nsh` with `args`, its iOS apps with the icons of `config`.
pub fn nsh(config: &Config, args: &[OsString], packages: bool) -> anyhow::Result<ExitCode> {
    let dir = tempfile::tempdir()?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(env::current_exe()?, dir.path().join("xcrun"))?;
    let added = dir.path().join("added");
    let path = env::var_os("PATH").unwrap_or_default();
    let path = env::join_paths(std::iter::once(dir.path().to_owned()).chain(env::split_paths(&path)))?;
    let status = Command::new("nsh")
        .args(args)
        .env("PATH", path)
        .env(APP_ENV, fs::canonicalize(&config.dir)?)
        .env(ADDED_ENV, &added)
        .status()
        .context("run nsh")?;
    if !status.success() || !packages {
        return Ok(exit_code(status));
    }
    // Never added: nsh compiles its icon another way than this expects.
    let Ok(app) = fs::read_to_string(&added) else {
        bail!("the alternate icons are not in the package, do not ship it: nsh did not compile an icon with `xcrun actool`");
    };
    let missing = missing(Path::new(&app), config)?;
    if !missing.is_empty() {
        bail!("{app} lacks {}: do not ship it", missing.join(", "));
    }
    Ok(ExitCode::SUCCESS)
}

/// Whether this process was started as the stand-in `xcrun`.
pub fn is_stand_in(program: &OsStr) -> bool {
    Path::new(program).file_name() == Some(OsStr::new("xcrun")) && env::var_os(APP_ENV).is_some()
}

/// The stand-in `xcrun`.
pub fn xcrun(args: &[OsString]) -> anyhow::Result<ExitCode> {
    let Some(call) = IconCall::of(args) else {
        return Ok(exit_code(Command::new(XCRUN).args(args).status()?));
    };
    let config = Config::read(Path::new(&env::var_os(APP_ENV).context("no app")?))?;
    let mut command = Command::new(XCRUN);
    command.arg("actool");
    for (name, path) in &config.ios {
        let set = call.catalog.join(format!("{name}.appiconset"));
        fs::create_dir_all(&set)?;
        fs::write(set.join("icon.png"), picture::png(&config.dir.join(path), 1024)?)?;
        fs::write(set.join("Contents.json"), CONTENTS)?;
        command.args(["--alternate-app-icon", name]);
    }
    let status = command.args(&args[1..]).status()?;
    if status.success()
        && let Some(added) = env::var_os(ADDED_ENV)
    {
        fs::write(added, std::path::absolute(call.app)?.to_str().context("the app's path is not UTF-8")?)?;
    }
    Ok(exit_code(status))
}

/// A call of `actool` that compiles an iOS app's icon.
#[derive(Debug, PartialEq)]
struct IconCall {
    /// The app the catalog is compiled into.
    app: PathBuf,
    catalog: PathBuf,
}

impl IconCall {
    /// `None` for any other call of `xcrun`.
    fn of(args: &[OsString]) -> Option<Self> {
        let after = |flag: &str| args.iter().position(|arg| arg == flag).and_then(|at| args.get(at + 1));
        if args.first()? != "actool" || after("--app-icon").is_none() {
            return None;
        }
        if !matches!(after("--platform")?.to_str()?, "iphoneos" | "iphonesimulator") {
            return None;
        }
        let catalog = args.iter().map(Path::new).find(|arg| arg.extension() == Some(OsStr::new("xcassets")))?;
        Some(Self { app: after("--compile")?.into(), catalog: catalog.to_owned() })
    }
}

/// What the packaged `app` lacks of its alternate icons.
fn missing(app: &Path, config: &Config) -> anyhow::Result<Vec<String>> {
    let info = plist::Value::from_file(app.join("Info.plist"))
        .with_context(|| format!("read the Info.plist of {}", app.display()))?;
    let output = Command::new(XCRUN).args(["assetutil", "--info"]).arg(app.join("Assets.car")).output()?;
    if !output.status.success() {
        bail!("assetutil: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    let catalog: Vec<Value> = serde_json::from_slice(&output.stdout).context("read what assetutil wrote")?;
    let pictures: BTreeSet<&str> = catalog.iter().filter_map(|entry| entry["Name"].as_str()).collect();
    let names = config.ios.iter().map(|(name, _)| name.as_str());
    Ok(lacking(&info, &pictures, names))
}

fn lacking<'a>(
    info: &plist::Value,
    pictures: &BTreeSet<&str>,
    names: impl Iterator<Item = &'a str> + Clone,
) -> Vec<String> {
    let mut missing = Vec::new();
    // iPhone and iPad have an entry of their own.
    for key in ["CFBundleIcons", "CFBundleIcons~ipad"] {
        let alternates = info
            .as_dictionary()
            .and_then(|info| info.get(key)?.as_dictionary()?.get("CFBundleAlternateIcons")?.as_dictionary());
        for name in names.clone() {
            if !alternates.is_some_and(|icons| icons.contains_key(name)) {
                missing.push(format!("`{name}` in {key}"));
            }
        }
    }
    missing.extend(names.filter(|name| !pictures.contains(name)).map(|name| format!("`{name}` in Assets.car")));
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<OsString> {
        line.split(' ').map(OsString::from).collect()
    }

    #[test]
    fn only_the_call_that_compiles_an_ios_icon_is_changed() {
        let call = "actool --compile out/A.app --platform iphoneos --app-icon AppIcon work/Assets.xcassets";
        assert_eq!(
            IconCall::of(&args(call)),
            Some(IconCall { app: "out/A.app".into(), catalog: "work/Assets.xcassets".into() })
        );
        for other in [
            call.replace("iphoneos", "macosx"),
            call.replace("--app-icon AppIcon ", ""),
            call.replace("actool", "assetutil"),
            "--sdk iphoneos --show-sdk-path".into(),
        ] {
            assert_eq!(IconCall::of(&args(&other)), None, "{other}");
        }
    }

    #[test]
    fn an_icon_missing_anywhere_is_named() {
        let mut alternates = plist::Dictionary::new();
        alternates.insert("Sunset".into(), plist::Dictionary::new().into());
        let mut icons = plist::Dictionary::new();
        icons.insert("CFBundleAlternateIcons".into(), alternates.into());
        let mut info = plist::Dictionary::new();
        info.insert("CFBundleIcons".into(), icons.into());
        let mut info = plist::Value::from(info);
        let names = ["Sunset"].into_iter();
        assert_eq!(lacking(&info, &BTreeSet::new(), names.clone()), [
            "`Sunset` in CFBundleIcons~ipad",
            "`Sunset` in Assets.car"
        ]);
        let info = info.as_dictionary_mut().unwrap();
        info.insert("CFBundleIcons~ipad".into(), info["CFBundleIcons"].clone());
        assert!(lacking(&info.clone().into(), &BTreeSet::from(["Sunset"]), names).is_empty());
    }
}
