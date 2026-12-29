//! Tombol dasar: primary, ghost, danger. Tinggi minimum 48dp.

use dioxus::prelude::*;

#[component]
pub fn Button(
    #[props(default = "primary")] variant: &'static str,
    #[props(default = false)] disabled: bool,
    #[props(default = false)] full_width: bool,
    on_click: EventHandler<MouseEvent>,
    children: Element,
) -> Element {
    let mut class = String::from("btn");
    match variant {
        "ghost" => class.push_str(" btn--ghost"),
        "danger" => class.push_str(" btn--danger"),
        _ => class.push_str(" btn--primary"),
    }
    if full_width {
        class.push_str(" btn--full");
    }

    rsx! {
        button {
            class: "{class}",
            r#type: "button",
            disabled,
            onclick: move |evt| on_click.call(evt),
            {children}
        }
    }
}
