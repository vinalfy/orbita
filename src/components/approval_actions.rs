//! Tombol keputusan saran Orbit: Setujui, Edit, Tolak.

use dioxus::prelude::*;

use crate::components::button::Button;

#[component]
pub fn ApprovalActions(
    #[props(default = false)] disabled: bool,
    on_approve: EventHandler<MouseEvent>,
    on_edit: EventHandler<MouseEvent>,
    on_reject: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        div { class: "approval-actions",
            Button {
                variant: "primary",
                disabled,
                on_click: move |evt| on_approve.call(evt),
                "Setujui"
            }
            Button {
                variant: "ghost",
                disabled,
                on_click: move |evt| on_edit.call(evt),
                "Edit"
            }
            Button {
                variant: "danger",
                disabled,
                on_click: move |evt| on_reject.call(evt),
                "Tolak"
            }
        }
    }
}
