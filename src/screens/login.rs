//! Layar masuk: alamat server lokal, username, dan PIN.
//! Akun contoh: guru/1111 (Guru Mapel), wali/2222 (Wali Kelas), bk/3333 (BK).
//! Peran ditentukan server dari akun, bukan dipilih di aplikasi.

use dioxus::prelude::*;

use crate::api;
use crate::components::icons::Icon;
use crate::state::{use_app_state, Role, Theme};

#[component]
pub fn Login() -> Element {
    let mut st = use_app_state();
    let theme = *st.theme.read();
    let (theme_icon, theme_text, theme_label) = match theme {
        Theme::Light => ("moon", "Gelap", "Gunakan tema gelap"),
        Theme::Dark => ("sun", "Terang", "Gunakan tema terang"),
    };

    let mut base = use_signal(|| st.base_url.read().clone());
    let mut username = use_signal(String::new);
    let mut pin = use_signal(String::new);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);
    // Error lama tidak relevan lagi begitu pengguna mengubah isian.
    use_effect(move || {
        let _ = base.read();
        let _ = username.read();
        let _ = pin.read();
        error.set(None);
    });

    let base_now = base.read().clone();
    let user_now = username.read().clone();
    let pin_now = pin.read().clone();
    let busy = *loading.read();
    let can_submit = !busy
        && !base_now.trim().is_empty()
        && !user_now.trim().is_empty()
        && !pin_now.trim().is_empty();
    let error_now = error.read().clone();

    let mut submit = move || {
        if *loading.read() {
            return;
        }
        let base_clean = api::normalize_base(&base.read());
        let user = username.read().trim().to_lowercase();
        let pin_clean = pin.read().trim().to_string();
        if base_clean.is_empty() || user.is_empty() || pin_clean.is_empty() {
            return;
        }
        error.set(None);
        loading.set(true);
        spawn(async move {
            match api::login(&base_clean, &user, &pin_clean).await {
                Ok(res) => {
                    let Some(role) = Role::parse(&res.role) else {
                        loading.set(false);
                        error.set(Some("Peran akun dari server tidak dikenal.".into()));
                        return;
                    };
                    match api::bootstrap(&base_clean, &res.token).await {
                        Ok(boot) => {
                            loading.set(false);
                            st.login_success(base_clean, user, res, role, boot);
                        }
                        Err(e) => {
                            loading.set(false);
                            error.set(Some(e));
                        }
                    }
                }
                Err(e) => {
                    loading.set(false);
                    error.set(Some(e));
                }
            }
        });
    };

    rsx! {
        main { class: "role-picker",
            div { class: "rp-inner",
                header { class: "rp-top",
                    span { class: "wordmark",
                        "STARLORD"
                        span { class: "wordmark-dot", "." }
                    }
                    button {
                        class: "theme-btn",
                        r#type: "button",
                        "aria-label": "{theme_label}",
                        onclick: move |_| st.toggle_theme(),
                        {Icon(theme_icon, 18)}
                        span { "{theme_text}" }
                    }
                }

                div { class: "rp-main",
                    h1 { class: "rp-title", "Masuk" }
                    p { class: "rp-sub",
                        "Masuk dengan akun sekolah. Server berjalan di laptop sekolah yang sama dengan perangkat ini."
                    }

                    form {
                        class: "login-card",
                        novalidate: true,
                        onsubmit: move |evt| {
                            evt.prevent_default();
                            submit();
                        },

                        div { class: "field",
                            label { class: "field-label", r#for: "login-server", "Alamat server" }
                            input {
                                id: "login-server",
                                class: "field-input field-input--single",
                                r#type: "url",
                                inputmode: "url",
                                autocomplete: "off",
                                autocapitalize: "off",
                                spellcheck: "false",
                                placeholder: "http://10.0.2.2:8787",
                                value: "{base_now}",
                                oninput: move |evt| base.set(evt.value()),
                            }
                            p { class: "field-help",
                                "Emulator: http://10.0.2.2:8787. HP di Wi-Fi yang sama: http://IP-Wi-Fi-laptop:8787."
                            }
                        }

                        div { class: "field",
                            label { class: "field-label", r#for: "login-username", "Username" }
                            input {
                                id: "login-username",
                                class: "field-input field-input--single",
                                r#type: "text",
                                autocomplete: "username",
                                autocapitalize: "off",
                                spellcheck: "false",
                                placeholder: "guru",
                                value: "{user_now}",
                                oninput: move |evt| username.set(evt.value()),
                            }
                        }

                        div { class: "field",
                            label { class: "field-label", r#for: "login-pin", "PIN" }
                            input {
                                id: "login-pin",
                                class: "field-input field-input--single num",
                                r#type: "password",
                                inputmode: "numeric",
                                maxlength: "12",
                                autocomplete: "off",
                                placeholder: "4 digit PIN",
                                value: "{pin_now}",
                                oninput: move |evt| pin.set(evt.value()),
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
                                span { "Memeriksa..." }
                            } else {
                                span { "Masuk" }
                            }
                        }
                    }

                    p { class: "login-demo",
                        "Akun contoh: guru / 1111 · wali / 2222 · bk / 3333"
                    }
                }

                p { class: "rp-foot", "Data contoh. Jangan masukkan data siswa asli." }
            }
        }
    }
}
