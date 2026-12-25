//! `appicon.json`, beside the app's `nsh.json`: its alternate icons by name.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, bail};
use serde::Deserialize;

use crate::name;

pub const FILE: &str = "appicon.json";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    icons: BTreeMap<String, Icon>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Icon {
    /// One PNG for both systems.
    All(PathBuf),
    Platforms(Platforms),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Platforms {
    ios: Option<PathBuf>,
    android: Option<Android>,
}

/// An icon of Android, in the forms `nsh.json`'s `icon` has.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Android {
    Image(PathBuf),
    Adaptive(Adaptive),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adaptive {
    pub foreground: PathBuf,
    /// `#RRGGBB`, or a PNG.
    pub background: String,
    pub monochrome: Option<PathBuf>,
}

/// The app's alternate icons on each system. Paths are relative to `dir`.
#[derive(Debug)]
pub struct Config {
    pub dir: PathBuf,
    pub ios: Vec<(String, PathBuf)>,
    pub android: Vec<(String, Android)>,
}

impl Config {
    pub fn read(dir: &Path) -> anyhow::Result<Self> {
        let path = dir.join(FILE);
        let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        let file: File = serde_json::from_str(&text).with_context(|| format!("read {}", path.display()))?;
        let mut config = Config { dir: dir.to_owned(), ios: Vec::new(), android: Vec::new() };
        for (name, icon) in file.icons {
            if !name::is_valid(&name) {
                bail!("{FILE}: `{name}` is no icon name: use ASCII letters, digits, `-` and `_`");
            }
            // The name nsh gives the app's own icon in the asset catalog.
            if name.eq_ignore_ascii_case("AppIcon") {
                bail!("{FILE}: `{name}` is the app's own icon: give the alternate one another name");
            }
            let (ios, android) = match icon {
                Icon::All(path) => (Some(path.clone()), Some(Android::Image(path))),
                Icon::Platforms(Platforms { ios, android }) => (ios, android),
            };
            config.ios.extend(ios.map(|path| (name.clone(), path)));
            config.android.extend(android.map(|icon| (name.clone(), icon)));
        }
        Ok(config)
    }
}
