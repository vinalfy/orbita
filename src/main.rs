use dioxus::prelude::*;

mod model;

#[cfg(target_os = "android")]
mod android;

static MAIN_CSS: Asset = asset!("/assets/main.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    rsx! {
        document::Stylesheet { href: MAIN_CSS }
        div { class: "app",
            "STARLORD"
            BackProbe {}
        }
    }
}

/// Uji kecil JNI bridge (hanya Android): tampilkan jumlah tekanan tombol Back.
#[component]
fn BackProbe() -> Element {
    #[cfg(target_os = "android")]
    {
        rsx! { android::back_handler::BackProbe {} }
    }
    #[cfg(not(target_os = "android"))]
    {
        rsx! {}
    }
}
