use jni::{
    JNIEnv, JavaVM,
    errors::Result,
    objects::{JClass, JObject, JValue},
};

pub(super) fn with_env<T>(call: impl FnOnce(&mut JNIEnv<'_>) -> Result<T>) -> Result<T> {
    // SAFETY: NSH initializes the VM and retains the application context for
    // the process lifetime before the app starts.
    let vm = unsafe { JavaVM::from_raw(ndk_context::android_context().vm().cast()) }?;
    let mut env = vm.attach_current_thread()?;
    let result = env.with_local_frame(32, call);
    if env.exception_check()? {
        env.exception_clear()?;
        return Err(jni::errors::Error::JavaException);
    }
    result
}

pub(super) fn context() -> JObject<'static> {
    // SAFETY: NSH's application context is a process-lifetime global reference.
    unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) }
}

pub(super) fn load_class<'local>(env: &mut JNIEnv<'local>, name: &str) -> Result<JClass<'local>> {
    let loader = env
        .call_method(
            context(),
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            &[],
        )?
        .l()?;
    let name = env.new_string(name)?;
    env.call_method(
        &loader,
        "loadClass",
        "(Ljava/lang/String;)Ljava/lang/Class;",
        &[JValue::Object(&name)],
    )?
    .l()
    .map(JClass::from)
}

pub(super) fn front_activity<'local>(env: &mut JNIEnv<'local>) -> Result<JObject<'local>> {
    let class = load_class(env, "com.longbridge.nsh.Permissions")?;
    env.call_static_method(class, "front", "()Landroid/app/Activity;", &[])?
        .l()
}
