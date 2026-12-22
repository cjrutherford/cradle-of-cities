//! How much of the screen the system covers: clock, camera, taskbar, gestures.

use bevy::prelude::*;
use bevy::time::common_conditions::on_timer;
use bevy::window::PrimaryWindow;
use std::time::Duration;

/// Covered strips along the top and bottom, in physical pixels.
type Covered = (f32, f32);

/// A panel kept clear of what the system covers.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Edge {
    Top,
    Bottom,
}

pub fn plugin(app: &mut App) {
    // Watching a town work takes longer than most screens stay lit.
    #[cfg(target_os = "android")]
    if let Some(android) = bevy::android::ANDROID_APP.get() {
        use bevy::android::android_activity::WindowManagerFlags as Flags;
        android.set_window_flags(Flags::KEEP_SCREEN_ON, Flags::empty());
    }
    // The taskbar can come and go, and the device can turn.
    app.add_systems(
        Update,
        keep_clear.run_if(on_timer(Duration::from_millis(300))),
    );
}

/// The panel's background reaches the screen's edge; its contents do not.
fn keep_clear(
    window: Single<&Window, With<PrimaryWindow>>,
    mut panels: Query<(&Edge, &mut Node)>,
    new: Query<(), Added<Edge>>,
    mut last: Local<Option<Covered>>,
) {
    let covered = covered();
    if *last == Some(covered) && new.is_empty() {
        return;
    }
    *last = Some(covered);
    info!(
        "covered by the system: top {} bottom {}",
        covered.0, covered.1
    );
    let scale = window.scale_factor();
    for (edge, mut node) in &mut panels {
        match edge {
            Edge::Top => node.padding.top = px(6.0 + covered.0 / scale),
            Edge::Bottom => node.padding.bottom = px(6.0 + covered.1 / scale),
        }
    }
}

#[cfg(not(target_os = "android"))]
fn covered() -> Covered {
    (0.0, 0.0)
}

#[cfg(target_os = "android")]
fn covered() -> Covered {
    ask_android().unwrap_or_else(|problem| {
        warn_once!("cannot tell what the system covers: {problem}");
        (0.0, 0.0)
    })
}

/// `getWindow().getDecorView().getRootWindowInsets()`, which only reads.
#[cfg(target_os = "android")]
fn ask_android() -> jni::errors::Result<Covered> {
    use jni::objects::JObject;
    let Some(app) = bevy::android::ANDROID_APP.get() else {
        return Ok((0.0, 0.0));
    };
    // SAFETY: both pointers come from the running activity, which outlives
    // this call.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread()?;
    let result = env.with_local_frame(16, |env| {
        let mut get = |of: &JObject, name: &str, kind: &str| {
            env.call_method(of, name, format!("(){kind}"), &[])?.l()
        };
        let window = get(&activity, "getWindow", "Landroid/view/Window;")?;
        let view = get(&window, "getDecorView", "Landroid/view/View;")?;
        let insets = get(&view, "getRootWindowInsets", "Landroid/view/WindowInsets;")?;
        if insets.is_null() {
            return Ok((0, 0));
        }
        let mut side = |name: &str| env.call_method(&insets, name, "()I", &[])?.i();
        let (mut top, bottom) = (
            side("getSystemWindowInsetTop")?,
            side("getSystemWindowInsetBottom")?,
        );
        let camera = "Landroid/view/DisplayCutout;";
        let camera = env.call_method(&insets, "getDisplayCutout", format!("(){camera}"), &[])?;
        let camera = camera.l()?;
        if !camera.is_null() {
            top = top.max(
                env.call_method(&camera, "getSafeInsetTop", "()I", &[])?
                    .i()?,
            );
        }
        Ok((top, bottom))
    });
    if result.is_err() {
        // A pending Java exception would abort the next call.
        let _ = env.exception_clear();
    }
    result.map(|(top, bottom): (i32, i32)| (top as f32, bottom as f32))
}
