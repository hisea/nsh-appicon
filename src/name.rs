//! The Android component that stands for an alternate icon: an `<activity-alias>` whose class name holds the icon's.
//! `nsh-appicon-pack` writes the aliases with these names and the module looks for them, so both build this file.

/// What the class name of every icon's alias starts with.
pub const PREFIX: &str = "io.github.hisea.nsh_appicon.Icon_";

/// Whether an icon may have this name: ASCII letters, digits, `-` and `_`, which both systems take.
pub fn is_valid(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// The class name of the icon's alias. A class name has no `-`, so it is written `_2d`, and `_` is written `__`.
pub fn alias(name: &str) -> String {
    format!("{PREFIX}{}", name.replace('_', "__").replace('-', "_2d"))
}

/// The icon whose alias has this class name; `None` for any other component.
#[allow(dead_code, reason = "the tool only writes aliases")]
pub fn of_alias(class: &str) -> Option<String> {
    let mut rest = class.strip_prefix(PREFIX)?;
    let mut name = String::new();
    while let Some(at) = rest.find('_') {
        name.push_str(&rest[..at]);
        let escape = &rest[at + 1..];
        let (written, after) = match escape.strip_prefix('_') {
            Some(after) => ('_', after),
            None => ('-', escape.strip_prefix("2d")?),
        };
        name.push(written);
        rest = after;
    }
    name.push_str(rest);
    is_valid(&name).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_holds_the_name_of_its_icon() {
        for name in ["Sunset", "paper-dark", "a_b", "a_2d", "-", "_", "a--b__c", "7"] {
            assert!(is_valid(name));
            let class = alias(name);
            assert!(!class.contains('-'), "{class}");
            assert_eq!(of_alias(&class).as_deref(), Some(name));
        }
        assert_eq!(alias("paper-dark"), "io.github.hisea.nsh_appicon.Icon_paper_2ddark");
    }

    #[test]
    fn other_components_are_no_icons() {
        for class in ["com.longbridge.nsh.AppActivity", PREFIX, "io.github.hisea.nsh_appicon.Icon_a_x"] {
            assert_eq!(of_alias(class), None, "{class}");
        }
        for name in ["", "a b", "a.b", "é"] {
            assert!(!is_valid(name));
        }
    }
}
