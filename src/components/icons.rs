//! Ikon garis 24x24 (inline SVG, `currentColor`). Digambar sendiri, bukan dari library ikon.

use dioxus::prelude::*;

/// Render ikon berdasarkan nama. Ikon dekoratif: selalu `aria-hidden`.
#[allow(non_snake_case)]
pub fn Icon(name: &'static str, size: u32) -> Element {
    let glyph = match name {
        "warning" => rsx! {
            path { d: "M12 3.5 21 19.5H3L12 3.5Z" }
            line { x1: "12", y1: "10", x2: "12", y2: "14" }
            line { x1: "12", y1: "17", x2: "12", y2: "17.01" }
        },
        "refresh" => rsx! {
            path { d: "M4 12a8 8 0 0 1 13.66-5.66L20 8.5" }
            polyline { points: "20 3.5 20 8.5 15 8.5" }
            path { d: "M20 12a8 8 0 0 1-13.66 5.66L4 15.5" }
            polyline { points: "4 20.5 4 15.5 9 15.5" }
        },
        "check" => rsx! {
            polyline { points: "20 6.5 9.5 17 4 11.5" }
        },
        "calendar" => rsx! {
            rect { x: "3.5", y: "5", width: "17", height: "15.5", rx: "2" }
            line { x1: "3.5", y1: "10", x2: "20.5", y2: "10" }
            line { x1: "8", y1: "3", x2: "8", y2: "7" }
            line { x1: "16", y1: "3", x2: "16", y2: "7" }
        },
        "chat" => rsx! {
            path { d: "M4 5h16v11h-9.5L6 20v-4H4V5Z" }
            line { x1: "8.5", y1: "9.5", x2: "15.5", y2: "9.5" }
            line { x1: "8.5", y1: "12.5", x2: "13", y2: "12.5" }
        },
        "shield" => rsx! {
            path { d: "M12 3 4.5 6v5.5c0 4.4 3.1 7.6 7.5 9.5 4.4-1.9 7.5-5.1 7.5-9.5V6L12 3Z" }
            polyline { points: "9 12 11.2 14.2 15.2 10" }
        },
        "search" => rsx! {
            circle { cx: "11", cy: "11", r: "7" }
            line { x1: "16.5", y1: "16.5", x2: "21", y2: "21" }
        },
        "close" => rsx! {
            line { x1: "6", y1: "6", x2: "18", y2: "18" }
            line { x1: "18", y1: "6", x2: "6", y2: "18" }
        },
        "back" => rsx! {
            line { x1: "19", y1: "12", x2: "5", y2: "12" }
            polyline { points: "11 6 5 12 11 18" }
        },
        "chevron_right" => rsx! {
            polyline { points: "9 5 16 12 9 19" }
        },
        "plus" => rsx! {
            line { x1: "12", y1: "5", x2: "12", y2: "19" }
            line { x1: "5", y1: "12", x2: "19", y2: "12" }
        },
        "phone" => rsx! {
            path { d: "M6.6 3h3l1.5 4-2 1.4a12 12 0 0 0 5.5 5.5l1.4-2 4 1.5v3a2 2 0 0 1-2.2 2A16 16 0 0 1 4.6 5.2 2 2 0 0 1 6.6 3Z" }
        },
        "user" => rsx! {
            circle { cx: "12", cy: "8", r: "4" }
            path { d: "M4 21a8 8 0 0 1 16 0" }
        },
        "users" => rsx! {
            circle { cx: "9", cy: "8", r: "3.5" }
            path { d: "M2.5 20a6.5 6.5 0 0 1 13 0" }
            path { d: "M16 4.6a3.5 3.5 0 0 1 0 6.8" }
            path { d: "M17.5 14.2A6.5 6.5 0 0 1 21.5 20" }
        },
        "sun" => rsx! {
            circle { cx: "12", cy: "12", r: "4" }
            line { x1: "12", y1: "2.5", x2: "12", y2: "4.5" }
            line { x1: "12", y1: "19.5", x2: "12", y2: "21.5" }
            line { x1: "2.5", y1: "12", x2: "4.5", y2: "12" }
            line { x1: "19.5", y1: "12", x2: "21.5", y2: "12" }
            line { x1: "5.3", y1: "5.3", x2: "6.7", y2: "6.7" }
            line { x1: "17.3", y1: "17.3", x2: "18.7", y2: "18.7" }
            line { x1: "18.7", y1: "5.3", x2: "17.3", y2: "6.7" }
            line { x1: "6.7", y1: "17.3", x2: "5.3", y2: "18.7" }
        },
        "info" => rsx! {
            circle { cx: "12", cy: "12", r: "8.5" }
            line { x1: "12", y1: "11", x2: "12", y2: "16" }
            line { x1: "12", y1: "8", x2: "12", y2: "8.01" }
        },
        "note" => rsx! {
            path { d: "M6 3.5h8l4 4v13H6V3.5Z" }
            polyline { points: "14 3.5 14 7.5 18 7.5" }
            line { x1: "9", y1: "12", x2: "15", y2: "12" }
            line { x1: "9", y1: "15.5", x2: "15", y2: "15.5" }
        },
        "moon" => rsx! {
            path { d: "M20 14.5A8.5 8.5 0 1 1 9.5 4a6.8 6.8 0 0 0 10.5 10.5Z" }
        },
        "home" => rsx! {
            path { d: "M3.5 11 12 4l8.5 7" }
            path { d: "M5.5 9.5V20h13V9.5" }
            path { d: "M10 20v-5.5h4V20" }
        },
        "clipboard" => rsx! {
            rect { x: "5", y: "4.5", width: "14", height: "16", rx: "2" }
            path { d: "M9 4.5V3h6v1.5" }
            line { x1: "8.5", y1: "10", x2: "15.5", y2: "10" }
            line { x1: "8.5", y1: "13.5", x2: "15.5", y2: "13.5" }
            line { x1: "8.5", y1: "17", x2: "13", y2: "17" }
        },
        "lock" => rsx! {
            rect { x: "5", y: "10.5", width: "14", height: "10", rx: "2" }
            path { d: "M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5" }
            line { x1: "12", y1: "14.5", x2: "12", y2: "17" }
        },
        "book" => rsx! {
            path { d: "M4 5.5A2.5 2.5 0 0 1 6.5 3H20v15H6.5A2.5 2.5 0 0 0 4 20.5V5.5Z" }
            line { x1: "4", y1: "18", x2: "20", y2: "18" }
        },
        "send" => rsx! {
            path { d: "M4 4.5 20 12 4 19.5l2.5-7.5L4 4.5Z" }
            line { x1: "6.5", y1: "12", x2: "20", y2: "12" }
        },
        "edit" => rsx! {
            path { d: "M4.5 19.5h4L19 9l-4-4L4.5 15.5v4Z" }
            line { x1: "13", y1: "7", x2: "17", y2: "11" }
        },
        "chart" => rsx! {
            line { x1: "4", y1: "20", x2: "20", y2: "20" }
            rect { x: "6", y: "12", width: "3", height: "8" }
            rect { x: "10.5", y: "8", width: "3", height: "12" }
            rect { x: "15", y: "4.5", width: "3", height: "15.5" }
        },
        _ => rsx! {},
    };

    rsx! {
        svg {
            class: "icon",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            {glyph}
        }
    }
}
