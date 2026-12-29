//! Daftar "perlu perhatian hari ini": siswa dikelompokkan per alasan
//! (sering tidak hadir / pelanggaran baru / konseling / tindak lanjut belum selesai).
//! Isi catatan konseling tidak pernah dirender untuk peran selain BK.

use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::badge::Badge;
use crate::components::icons::Icon;
use crate::model::{AppData, Student, HARI_INI_DUMMY};
use crate::state::{can_read_konseling, use_app_state, Role};

struct Item {
    student: Student,
    badge_status: &'static str,
    badge_text: String,
    detail: Option<String>,
}

struct Group {
    key: &'static str,
    icon: &'static str,
    title: String,
    items: Vec<Item>,
}

fn push_unique(items: &mut Vec<Item>, item: Item) {
    if !items.iter().any(|i| i.student.id == item.student.id) {
        items.push(item);
    }
}

fn build_groups(data: &AppData, role: Role) -> Vec<Group> {
    let mut groups = Vec::new();

    // 1. Sering tidak hadir: tidak hadir >= 3 hari.
    let mut items = Vec::new();
    for a in data.absensi.iter().filter(|a| a.tidak_hadir >= 3) {
        if let Some(student) = data.student(&a.student_id) {
            push_unique(
                &mut items,
                Item {
                    student: student.clone(),
                    badge_status: "warning",
                    badge_text: format!("Tidak hadir {}x", a.tidak_hadir),
                    detail: None,
                },
            );
        }
    }
    if !items.is_empty() {
        groups.push(Group {
            key: "absen",
            icon: "calendar",
            title: "Sering tidak hadir".into(),
            items,
        });
    }

    // 2. Pelanggaran baru: kejadian berjenis Pelanggaran pada tanggal dummy "hari ini".
    let mut items = Vec::new();
    for k in data
        .kejadian
        .iter()
        .filter(|k| k.jenis == "Pelanggaran" && k.waktu.starts_with(HARI_INI_DUMMY))
    {
        if let Some(student) = data.student(&k.student_id) {
            push_unique(
                &mut items,
                Item {
                    student: student.clone(),
                    badge_status: "danger",
                    badge_text: "Pelanggaran".into(),
                    detail: Some(k.catatan.clone()),
                },
            );
        }
    }
    if !items.is_empty() {
        groups.push(Group {
            key: "pelanggaran",
            icon: "warning",
            title: "Pelanggaran baru".into(),
            items,
        });
    }

    // 3. Konseling. Selain BK hanya boleh tahu keberadaannya, tanpa isi/topik/tanggal.
    let mut items = Vec::new();
    if can_read_konseling(role) {
        for kasus in data.kasus.iter().filter(|k| !k.sesi_konseling.is_empty()) {
            if let Some(student) = data.student(&kasus.student_id) {
                push_unique(
                    &mut items,
                    Item {
                        student: student.clone(),
                        badge_status: "info",
                        badge_text: "Konseling".into(),
                        detail: Some(format!(
                            "{} · Sesi: {}",
                            kasus.judul,
                            kasus.sesi_konseling.join(", ")
                        )),
                    },
                );
            }
        }
        if !items.is_empty() {
            groups.push(Group {
                key: "konseling",
                icon: "shield",
                title: "Janji konseling".into(),
                items,
            });
        }
    } else {
        // Server hanya mengirim daftar id siswa yang punya catatan konseling (tanpa isi).
        for sid in &data.punya_konseling {
            if let Some(student) = data.student(sid) {
                push_unique(
                    &mut items,
                    Item {
                        student: student.clone(),
                        badge_status: "neutral",
                        badge_text: "Rahasia".into(),
                        detail: None,
                    },
                );
            }
        }
        if !items.is_empty() {
            groups.push(Group {
                key: "konseling",
                icon: "shield",
                title: "Ada catatan konseling (rahasia)".into(),
                items,
            });
        }
    }

    // 4. Tindak lanjut belum selesai.
    let mut items = Vec::new();
    for t in data.tindak_lanjut.iter().filter(|t| !t.selesai) {
        if let Some(student) = data.student(&t.student_id) {
            push_unique(
                &mut items,
                Item {
                    student: student.clone(),
                    badge_status: "warning",
                    badge_text: "Belum selesai".into(),
                    detail: Some(t.deskripsi.clone()),
                },
            );
        }
    }
    if !items.is_empty() {
        groups.push(Group {
            key: "tindak-lanjut",
            icon: "refresh",
            title: "Tindak lanjut belum selesai".into(),
            items,
        });
    }

    groups
}

#[component]
pub fn AttentionList() -> Element {
    let mut st = use_app_state();
    let role = st.role.read().unwrap_or(Role::GuruMapel);
    let groups = {
        let data = st.data.read();
        build_groups(&data, role)
    };

    if groups.is_empty() {
        return rsx! {
            div { class: "empty-state",
                {Icon("check", 24)}
                p { class: "empty-title", "Tidak ada siswa yang perlu perhatian hari ini." }
                p { class: "empty-text",
                    "Catatan baru dan tindak lanjut yang belum selesai akan muncul di sini."
                }
            }
        };
    }

    rsx! {
        for g in groups {
            section { key: "{g.key}", class: "attention-group",
                div { class: "group-head",
                    span { class: "group-icon", {Icon(g.icon, 18)} }
                    h2 { class: "group-title", "{g.title}" }
                    span { class: "group-count num", "{g.items.len()}" }
                }
                div { class: "card-list",
                    for item in g.items {
                        button {
                            key: "{item.student.id}",
                            class: "attention-item",
                            r#type: "button",
                            onclick: {
                                let id = item.student.id.clone();
                                move |_| st.open_student(id.clone())
                            },
                            Avatar { name: item.student.name.clone(), size: 40 }
                            span { class: "attention-main",
                                span { class: "attention-name", "{item.student.name}" }
                                span { class: "attention-tags",
                                    Badge { status: item.badge_status, "{item.badge_text}" }
                                    span { class: "attention-kelas", "Kelas {item.student.kelas}" }
                                }
                                if let Some(detail) = item.detail {
                                    span { class: "attention-detail", "{detail}" }
                                }
                            }
                            span { class: "attention-chevron", {Icon("chevron_right", 18)} }
                        }
                    }
                }
            }
        }
    }
}
