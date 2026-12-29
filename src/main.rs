use dioxus::prelude::*;

mod api;
mod app;
mod components;
#[cfg(target_os = "android")]
mod android;
mod model;
mod screens;
mod state;

pub(crate) static MAIN_CSS: Asset = asset!("/assets/main.css");

fn main() {
    dioxus::launch(app::App);
}
