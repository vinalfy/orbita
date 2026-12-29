//! Layar Ganti PIN. Wajib dilalui saat login pertama (must_change_pin).

use dioxus::prelude::*;

use crate::api;
use crate::components::icons::Icon;
use crate::state::use_app_state;

fn pin_enam_digit(s: &str) -> bool {
    s.len() == 6 && s.chars().all(|c| c.is_ascii_digit())
}

#[component]
pub fn GantiPin() -> Element {
    let mut st = use_app_state();
    let wajib = *st.must_change_pin.read();

    let mut pin_baru = use_signal(String::new);
    let mut konfirmasi = use_signal(String::new);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    use_effect(move || {
        let _ = pin_baru.read();
        let _ = konfirmasi.read();
        error.set(None);
    });

    let baru_now = pin_baru.read().clone();
    let konfirmasi_now = konfirmasi.read().clone();
    let busy = *loading.read();
    let error_now = error.read().clone();
    let can_submit = !busy && !baru_now.is_empty() && !konfirmasi_now.is_empty();

    let mut submit = move || {
        if *loading.read() {
            return;
        }
        let baru = pin_baru.read().trim().to_string();
        let konfirmasi_clean = konfirmasi.read().trim().to_string();
        if !pin_enam_digit(&baru) {
            error.set(Some("PIN baru harus tepat 6 digit angka.".into()));
            return;
        }
        if baru != konfirmasi_clean {
            error.set(Some("Konfirmasi PIN tidak sama dengan PIN baru.".into()));
            return;
        }
        error.set(None);
        loading.set(true);
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        spawn(async move {
            match api::change_pin(&base, &token, &baru).await {
                Ok(()) => {
                    loading.set(false);
                    st.pin_changed();
                    st.show_toast("PIN berhasil diganti".into());
                }
                Err(e) => {
                    loading.set(false);
                    error.set(Some(e));
                }
            }
        });
    };

    rsx! {
        div { class: "ganti-pin-wrap",
            div { class: "screen-stack",
                if wajib {
                    p { class: "notice-box", role: "status",
                        {Icon("lock", 18)}
                        span { "Anda harus mengganti PIN sebelum membuka layar lain." }
                    }
                }
                p { class: "section-hint",
                    "Gunakan PIN tepat 6 digit angka. PIN baru tidak boleh sama dengan PIN lama."
                }

                form {
                    class: "login-card",
                    novalidate: true,
                    onsubmit: move |evt| {
                        evt.prevent_default();
                        submit();
                    },

                    div { class: "field",
                        label { class: "field-label", r#for: "pin-baru", "PIN baru" }
                        input {
                            id: "pin-baru",
                            class: "field-input field-input--single num",
                            r#type: "password",
                            inputmode: "numeric",
                            maxlength: "6",
                            autocomplete: "new-password",
                            placeholder: "6 digit PIN baru",
                            value: "{baru_now}",
                            oninput: move |evt| {
                                let v: String = evt
                                    .value()
                                    .chars()
                                    .filter(|c| c.is_ascii_digit())
                                    .take(6)
                                    .collect();
                                pin_baru.set(v);
                            },
                        }
                    }

                    div { class: "field",
                        label { class: "field-label", r#for: "pin-konfirmasi", "Konfirmasi PIN baru" }
                        input {
                            id: "pin-konfirmasi",
                            class: "field-input field-input--single num",
                            r#type: "password",
                            inputmode: "numeric",
                            maxlength: "6",
                            autocomplete: "new-password",
                            placeholder: "ulangi 6 digit PIN baru",
                            value: "{konfirmasi_now}",
                            oninput: move |evt| {
                                let v: String = evt
                                    .value()
                                    .chars()
                                    .filter(|c| c.is_ascii_digit())
                                    .take(6)
                                    .collect();
                                konfirmasi.set(v);
                            },
                        }
                    }

                    if let Some(msg) = error_now {
                        p { class: "inline-error", role: "alert",
                            {Icon("warning", 16)}
                            span { "{msg}" }
                        }
                    }

                    button {
                        class: "btn btn--primary btn--full",
                        r#type: "submit",
                        disabled: !can_submit,
                        if busy {
                            span { class: "spinner", "aria-hidden": "true" }
                            span { "Menyimpan..." }
                        } else {
                            span { "Simpan PIN baru" }
                        }
                    }
                }
            }
        }
    }
}
