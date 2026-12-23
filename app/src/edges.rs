//! How much of the screen the system covers: clock, camera, taskbar, gestures.

use bevy::prelude::*;
use bevy::time::common_conditions::on_timer;
use bevy::window::PrimaryWindow;
use std::time::Duration;

/// Covered strips along each side, in physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Covered {
    top: f32,
    bottom: f32,
    left: f32,
    right: f32,
}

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
    info!("covered by the system: {covered:?}");
    let scale = window.scale_factor();
    for (edge, mut node) in &mut panels {
        let clear = |side: f32| px(6.0 + side / scale);
        match edge {
            Edge::Top => node.padding.top = clear(covered.top),
            Edge::Bottom => node.padding.bottom = clear(covered.bottom),
        }
        // A phone on its side has its camera there.
        node.padding.left = clear(covered.left);
        node.padding.right = clear(covered.right);
    }
}

#[cfg(not(target_os = "android"))]
fn covered() -> Covered {
    Covered::default()
}

#[cfg(target_os = "android")]
fn covered() -> Covered {
    ask_android().unwrap_or_else(|problem| {
        warn_once!("cannot tell what the system covers: {problem}");
        Covered::default()
    })
}

/// `getWindow().getDecorView().getRootWindowInsets()`, which only reads.
#[cfg(target_os = "android")]
fn ask_android() -> jni::errors::Result<Covered> {
    use jni::objects::JObject;
    /// Four numbers whose names differ only in the side.
    fn sides(env: &mut jni::JNIEnv, of: &JObject, before: &str) -> jni::errors::Result<Covered> {
        let mut side = |name: &str| {
            let covered = env.call_method(of, format!("{before}{name}"), "()I", &[]);
            covered?.i().map(|pixels| pixels as f32)
        };
        Ok(Covered {
            top: side("Top")?,
            bottom: side("Bottom")?,
            left: side("Left")?,
            right: side("Right")?,
        })
    }
    let sides = crate::android::ask(|env, activity| {
        let mut get = |of: &JObject, name: &str, kind: &str| {
            env.call_method(of, name, format!("(){kind}"), &[])?.l()
        };
        let window = get(activity, "getWindow", "Landroid/view/Window;")?;
        let view = get(&window, "getDecorView", "Landroid/view/View;")?;
        let insets = get(&view, "getRootWindowInsets", "Landroid/view/WindowInsets;")?;
        if insets.is_null() {
            return Ok(Covered::default());
        }
        let mut all = sides(env, &insets, "getSystemWindowInset")?;
        let camera = "Landroid/view/DisplayCutout;";
        let camera = env.call_method(&insets, "getDisplayCutout", format!("(){camera}"), &[])?;
        let camera = camera.l()?;
        if !camera.is_null() {
            let safe = sides(env, &camera, "getSafeInset")?;
            all = Covered {
                top: all.top.max(safe.top),
                left: all.left.max(safe.left),
                right: all.right.max(safe.right),
                ..all
            };
        }
        Ok(all)
    });
    Ok(sides?.unwrap_or_default())
}
