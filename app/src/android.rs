//! Questions for Android, which only Java can answer.

use jni::JNIEnv;
use jni::objects::JObject;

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
