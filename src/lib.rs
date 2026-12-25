//! The app's icon, for Native Shell apps. nsh sets the icon once, from
//! `nsh.json`, and has no call that changes it: on macOS the running app is
//! given a picture, on iOS and Android the system is asked for one of the
//! app's alternate icons. TSX imports the module as `nsh-appicon`; its TypeScript declarations
//! are generated from these signatures into `.nsh/types/nsh-appicon.d.ts`.

pub mod alternate;
pub mod icon;
pub mod name;

use nsh_core::prelude::*;
use tokio::sync::oneshot;

/// What the module exports to TSX.
#[native_module("nsh-appicon")]
fn native(registry: &mut Registry) {
    registry.module::<AppIcon>();
}

/// The app's icon: the Dock's and the app switcher's on macOS, the home screen's on iOS and Android.
#[module]
pub struct AppIcon;

#[module]
impl AppIcon {
    /// Shows `image` (the bytes of a PNG) as the app's icon until the app
    /// quits. Rejects with a fixed text when it is not an image, or where the
    /// system has no such icon; the icon shown stays then.
    pub async fn set(image: Vec<u8>) -> Result<(), String> {
        run_on_main_thread(move || icon::set(&image))
            .await
            .unwrap_or(Err(icon::UNAVAILABLE))
            .map_err(String::from)
    }

    /// iOS and Android: the name of the alternate icon the system shows, `null` for the
    /// app's own. Rejects with a fixed text elsewhere.
    pub async fn chosen() -> Result<Option<String>, String> {
        run_on_main_thread(alternate::chosen)
            .await
            .unwrap_or(Err(alternate::UNAVAILABLE))
            .map_err(String::from)
    }

    /// iOS and Android: makes the alternate icon `name` the app's, `null` its own. Resolves
    /// when the system has changed it; rejects with a fixed text when the system
    /// refuses, and the icon shown stays then. iOS tells the person itself. On
    /// Android the change from the app's own icon shows once the person leaves the app.
    pub async fn choose(name: Option<String>) -> Result<(), String> {
        let (answer, told) = oneshot::channel();
        run_on_main_thread(move || {
            alternate::choose(
                name.as_deref(),
                Box::new(move |result| {
                    let _ = answer.send(result);
                }),
            );
        })
        .await
        .map_err(|_| String::from(alternate::UNAVAILABLE))?;
        told.await
            .unwrap_or(Err(alternate::UNAVAILABLE))
            .map_err(String::from)
    }
}
