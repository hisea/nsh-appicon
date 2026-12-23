//! `UIApplication`'s alternate icon: the icons an app is packaged with besides its own, by name.

/// Not iOS, or not on its main thread.
pub const UNAVAILABLE: &str = "the app's icon cannot be changed here";
/// The system did not take the name: the app has no such icon, or iOS refused the change.
pub const REFUSED: &str = "the system refused the icon";

/// What the system says once it has changed the icon, or has not.
pub type Done = Box<dyn FnOnce(Result<(), &'static str>)>;

/// The name of the alternate icon shown; `None` for the app's own. Main thread.
#[cfg(target_os = "ios")]
pub fn chosen() -> Result<Option<String>, &'static str> {
    let app = application()?;
    Ok(app.alternateIconName().map(|name| name.to_string()))
}

/// Asks the system for the icon of this name (`None`: the app's own). `done` is told once. iOS shows its own message
/// after a change. Main thread.
#[cfg(target_os = "ios")]
pub fn choose(name: Option<&str>, done: Done) {
    use std::cell::Cell;

    use block2::RcBlock;
    use objc2_foundation::{NSError, NSString};

    let app = match application() {
        Ok(app) => app,
        Err(unavailable) => return done(Err(unavailable)),
    };
    let done = Cell::new(Some(done));
    let handler = RcBlock::new(move |error: *mut NSError| {
        if let Some(done) = done.take() {
            done(if error.is_null() { Ok(()) } else { Err(REFUSED) });
        }
    });
    let name = name.map(NSString::from_str);
    app.setAlternateIconName_completionHandler(name.as_deref(), Some(&handler));
}

#[cfg(target_os = "ios")]
fn application() -> Result<objc2::rc::Retained<objc2_ui_kit::UIApplication>, &'static str> {
    let main_thread = objc2::MainThreadMarker::new().ok_or(UNAVAILABLE)?;
    Ok(objc2_ui_kit::UIApplication::sharedApplication(main_thread))
}

#[cfg(not(target_os = "ios"))]
pub fn chosen() -> Result<Option<String>, &'static str> {
    Err(UNAVAILABLE)
}

#[cfg(not(target_os = "ios"))]
pub fn choose(_name: Option<&str>, done: Done) {
    done(Err(UNAVAILABLE));
}

#[cfg(all(test, not(target_os = "ios")))]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use super::*;

    #[test]
    fn only_ios_has_alternate_icons() {
        assert_eq!(chosen(), Err(UNAVAILABLE));
        let told = Rc::new(RefCell::new(Vec::new()));
        let heard = Rc::clone(&told);
        choose(Some("light"), Box::new(move |answer| heard.borrow_mut().push(answer)));
        assert_eq!(*told.borrow(), vec![Err(UNAVAILABLE)]);
    }
}
