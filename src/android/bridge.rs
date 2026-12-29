//! JNI bridge: MainActivity.kt (Kotlin) → Rust.
//! MainActivity memanggil `onBack()`; di sini sinyalnya diteruskan ke channel.

use std::sync::OnceLock;
use tokio::sync::mpsc::UnboundedSender;

static BACK_TX: OnceLock<UnboundedSender<()>> = OnceLock::new();

/// Dipanggil dari Kotlin: `private external fun onBack()` di dev.dioxus.main.MainActivity.
#[no_mangle]
pub extern "C" fn Java_dev_dioxus_main_MainActivity_onBack(
    _env: jni::JNIEnv,
    _this: jni::objects::JObject,
) {
    if let Some(tx) = BACK_TX.get() {
        let _ = tx.send(());
    }
}

pub fn register_back_handler(tx: UnboundedSender<()>) {
    let _ = BACK_TX.set(tx);
}
