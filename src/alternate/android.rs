//! Android: each alternate icon is an `<activity-alias>` of the runtime's activity (`nsh-appicon-pack` writes them),
//! and the home screen shows the one component of the app that is enabled. The app's own icon is the activity itself.

use std::sync::{Mutex, OnceLock, PoisonError};

use nsh::{
    jni::{
        JNIEnv,
        errors::Result,
        objects::{JObject, JObjectArray, JString, JValue},
    },
    proxy::{self, Proxy},
};

use crate::name;

/// The activity of a packaged app, with the app's own icon.
const ACTIVITY: &str = "com.longbridge.nsh.AppActivity";

/// `PackageManager.GET_ACTIVITIES | MATCH_DISABLED_COMPONENTS`.
const EVERY_ACTIVITY: i32 = 0x1 | 0x200;
/// `PackageManager.DONT_KILL_APP`.
const DONT_KILL_APP: i32 = 1;

/// The icon to show once the person leaves the app. Android finishes an activity that is disabled, so the change from
/// the app's own icon, which disables the activity on screen, waits until it is not.
static WAITING: Mutex<Option<String>> = Mutex::new(None);

fn wait_for(icon: Option<String>) {
    *WAITING.lock().unwrap_or_else(PoisonError::into_inner) = icon;
}

fn waiting() -> Option<String> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// `PackageManager.COMPONENT_ENABLED_STATE_*`.
#[derive(Clone, Copy, PartialEq)]
enum State {
    /// As the manifest says: the activity enabled, an alias not.
    Default = 0,
    Enabled = 1,
    Disabled = 2,
}

/// The alternate icon shown, or about to be; `None` for the app's own.
pub(super) fn chosen() -> Result<Option<String>> {
    if let Some(icon) = waiting() {
        return Ok(Some(icon));
    }
    with_app(|app| {
        for icon in app.icons()? {
            if app.state(&name::alias(&icon))? == State::Enabled as i32 {
                return Ok(Some(icon));
            }
        }
        Ok(None)
    })
}

/// Shows the icon of this name (`None`: the app's own); `false` when the app has none. Main thread.
pub(super) fn choose(wanted: Option<&str>) -> Result<bool> {
    with_app(|app| {
        if let Some(wanted) = wanted {
            if !app.icons()?.iter().any(|icon| icon == wanted) {
                return Ok(false);
            }
            if app.state(ACTIVITY)? != State::Disabled as i32 {
                app.watch()?;
                wait_for(Some(wanted.to_owned()));
                return Ok(true);
            }
        }
        app.show(wanted)?;
        wait_for(None);
        Ok(true)
    })
}

/// An activity of the app went off the screen.
fn stopped() -> Result<()> {
    let Some(icon) = waiting() else { return Ok(()) };
    with_app(|app| {
        if app.is_left()? {
            app.show(Some(&icon))?;
            wait_for(None);
        }
        Ok(())
    })
}

/// The app's components, as the system's `PackageManager` holds them.
struct App<'a, 'local> {
    env: &'a mut JNIEnv<'local>,
    context: JObject<'local>,
    manager: JObject<'local>,
    package: JString<'local>,
}

/// Runs `work` with the app's `PackageManager`. A Java exception is logged, cleared and an error.
fn with_app<R>(work: impl FnOnce(&mut App<'_, '_>) -> Result<R>) -> Result<R> {
    nsh::with_env(|env| {
        env.with_local_frame(64, |env| {
            // SAFETY: the application's context, a global reference nsh sets before a module's code runs and keeps for
            // the life of the process. A `JObject` does not delete what it refers to.
            let context = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
            let manager =
                env.call_method(&context, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
            let package = env.call_method(&context, "getPackageName", "()Ljava/lang/String;", &[])?.l()?.into();
            work(&mut App { env, context, manager, package })
        })
    })
}

impl<'local> App<'_, 'local> {
    /// The names of the icons the app is packaged with, besides its own.
    fn icons(&mut self) -> Result<Vec<String>> {
        let info = self
            .env
            .call_method(
                &self.manager,
                "getPackageInfo",
                "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;",
                &[JValue::Object(&self.package), JValue::Int(EVERY_ACTIVITY)],
            )?
            .l()?;
        let activities: JObjectArray =
            self.env.get_field(&info, "activities", "[Landroid/content/pm/ActivityInfo;")?.l()?.into();
        let mut icons = Vec::new();
        for index in 0..self.env.get_array_length(&activities)? {
            // Freed one by one: an app may have more activities than the frame has room for.
            let icon = self.env.with_local_frame(4, |env| -> Result<Option<String>> {
                let activity = env.get_object_array_element(&activities, index)?;
                let class: JString = env.get_field(&activity, "name", "Ljava/lang/String;")?.l()?.into();
                let class: String = env.get_string(&class)?.into();
                Ok(name::of_alias(&class))
            })?;
            icons.extend(icon);
        }
        Ok(icons)
    }

    /// Leaves the component of `wanted` (`None`: the activity) the one the home screen shows.
    fn show(&mut self, wanted: Option<&str>) -> Result<()> {
        // It first: the app is never without an icon to open it by, whatever fails after.
        match wanted {
            Some(wanted) => self.set(&name::alias(wanted), State::Enabled)?,
            None => self.set(ACTIVITY, State::Default)?,
        }
        for icon in self.icons()?.iter().filter(|icon| Some(icon.as_str()) != wanted) {
            self.set(&name::alias(icon), State::Default)?;
        }
        if wanted.is_some() {
            self.set(ACTIVITY, State::Disabled)?;
        }
        Ok(())
    }

    /// Calls [`stopped`] whenever an activity of the app goes off the screen, from the first call on.
    fn watch(&mut self) -> Result<()> {
        static CALLBACKS: OnceLock<Proxy> = OnceLock::new();
        if CALLBACKS.get().is_some() {
            return Ok(());
        }
        let callbacks = proxy::implement(
            self.env,
            &["android.app.Application$ActivityLifecycleCallbacks"],
            |_, method, _| {
                if method == "onActivityStopped" {
                    // What fails is logged; the change waits for the next time.
                    let _ = stopped();
                }
                Ok(None)
            },
        )?;
        self.env.call_method(
            &self.context,
            "registerActivityLifecycleCallbacks",
            "(Landroid/app/Application$ActivityLifecycleCallbacks;)V",
            &[JValue::Object(callbacks.as_obj())],
        )?;
        // Kept for the life of the process: a dropped proxy hears nothing.
        let _ = CALLBACKS.set(callbacks);
        Ok(())
    }

    /// Whether the person went elsewhere, now that the activity is off the screen. Not when the screen is off, as the
    /// app would be gone when it is on again; nor when another activity covers the app's own in its task (a photo
    /// picker, the camera), whose result would find no one.
    fn is_left(&mut self) -> Result<bool> {
        let power = self.service("power")?;
        if !self.env.call_method(&power, "isInteractive", "()Z", &[])?.z()? {
            return Ok(false);
        }
        let activities = self.service("activity")?;
        let tasks = self.env.call_method(&activities, "getAppTasks", "()Ljava/util/List;", &[])?.l()?;
        for index in 0..self.env.call_method(&tasks, "size", "()I", &[])?.i()? {
            let task =
                self.env.call_method(&tasks, "get", "(I)Ljava/lang/Object;", &[JValue::Int(index)])?.l()?;
            let info = self
                .env
                .call_method(&task, "getTaskInfo", "()Landroid/app/ActivityManager$RecentTaskInfo;", &[])?
                .l()?;
            if self.env.get_field(&info, "numActivities", "I")?.i()? > 1 {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `Context.getSystemService`.
    fn service(&mut self, name: &str) -> Result<JObject<'local>> {
        let name = self.env.new_string(name)?;
        self.env
            .call_method(
                &self.context,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&name)],
            )?
            .l()
    }

    fn component(&mut self, class: &str) -> Result<JObject<'local>> {
        let class = self.env.new_string(class)?;
        self.env.new_object(
            "android/content/ComponentName",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&self.package), JValue::Object(&class)],
        )
    }

    fn state(&mut self, class: &str) -> Result<i32> {
        let component = self.component(class)?;
        self.env
            .call_method(
                &self.manager,
                "getComponentEnabledSetting",
                "(Landroid/content/ComponentName;)I",
                &[JValue::Object(&component)],
            )?
            .i()
    }

    /// Sets the component's state, unless it has it.
    fn set(&mut self, class: &str, state: State) -> Result<()> {
        if self.state(class)? == state as i32 {
            return Ok(());
        }
        let component = self.component(class)?;
        self.env.call_method(
            &self.manager,
            "setComponentEnabledSetting",
            "(Landroid/content/ComponentName;II)V",
            &[JValue::Object(&component), JValue::Int(state as i32), JValue::Int(DONT_KILL_APP)],
        )?;
        Ok(())
    }
}
