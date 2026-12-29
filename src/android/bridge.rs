//! JNI bridge: MainActivity.kt (Kotlin) -> Rust.

use std::sync::OnceLock;

use jni::objects::{GlobalRef, JObject};
use jni::JavaVM;
use tokio::sync::mpsc::UnboundedSender;

static BACK_TX: OnceLock<UnboundedSender<()>> = OnceLock::new();
static JAVA_VM: OnceLock<JavaVM> = OnceLock::new();
static ACTIVITY: OnceLock<GlobalRef> = OnceLock::new();

/// Dipanggil dari Kotlin: `private external fun onBack()` di dev.dioxus.main.MainActivity.
/// Activity disimpan sekali supaya Rust bisa memintanya menutup aplikasi saat double-back.
#[no_mangle]
pub extern "system" fn Java_dev_dioxus_main_MainActivity_onBack(
    env: jni::JNIEnv,
    this: JObject,
) {
    if JAVA_VM.get().is_none() {
        if let Ok(vm) = env.get_java_vm() {
            let _ = JAVA_VM.set(vm);
        }
    }
    if ACTIVITY.get().is_none() {
        if let Ok(global) = env.new_global_ref(this) {
            let _ = ACTIVITY.set(global);
        }
    }
    if let Some(tx) = BACK_TX.get() {
        let _ = tx.send(());
    }
}

pub fn register_back_handler(tx: UnboundedSender<()>) {
    let _ = BACK_TX.set(tx);
}

/// Minta MainActivity menutup aplikasi (dipanggil setelah Back dua kali di layar paling awal).
pub fn exit_app() {
    let (Some(vm), Some(activity)) = (JAVA_VM.get(), ACTIVITY.get()) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let _ = env.call_method(activity.as_obj(), "exitApp", "()V", &[]);
}
