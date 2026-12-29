//! Penerima sinyal tombol Back Android -> logika back aplikasi:
//! tutup overlay, pop back-stack, atau tekan dua kali untuk keluar.

use dioxus::prelude::*;
use tokio::sync::mpsc;

use super::bridge::register_back_handler;
use crate::state::use_app_state;

#[component]
pub fn GlobalBackHandler() -> Element {
    let st = use_app_state();

    use_effect(move || {
        let (tx, mut rx) = mpsc::unbounded_channel::<()>();
        register_back_handler(tx);

        spawn(async move {
            while rx.recv().await.is_some() {
                let mut st = st;
                st.press_back();
            }
        });
    });

    rsx! {}
}
