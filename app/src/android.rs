//! Questions for Android, which only Java can answer.

use bevy::log::error;
use jni::JNIEnv;
use jni::objects::{GlobalRef, JByteArray, JObject};

/// Asks something of the running activity.
pub fn ask<T>(
    question: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>,
) -> jni::errors::Result<Option<T>> {
    let Some(app) = bevy::android::ANDROID_APP.get() else {
        return Ok(None);
    };
    // SAFETY: both pointers come from the running activity, which outlives
    // this call.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread()?;
    let result = env.with_local_frame(16, |env| question(env, &activity));
    if result.is_err() {
        // A pending Java exception would abort the next call.
        let _ = env.exception_clear();
    }
    result.map(Some)
}

/// Whether the game was started with `adb shell am start ... --ez NAME true`.
pub fn started_with(name: &str) -> bool {
    let answer = ask(|env, activity| {
        let kind = "()Landroid/content/Intent;";
        let intent = env.call_method(activity, "getIntent", kind, &[])?.l()?;
        let name = env.new_string(name)?;
        let ask = [(&name).into(), false.into()];
        env.call_method(&intent, "getBooleanExtra", "(Ljava/lang/String;Z)Z", &ask)?
            .z()
    });
    matches!(answer, Ok(Some(true)))
}

/// Shows a page of the web in whatever the player uses for that.
pub fn show(page: &str) -> jni::errors::Result<()> {
    let shown = ask(|env, activity| {
        let page = env.new_string(page)?;
        let kind = "(Ljava/lang/String;)V";
        env.call_method(activity, "show", kind, &[(&page).into()])?
            .v()
    });
    shown.map(|_| ())
}

const FILE: &str = "()Landroid/net/Uri;";

/// Lets the player pick a file, which `file` then finds.
pub fn pick() {
    let asked = ask(|env, activity| env.call_method(activity, "pick", "()V", &[])?.v());
    if let Err(problem) = asked {
        error!("cannot ask for a file: {problem}");
    }
}

/// What the player picked, or another app handed over, since the last time.
pub fn file() -> Option<GlobalRef> {
    let taken = ask(|env, activity| {
        let uri = env.call_method(activity, "take", FILE, &[])?.l()?;
        match uri.is_null() {
            true => Ok(None),
            false => env.new_global_ref(uri).map(Some),
        }
    });
    taken.ok().flatten().flatten()
}

/// May take long, because the file can be somewhere on the internet.
pub fn read(file: &GlobalRef, most: usize) -> Result<Vec<u8>, String> {
    let bytes = ask(|env, activity| {
        let most = i32::try_from(most).unwrap_or(i32::MAX - 1);
        let ask = [file.as_obj().into(), most.into()];
        let kind = "(Landroid/net/Uri;I)[B";
        let bytes: JByteArray = env.call_method(activity, "read", kind, &ask)?.l()?.into();
        env.convert_byte_array(bytes)
    });
    let bytes = bytes.map_err(|e| {
        error!("cannot read the file: {e}");
        "The file cannot be read."
    })?;
    Ok(bytes.unwrap_or_default())
}

pub fn transfer(text: Option<&str>) -> Result<(), String> {
    ask(|env, activity| {
        let bytes = match text {
            Some(text) => env.byte_array_from_slice(text.as_bytes())?,
            None => JByteArray::default(),
        };
        env.call_method(activity, "transferTown", "([B)V", &[(&bytes).into()])?
            .v()
    })
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "File picker unavailable.".into())
}

pub fn saved_file() -> Option<GlobalRef> {
    ask(|env, activity| {
        let uri = env.call_method(activity, "takeTown", FILE, &[])?.l()?;
        if uri.is_null() {
            Ok(None)
        } else {
            env.new_global_ref(uri).map(Some)
        }
    })
    .ok()
    .flatten()
    .flatten()
}
