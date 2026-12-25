//! Android: an Android library (`.aar`) with an `<activity-alias>` per icon, which nsh merges into the app's package.
//!
//! nsh writes the `LAUNCHER` filter on its own activity. An icon is chosen by enabling its alias and disabling that
//! activity, whose other filters (links, shared files) then answer nothing, so every alias has them too.

use std::{
    fmt::Write as _,
    fs,
    io::{Cursor, Write as _},
    path::Path,
};

use anyhow::{Context as _, bail};
use nsh_core::{file_type::file_types_from_json, url_scheme::AppLinks};
use serde_json::Value;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    config::{Adaptive, Android, Config},
    name, picture,
};

/// Where the library goes in the app, unless `--out` says otherwise.
pub const LIBRARY: &str = "android/nsh-appicon.aar";

/// The densities of an adaptive icon's layers, 108 dp wide, as nsh makes the app's own.
const LAYERS: [(&str, u32); 5] = [("mdpi", 108), ("hdpi", 162), ("xhdpi", 216), ("xxhdpi", 324), ("xxxhdpi", 432)];

/// The library's files, by path.
type Files = Vec<(String, Vec<u8>)>;

/// Writes the library of the app's icons to `out`.
pub fn write(config: &Config, out: &Path) -> anyhow::Result<()> {
    if config.android.is_empty() {
        bail!("{} has no icon for Android", crate::config::FILE);
    }
    let app = read_app(&config.dir)?;
    let bytes = archive(&files(config, &app)?)?;
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(out, bytes).with_context(|| format!("write {}", out.display()))
}

/// Whether the app's `nsh.json` lists the library at `path`, relative to it.
pub fn is_listed(dir: &Path, path: &str) -> anyhow::Result<bool> {
    let app = read_app(dir)?;
    Ok(app["android"]["libraries"].as_array().is_some_and(|libraries| {
        libraries.iter().filter_map(Value::as_str).any(|listed| listed.trim_start_matches("./") == path)
    }))
}

fn read_app(dir: &Path) -> anyhow::Result<Value> {
    let path = dir.join("nsh.json");
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("read {}", path.display()))
}

fn files(config: &Config, app: &Value) -> anyhow::Result<Files> {
    let mut files = Vec::new();
    let mut symbols = Vec::new();
    let mut aliases = String::new();
    let filters = filters(app);
    for (index, (name, icon)) in config.android.iter().enumerate() {
        // A resource's name has lower case only, where two icons' names could meet.
        let resource = format!("nsh_appicon_{index}");
        match icon {
            Android::Image(path) => {
                files.push((format!("res/mipmap-xxxhdpi/{resource}.png"), picture::png(&config.dir.join(path), 192)?));
            }
            Android::Adaptive(icon) => adaptive(&config.dir, &resource, icon, &mut files, &mut symbols)
                .with_context(|| format!("the icon `{name}`"))?,
        }
        symbols.push(("mipmap", resource.clone()));
        write!(
            aliases,
            r#"
        <activity-alias android:name="{alias}" android:targetActivity="com.longbridge.nsh.AppActivity"
            android:enabled="false" android:exported="true" android:icon="@mipmap/{resource}">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>{filters}
        </activity-alias>"#,
            alias = name::alias(name),
        )?;
    }
    let manifest = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="io.github.hisea.nsh_appicon.icons">
    <application>{aliases}
    </application>
</manifest>
"#
    );
    files.push(("AndroidManifest.xml".into(), manifest.into_bytes()));
    // The ids are settled when the app is linked; nsh reads the types and names.
    let symbols: String = symbols
        .iter()
        .enumerate()
        .map(|(index, (kind, name))| format!("int {kind} {name} 0x{:08x}\n", 0x7f01_0000 + index))
        .collect();
    files.push(("R.txt".into(), symbols.into_bytes()));
    Ok(files)
}

/// The resources of an adaptive icon, named `resource` and `resource_<layer>`.
fn adaptive(
    dir: &Path,
    resource: &str,
    icon: &Adaptive,
    files: &mut Files,
    symbols: &mut Vec<(&'static str, String)>,
) -> anyhow::Result<()> {
    let mut layers = vec![("foreground", dir.join(&icon.foreground))];
    let background = if let Some(color) = icon.background.strip_prefix('#') {
        if color.len() != 6 || !color.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            bail!("its background `{}` is no color: write `#RRGGBB`, or a PNG's path", icon.background);
        }
        let name = format!("{resource}_background");
        files.push((
            format!("res/values/{name}.xml"),
            format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <color name=\"{name}\">#{color}</color>\n</resources>\n"
            )
            .into_bytes(),
        ));
        symbols.push(("color", name.clone()));
        format!("@color/{name}")
    } else {
        layers.push(("background", dir.join(&icon.background)));
        format!("@mipmap/{resource}_background")
    };
    let mut monochrome = String::new();
    if let Some(path) = &icon.monochrome {
        layers.push(("monochrome", dir.join(path)));
        monochrome = format!("\n    <monochrome android:drawable=\"@mipmap/{resource}_monochrome\" />");
    }
    for (layer, path) in layers {
        for (density, size) in LAYERS {
            files.push((format!("res/mipmap-{density}/{resource}_{layer}.png"), picture::png(&path, size)?));
        }
        symbols.push(("mipmap", format!("{resource}_{layer}")));
    }
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="{background}" />
    <foreground android:drawable="@mipmap/{resource}_foreground" />{monochrome}
</adaptive-icon>
"#
    );
    files.push((format!("res/mipmap-anydpi-v26/{resource}.xml"), xml.into_bytes()));
    Ok(())
}

/// The intent filters nsh gives its activity for `app` (its `nsh.json`), besides the launcher's: the links the app
/// opens and the files it is given.
fn filters(app: &Value) -> String {
    let filter = |verify: &str, action: &str, rest: &str| {
        format!(
            r#"
            <intent-filter{verify}>
                <action android:name="android.intent.action.{action}" />
                <category android:name="android.intent.category.DEFAULT" />{rest}
            </intent-filter>"#
        )
    };
    let data = |attribute: &str, value: &str| {
        format!("\n                <data android:{attribute}=\"{}\" />", escaped(value))
    };
    const BROWSABLE: &str = "\n                <category android:name=\"android.intent.category.BROWSABLE\" />";

    let mut out = String::new();
    let links = AppLinks::from_json(app);
    if !links.schemes().is_empty() {
        let schemes: String = links.schemes().iter().map(|scheme| data("scheme", scheme)).collect();
        out += &filter("", "VIEW", &format!("{BROWSABLE}{schemes}"));
    }
    for link in links.web() {
        let mut rest = format!("{BROWSABLE}{}{}", data("scheme", "https"), data("host", link.host()));
        for path in link.paths() {
            rest += &match path.strip_suffix('*') {
                Some(start) => data("pathPrefix", start),
                None => data("path", path),
            };
        }
        out += &filter(" android:autoVerify=\"true\"", "VIEW", &rest);
    }
    let mut types: Vec<String> = Vec::new();
    for mime in file_types_from_json(&app["fileTypes"]).into_iter().flat_map(|kind| kind.mime_types) {
        if !types.contains(&mime) {
            types.push(mime);
        }
    }
    if !types.is_empty() {
        let types: String = types.iter().map(|mime| data("mimeType", mime)).collect();
        out += &filter("", "SEND", &types);
        out += &filter("", "SEND_MULTIPLE", &types);
        out += &filter("", "VIEW", &format!("{}{types}", data("scheme", "content")));
    }
    out
}

fn escaped(value: &str) -> String {
    value.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;")
}

/// The files as an archive, the same bytes for the same files.
fn archive(files: &Files) -> anyhow::Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (path, bytes) in files {
        zip.start_file(path.as_str(), options)?;
        zip.write_all(bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_alias_answers_what_the_activity_answers() {
        assert_eq!(filters(&json!({})), "");
        let filters = filters(&json!({
            "schemes": ["notes"],
            "links": [{ "host": "example.com", "paths": ["/notes/*"] }],
            "fileTypes": [{ "name": "Text", "extensions": ["txt"], "mimeTypes": ["text/plain"] }],
        }));
        for part in [
            r#"<data android:scheme="notes" />"#,
            r#"<intent-filter android:autoVerify="true">"#,
            r#"<data android:host="example.com" />"#,
            r#"<data android:pathPrefix="/notes/" />"#,
            r#"android.intent.action.SEND" />"#,
            r#"android.intent.action.SEND_MULTIPLE" />"#,
            r#"<data android:mimeType="text/plain" />"#,
        ] {
            assert!(filters.contains(part), "{part} in {filters}");
        }
        assert_eq!(filters.matches("<intent-filter").count(), 5);
    }

    #[test]
    fn a_library_has_an_alias_and_a_picture_for_each_icon() {
        let dir = tempfile::tempdir().unwrap();
        image::RgbaImage::new(64, 64).save(dir.path().join("a.png")).unwrap();
        let config = Config {
            dir: dir.path().to_owned(),
            ios: Vec::new(),
            android: vec![
                ("paper-dark".into(), Android::Image("a.png".into())),
                (
                    "Sunset".into(),
                    Android::Adaptive(Adaptive {
                        foreground: "a.png".into(),
                        background: "#FF8800".into(),
                        monochrome: Some("a.png".into()),
                    }),
                ),
            ],
        };
        let files = files(&config, &json!({})).unwrap();
        let text = |path: &str| {
            let (_, bytes) = files.iter().find(|(have, _)| have == path).expect(path);
            String::from_utf8(bytes.clone()).unwrap()
        };
        let manifest = text("AndroidManifest.xml");
        assert!(manifest.contains(&name::alias("paper-dark")) && manifest.contains(&name::alias("Sunset")));
        assert!(text("res/values/nsh_appicon_1_background.xml").contains("#FF8800"));
        assert!(text("res/mipmap-anydpi-v26/nsh_appicon_1.xml").contains("@mipmap/nsh_appicon_1_monochrome"));
        // Each picture and color is a symbol, which nsh asks of a library with resources.
        for name in ["mipmap nsh_appicon_0", "mipmap nsh_appicon_1", "color nsh_appicon_1_background"] {
            assert!(text("R.txt").contains(&format!("int {name} 0x")), "{name}");
        }
        let picture = &files.iter().find(|(path, _)| path.ends_with("xxxhdpi/nsh_appicon_0.png")).unwrap().1;
        assert_eq!(image::load_from_memory(picture).unwrap().width(), 192);
        assert_eq!(archive(&files).unwrap(), archive(&files).unwrap());
    }
}
