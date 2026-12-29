//! State aplikasi: peran, tema, layar, back-stack, overlay, dan data dummy.
//! Navigasi tanpa router: `enum Screen` + back-stack + flag overlay.

use std::time::{Duration, Instant};

use dioxus::prelude::*;

use crate::model::AppData;

/// Batas waktu tekan-Back dua kali di layar paling awal.
const ROOT_BACK_WINDOW: Duration = Duration::from_millis(2000);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    GuruMapel,
    WaliKelas,
    Bk,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::GuruMapel, Role::WaliKelas, Role::Bk];

    pub fn label(self) -> &'static str {
        match self {
            Role::GuruMapel => "Guru Mapel",
            Role::WaliKelas => "Wali Kelas",
            Role::Bk => "BK",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Role::GuruMapel => "Catat kejadian kelas dengan cepat.",
            Role::WaliKelas => "Pantau ringkasan kelas dan hubungi orang tua.",
            Role::Bk => "Tindak lanjuti kasus dan catat konseling.",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Role::GuruMapel => "user",
            Role::WaliKelas => "users",
            Role::Bk => "shield",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn toggled(self) -> Theme {
        match self {
            Theme::Light => Theme::Dark,
            Theme::Dark => Theme::Light,
        }
    }

    pub fn attr(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    HariIni,
    Siswa,
    #[allow(dead_code)] // dibuka mulai Task 7 (detail siswa)
    SiswaDetail,
    KelasSaya,
    Kasus,
    #[allow(dead_code)] // dibuka mulai Task 7 (detail kasus)
    KasusDetail,
}

impl Screen {
    pub fn title(self) -> &'static str {
        match self {
            Screen::HariIni => "Hari Ini",
            Screen::Siswa => "Siswa",
            Screen::SiswaDetail => "Detail Siswa",
            Screen::KelasSaya => "Kelas Saya",
            Screen::Kasus => "Kasus",
            Screen::KasusDetail => "Detail Kasus",
        }
    }

    pub fn is_detail(self) -> bool {
        matches!(self, Screen::SiswaDetail | Screen::KasusDetail)
    }
}

/// Hasil satu tekanan tombol Back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BackOutcome {
    ClosedOverlay,
    Popped,
    AtRoot,
    Exit,
}

/// Hanya BK yang boleh membaca isi catatan konseling.
#[allow(dead_code)] // dipakai mulai Task 7 (detail siswa / kasus)
pub fn can_read_konseling(role: Role) -> bool {
    matches!(role, Role::Bk)
}

/// Item bottom nav per peran: (layar, label).
pub fn menu_for(role: Role) -> Vec<(Screen, &'static str)> {
    match role {
        Role::GuruMapel => vec![(Screen::HariIni, "Hari Ini"), (Screen::Siswa, "Siswa")],
        Role::WaliKelas => vec![
            (Screen::HariIni, "Hari Ini"),
            (Screen::KelasSaya, "Kelas Saya"),
            (Screen::Siswa, "Siswa"),
        ],
        Role::Bk => vec![
            (Screen::HariIni, "Hari Ini"),
            (Screen::Kasus, "Kasus"),
            (Screen::Siswa, "Siswa"),
        ],
    }
}

pub fn nav_icon(screen: Screen) -> &'static str {
    match screen {
        Screen::HariIni => "calendar",
        Screen::KelasSaya => "users",
        Screen::Kasus => "shield",
        Screen::Siswa => "user",
        _ => "calendar",
    }
}

#[derive(Clone, Copy)]
pub struct AppState {
    /// `None` = masih di layar pembuka (pilih peran).
    pub role: Signal<Option<Role>>,
    pub theme: Signal<Theme>,
    pub screen: Signal<Screen>,
    /// Riwayat layar untuk tombol Back. Layar paling atas ada di indeks terakhir.
    pub back: Signal<Vec<Screen>>,
    pub sheet_open: Signal<bool>,
    pub profile_open: Signal<bool>,
    pub selected_student: Signal<Option<String>>,
    pub selected_kasus: Signal<Option<String>>,
    #[allow(dead_code)] // dipakai mulai Task 7 (layar data)
    pub data: Signal<AppData>,
    /// Petunjuk "Tekan sekali lagi untuk keluar" sedang tampil.
    pub exit_hint: Signal<bool>,
    last_root_back: Signal<Option<Instant>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            role: Signal::new(None),
            theme: Signal::new(Theme::Light),
            screen: Signal::new(Screen::HariIni),
            back: Signal::new(Vec::new()),
            sheet_open: Signal::new(false),
            profile_open: Signal::new(false),
            selected_student: Signal::new(None),
            selected_kasus: Signal::new(None),
            data: Signal::new(AppData::dummy()),
            exit_hint: Signal::new(false),
            last_root_back: Signal::new(None),
        }
    }

    fn reset_exit_hint(&mut self) {
        *self.exit_hint.write() = false;
        *self.last_root_back.write() = None;
    }

    /// Buka layar baru (mis. dari kartu/baris) dan simpan layar sekarang ke back-stack.
    #[allow(dead_code)] // dipakai mulai Task 7 (kartu siswa)
    pub fn navigate(&mut self, target: Screen) {
        self.reset_exit_hint();
        let current = *self.screen.read();
        if current == target {
            return;
        }
        *self.sheet_open.write() = false;
        *self.profile_open.write() = false;
        self.back.write().push(current);
        *self.screen.write() = target;
    }

    /// Pindah tab bottom nav: kalau target ada di back-stack, potong sampai sana;
    /// kalau tidak, dorong layar sekarang supaya Back tetap bisa kembali.
    pub fn jump_tab(&mut self, target: Screen) {
        self.reset_exit_hint();
        let current = *self.screen.read();
        if current == target {
            return;
        }
        *self.sheet_open.write() = false;
        *self.profile_open.write() = false;
        {
            let mut back = self.back.write();
            if let Some(pos) = back.iter().rposition(|s| *s == target) {
                back.truncate(pos);
            } else {
                back.push(current);
            }
        }
        *self.screen.write() = target;
    }

    /// Logika tombol Back: overlay dulu, lalu pop back-stack, lalu double-back untuk keluar.
    pub fn go_back(&mut self) -> BackOutcome {
        if *self.profile_open.read() {
            *self.profile_open.write() = false;
            return BackOutcome::ClosedOverlay;
        }
        if *self.sheet_open.read() {
            *self.sheet_open.write() = false;
            return BackOutcome::ClosedOverlay;
        }

        let prev = self.back.write().pop();
        if let Some(prev) = prev {
            *self.screen.write() = prev;
            return BackOutcome::Popped;
        }

        let now = Instant::now();
        let again = match *self.last_root_back.read() {
            Some(t) => now.duration_since(t) < ROOT_BACK_WINDOW,
            None => false,
        };
        if again {
            *self.last_root_back.write() = None;
            *self.exit_hint.write() = false;
            BackOutcome::Exit
        } else {
            *self.last_root_back.write() = Some(now);
            *self.exit_hint.write() = true;
            BackOutcome::AtRoot
        }
    }

    /// Tekan Back dari UI (tombol Android atau Escape di desktop). Keluar bila sudah dua kali.
    pub fn press_back(&mut self) {
        match self.go_back() {
            BackOutcome::Exit => request_exit(),
            BackOutcome::AtRoot => {
                let mut hint = self.exit_hint;
                let mut last = self.last_root_back;
                spawn(async move {
                    tokio::time::sleep(ROOT_BACK_WINDOW).await;
                    if *hint.read() {
                        *hint.write() = false;
                    }
                    *last.write() = None;
                });
            }
            _ => {}
        }
    }

    /// Ganti peran: kembali ke Hari Ini peran itu, reset back-stack & pilihan.
    pub fn switch_role(&mut self, role: Role) {
        *self.role.write() = Some(role);
        *self.screen.write() = Screen::HariIni;
        self.back.write().clear();
        *self.selected_student.write() = None;
        *self.selected_kasus.write() = None;
        *self.sheet_open.write() = false;
        *self.profile_open.write() = false;
        self.reset_exit_hint();
    }

    pub fn toggle_theme(&mut self) {
        let next = self.theme.read().toggled();
        *self.theme.write() = next;
    }

    pub fn set_theme(&mut self, theme: Theme) {
        *self.theme.write() = theme;
    }

    pub fn open_sheet(&mut self) {
        *self.profile_open.write() = false;
        *self.sheet_open.write() = true;
        self.reset_exit_hint();
    }

    pub fn open_profile(&mut self) {
        *self.sheet_open.write() = false;
        *self.profile_open.write() = true;
        self.reset_exit_hint();
    }

    pub fn close_sheet(&mut self) {
        *self.sheet_open.write() = false;
    }

    pub fn close_profile(&mut self) {
        *self.profile_open.write() = false;
    }
}

pub fn use_app_state() -> AppState {
    use_context::<AppState>()
}

fn request_exit() {
    #[cfg(target_os = "android")]
    crate::android::bridge::exit_app();
    #[cfg(not(target_os = "android"))]
    std::process::exit(0);
}
