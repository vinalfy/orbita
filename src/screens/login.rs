//! Layar masuk Orbita: alamat server, username, dan PIN 6 digit.
//! Peran ditentukan server dari akun, bukan dipilih di aplikasi.

use dioxus::prelude::*;

use crate::api;
use crate::components::icons::Icon;
use crate::state::use_app_state;

fn pin_enam_digit(s: &str) -> bool {
    s.len() == 6 && s.chars().all(|c| c.is_ascii_digit())
}

#[component]
pub fn Login() -> Element {
    let mut st = use_app_state();

    let mut base = use_signal(|| st.base_url.read().clone());
    let mut username = use_signal(String::new);
    let mut pin = use_signal(String::new);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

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
    let error_now = error.read().clone();
    let can_submit = !busy && !user_now.trim().is_empty() && !pin_now.is_empty();

    let mut submit = move || {
        if *loading.read() {
            return;
        }
        let base_clean = match api::normalize_base(&base.read()) {
            Ok(b) => b,
            Err(e) => {
                error.set(Some(e));
                return;
            }
        };
        let user = username.read().trim().to_lowercase();
        let pin_clean = pin.read().trim().to_string();
        if user.is_empty() {
            error.set(Some("Username belum diisi.".into()));
            return;
        }
        if !pin_enam_digit(&pin_clean) {
            error.set(Some("PIN harus tepat 6 digit angka.".into()));
            return;
        }
        error.set(None);
        loading.set(true);
        spawn(async move {
            match api::login(&base_clean, &user, &pin_clean).await {
                Ok(res) => {
                    if let Err(e) = res.peran_list() {
                        loading.set(false);
                        error.set(Some(e));
                        return;
                    }
                    match api::bootstrap(&base_clean, &res.token).await {
                        Ok(boot) => {
                            loading.set(false);
                            match st.login_success(base_clean, user, res, boot) {
                                Ok(()) => {
                                    let nama = st.nama_lengkap();
                                    if !nama.is_empty() {
                                        st.show_toast(format!("Masuk sebagai {nama}"));
                                    }
                                }
                                Err(e) => error.set(Some(e)),
                            }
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

    let error_locked = error_now
        .as_deref()
        .map(|e| e.to_lowercase().contains("kunci"))
        .unwrap_or(false);

    rsx! {
        main { class: "role-picker",
            div { class: "rp-inner",
                header { class: "rp-top",
                    span { class: "wordmark", "Orbita" }
                }

                div { class: "rp-main",
                    h1 { class: "rp-title", "Masuk" }
                    p { class: "rp-sub",
                        "Masuk dengan akun sekolah. Alamat server bisa diubah ke hosting sekolah."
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
                                placeholder: "https://orbita.example.com",
                                value: "{base_now}",
                                oninput: move |evt| base.set(evt.value()),
                            }
                            p { class: "field-help",
                                "Isi alamat hosting HTTPS. Koneksi publik wajib HTTPS. Untuk pengembangan lokal, http:// hanya diizinkan untuk 127.0.0.1, localhost, atau 10.0.2.2."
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
                                placeholder: "username akun sekolah",
                                value: "{user_now}",
                                oninput: move |evt| username.set(evt.value()),
                            }
                        }

                        div { class: "field",
                            label { class: "field-label", r#for: "login-pin", "PIN 6 digit" }
                            input {
                                id: "login-pin",
                                class: "field-input field-input--single num",
                                r#type: "password",
                                inputmode: "numeric",
                                maxlength: "6",
                                autocomplete: "off",
                                placeholder: "6 digit PIN",
                                value: "{pin_now}",
                                oninput: move |evt| {
                                    let v: String = evt
                                        .value()
                                        .chars()
                                        .filter(|c| c.is_ascii_digit())
                                        .take(6)
                                        .collect();
                                    pin.set(v);
                                },
                            }
                            p { class: "field-help",
                                "PIN tepat 6 digit angka. Akun terkunci bila salah PIN berkali-kali."
                            }
                        }

                        if let Some(msg) = error_now {
                            p {
                                class: if error_locked { "inline-error inline-error--locked" } else { "inline-error" },
                                role: "alert",
                                {Icon(if error_locked { "lock" } else { "warning" }, 16)}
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
                        "Lupa PIN atau akun terkunci? Hubungi admin sekolah."
                    }
                }

                p { class: "rp-foot", "Data contoh. Jangan masukkan data siswa asli." }
            }
        }
    }
}
