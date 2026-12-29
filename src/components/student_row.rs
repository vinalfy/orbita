//! Baris siswa untuk daftar (tinggi >= 48dp, seluruh baris bisa ditap).

use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::icons::Icon;
use crate::model::Student;

#[component]
pub fn StudentRow(student: Student, on_select: EventHandler<String>) -> Element {
    let id = student.id.clone();

    rsx! {
        button {
            class: "student-row",
            r#type: "button",
            onclick: move |_| on_select.call(id.clone()),
            Avatar { name: student.name.clone(), size: 40 }
            span { class: "student-row-main",
                span { class: "student-row-name", "{student.name}" }
                span { class: "student-row-meta", "Kelas {student.kelas}" }
            }
            span { class: "student-row-chevron", {Icon("chevron_right", 20)} }
        }
    }
}
