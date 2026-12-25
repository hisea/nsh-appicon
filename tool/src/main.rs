//! Packages a Native Shell app with the alternate icons `nsh-appicon` chooses from.

mod android;
mod config;
mod ios;
#[path = "../../src/name.rs"]
mod name;
mod picture;

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus},
};

use anyhow::{Context as _, bail};

use config::Config;

const USAGE: &str = "\
Packages a Native Shell app with the alternate icons in its appicon.json.

  nsh-appicon-pack [--app <DIR>] nsh <ARGS>...
      Runs `nsh <ARGS>` with the icons, such as `nsh package --target ios`.
  nsh-appicon-pack [--app <DIR>] aar [--out <FILE>]
      Writes only the Android library that holds the icons
      (default: android/nsh-appicon.aar in the app).

  --app <DIR>   The directory of the app's nsh.json and appicon.json (default: the current one)";

fn main() -> ExitCode {
    let mut args = env::args_os();
    let program = args.next().unwrap_or_default();
    let args: Vec<OsString> = args.collect();
    let done = if ios::is_stand_in(&program) { ios::xcrun(&args) } else { run(&args) };
    done.unwrap_or_else(|error| {
        eprintln!("nsh-appicon-pack: {error:#}");
        ExitCode::FAILURE
    })
}

fn run(args: &[OsString]) -> anyhow::Result<ExitCode> {
    let (dir, args) = match args {
        [flag, dir, rest @ ..] if flag == "--app" => (PathBuf::from(dir), rest),
        _ => (PathBuf::from("."), args),
    };
    match args {
        [] => bail!("{USAGE}"),
        [help] if help == "--help" || help == "-h" => println!("{USAGE}"),
        [command, args @ ..] if command == "nsh" => return nsh(&Config::read(&dir)?, args),
        [command] if command == "aar" => write_library(&Config::read(&dir)?)?,
        [command, flag, out] if command == "aar" && flag == "--out" => {
            android::write(&Config::read(&dir)?, Path::new(out))?;
        }
        _ => bail!("unknown arguments\n\n{USAGE}"),
    }
    Ok(ExitCode::SUCCESS)
}

/// Runs `nsh` with the icons of the system its `--target` is.
fn nsh(config: &Config, args: &[OsString]) -> anyhow::Result<ExitCode> {
    let target = target(args).unwrap_or_default();
    if target.starts_with("ios") && !config.ios.is_empty() {
        return ios::nsh(config, args, args[0] == "package");
    }
    if target == "android" && !config.android.is_empty() {
        write_library(config)?;
    }
    Ok(exit_code(Command::new("nsh").args(args).status().context("run nsh")?))
}

/// Writes the Android library where the app's `nsh.json` has to list it.
fn write_library(config: &Config) -> anyhow::Result<()> {
    android::write(config, &config.dir.join(android::LIBRARY))?;
    if !android::is_listed(&config.dir, android::LIBRARY)? {
        bail!(
            "wrote {library}, which the app does not package yet: add it to nsh.json, \
             \"android\": {{ \"libraries\": [\"{library}\"] }}",
            library = android::LIBRARY
        );
    }
    Ok(())
}

fn target(args: &[OsString]) -> Option<&str> {
    args.iter().enumerate().find_map(|(at, arg)| match arg.to_str()? {
        "--target" => args.get(at + 1)?.to_str(),
        arg => arg.strip_prefix("--target="),
    })
}

fn exit_code(status: ExitStatus) -> ExitCode {
    let code = status.code().and_then(|code| u8::try_from(code).ok());
    ExitCode::from(code.unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_is_read_in_both_forms() {
        let target = |line: &str| {
            let args: Vec<OsString> = line.split(' ').map(OsString::from).collect();
            target(&args).map(str::to_owned)
        };
        assert_eq!(target("package --target ios --sign x").as_deref(), Some("ios"));
        assert_eq!(target("package --target=android").as_deref(), Some("android"));
        assert_eq!(target("package"), None);
    }
}
