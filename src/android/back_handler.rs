//! Penerima sinyal tombol Back Android.
//! Saat ini berfungsi sebagai uji kecil: menghitung berapa kali Back ditekan.

use dioxus::prelude::*;
use tokio::sync::mpsc;

use super::bridge::register_back_handler;

/// Jumlah tekanan tombol Back yang diterima lewat JNI bridge (uji kecil).
pub static BACK_COUNT: GlobalSignal<u32> = Signal::global(|| 0);

#[component]
pub fn GlobalBackHandler() -> Element {
    use_effect(move || {
        let (tx, mut rx) = mpsc::unbounded_channel::<()>();
        register_back_handler(tx);

        spawn(async move {
            while rx.recv().await.is_some() {
                *BACK_COUNT.write() += 1;
            }
        });
    });

    rsx! {}
}

/// Penanda visual untuk uji JNI bridge: tampilkan jumlah tekanan Back.
#[component]
pub fn BackProbe() -> Element {
    rsx! {
        GlobalBackHandler {}
        p { class: "probe", "Back ditekan: {BACK_COUNT.read()}" }
    }
}
