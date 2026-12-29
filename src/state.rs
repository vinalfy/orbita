//! State aplikasi: sesi login, peran, tema, layar, back-stack, overlay, dan data dari server.
//! Navigasi tanpa router: `enum Screen` + back-stack + flag overlay.

use std::time::{Duration, Instant};

use dioxus::prelude::*;

use crate::api::{self, BootstrapRes, LoginRes};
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
    pub fn label(self) -> &'static str {
        match self {
            Role::GuruMapel => "Guru Mapel",
            Role::WaliKelas => "Wali Kelas",
            Role::Bk => "BK",
        }
    }

    /// Peran ditentukan server saat login; aplikasi tidak pernah memilih peran sendiri.
    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "GuruMapel" => Some(Role::GuruMapel),
            "WaliKelas" => Some(Role::WaliKelas),
            "Bk" => Some(Role::Bk),
            _ => None,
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
    SiswaDetail,
    KelasSaya,
    Kasus,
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
    /// Sheet berisi isian: Back membuka konfirmasi buang, bukan menutup sheet.
    AskDiscard,
    Popped,
    AtRoot,
    Exit,
}

/// Hanya BK yang boleh membaca isi catatan konseling.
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
    /// `None` = belum login (layar masuk).
    pub role: Signal<Option<Role>>,
    /// Token sesi dari server; dipakai di header Authorization.
    pub token: Signal<String>,
    /// Nama akun yang login (mis. "Guru Contoh").
    pub nama: Signal<String>,
    /// Username akun yang login.
    pub username: Signal<String>,
    /// Alamat server yang dipakai sesi ini (bisa diubah di layar masuk).
    pub base_url: Signal<String>,
    pub theme: Signal<Theme>,
    pub screen: Signal<Screen>,
    /// Riwayat layar untuk tombol Back. Layar paling atas ada di indeks terakhir.
    pub back: Signal<Vec<Screen>>,
    pub sheet_open: Signal<bool>,
    /// Siswa yang sudah terpilih saat sheet "Catat kejadian" dibuka dari Detail Siswa.
    pub sheet_preset_student: Signal<Option<String>>,
    /// Sheet "Catat kejadian" berisi isian yang belum disimpan.
    pub sheet_dirty: Signal<bool>,
    /// Dialog konfirmasi "Buang catatan?" sedang tampil di atas sheet.
    pub sheet_discard_open: Signal<bool>,
    /// Sheet pratinjau pesan orang tua untuk siswa terpilih sedang tampil.
    pub pesan_open: Signal<bool>,
    pub profile_open: Signal<bool>,
    pub selected_student: Signal<Option<String>>,
    pub selected_kasus: Signal<Option<String>>,
    pub data: Signal<AppData>,
    /// Petunjuk singkat setelah aksi berhasil (mis. kejadian tersimpan).
    pub toast: Signal<Option<String>>,
    /// Petunjuk "Tekan sekali lagi untuk keluar" sedang tampil.
    pub exit_hint: Signal<bool>,
    last_root_back: Signal<Option<Instant>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            role: Signal::new(None),
            token: Signal::new(String::new()),
            nama: Signal::new(String::new()),
            username: Signal::new(String::new()),
            base_url: Signal::new(api::default_server_url().to_string()),
            theme: Signal::new(Theme::Light),
            screen: Signal::new(Screen::HariIni),
            back: Signal::new(Vec::new()),
            sheet_open: Signal::new(false),
            sheet_preset_student: Signal::new(None),
            sheet_dirty: Signal::new(false),
            sheet_discard_open: Signal::new(false),
            pesan_open: Signal::new(false),
            profile_open: Signal::new(false),
            selected_student: Signal::new(None),
            selected_kasus: Signal::new(None),
            data: Signal::new(AppData::default()),
            toast: Signal::new(None),
            exit_hint: Signal::new(false),
            last_root_back: Signal::new(None),
        }
    }

    /// Simpan sesi hasil login server dan data awal yang sudah difilter per peran.
    pub fn login_success(
        &mut self,
        base: String,
        username: String,
        res: LoginRes,
        role: Role,
        boot: BootstrapRes,
    ) {
        *self.token.write() = res.token;
        *self.nama.write() = boot.nama;
        *self.username.write() = username;
        *self.base_url.write() = base;
        *self.role.write() = Some(role);
        *self.data.write() = boot.data;
        *self.screen.write() = Screen::HariIni;
        self.back.write().clear();
        *self.selected_student.write() = None;
        *self.selected_kasus.write() = None;
        self.close_sheet();
        *self.pesan_open.write() = false;
        *self.profile_open.write() = false;
        *self.toast.write() = None;
        self.reset_exit_hint();
    }

    /// Keluar: matikan sesi di server (tanpa menunggu) lalu kembali ke layar masuk.
    pub fn logout(&mut self) {
        let token = self.token.read().clone();
        let base = self.base_url.read().clone();
        if !token.is_empty() {
            spawn(async move {
                api::logout(&base, &token).await;
            });
        }
        *self.token.write() = String::new();
        *self.nama.write() = String::new();
        *self.username.write() = String::new();
        *self.role.write() = None;
        *self.data.write() = AppData::default();
        *self.screen.write() = Screen::HariIni;
        self.back.write().clear();
        *self.selected_student.write() = None;
        *self.selected_kasus.write() = None;
        self.close_sheet();
        *self.pesan_open.write() = false;
        *self.profile_open.write() = false;
        *self.toast.write() = None;
        self.reset_exit_hint();
    }

    fn reset_exit_hint(&mut self) {
        *self.exit_hint.write() = false;
        *self.last_root_back.write() = None;
    }

    /// Buka layar baru (mis. dari kartu/baris) dan simpan layar sekarang ke back-stack.
    pub fn navigate(&mut self, target: Screen) {
        self.reset_exit_hint();
        let current = *self.screen.read();
        if current == target {
            return;
        }
        self.close_sheet();
        *self.pesan_open.write() = false;
        *self.profile_open.write() = false;
        self.back.write().push(current);
        *self.screen.write() = target;
    }

    /// Pilih siswa lalu buka layar Detail Siswa (dipakai daftar "perlu perhatian" & daftar siswa).
    pub fn open_student(&mut self, id: String) {
        *self.selected_student.write() = Some(id);
        self.navigate(Screen::SiswaDetail);
    }

    /// Pilih kasus lalu buka layar Detail Kasus (khusus BK).
    pub fn open_kasus(&mut self, id: String) {
        *self.selected_kasus.write() = Some(id);
        self.navigate(Screen::KasusDetail);
    }

    /// Pindah tab bottom nav: kalau target ada di back-stack, potong sampai sana;
    /// kalau tidak, dorong layar sekarang supaya Back tetap bisa kembali.
    pub fn jump_tab(&mut self, target: Screen) {
        self.reset_exit_hint();
        let current = *self.screen.read();
        if current == target {
            return;
        }
        self.close_sheet();
        *self.pesan_open.write() = false;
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
        if *self.sheet_discard_open.read() {
            *self.sheet_discard_open.write() = false;
            return BackOutcome::ClosedOverlay;
        }
        if *self.sheet_open.read() {
            if *self.sheet_dirty.read() {
                *self.sheet_discard_open.write() = true;
                return BackOutcome::AskDiscard;
            }
            self.close_sheet();
            return BackOutcome::ClosedOverlay;
        }
        if *self.pesan_open.read() {
            *self.pesan_open.write() = false;
            return BackOutcome::ClosedOverlay;
        }

        let prev = self.back.write().pop();
        if let Some(prev) = prev {
            if prev != Screen::SiswaDetail {
                *self.selected_student.write() = None;
            }
            if prev != Screen::KasusDetail {
                *self.selected_kasus.write() = None;
            }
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
                    sleep_ms(ROOT_BACK_WINDOW.as_millis() as u64).await;
                    if *hint.read() {
                        *hint.write() = false;
                    }
                    *last.write() = None;
                });
            }
            _ => {}
        }
    }

    pub fn toggle_theme(&mut self) {
        let next = self.theme.read().toggled();
        *self.theme.write() = next;
    }

    pub fn set_theme(&mut self, theme: Theme) {
        *self.theme.write() = theme;
    }

    /// Buka sheet "Catat kejadian" dari FAB (siswa belum dipilih).
    pub fn open_sheet(&mut self) {
        self.open_sheet_with(None);
    }

    /// Buka sheet "Catat kejadian" dengan siswa yang sudah terpilih (dari Detail Siswa).
    pub fn open_sheet_for(&mut self, student_id: String) {
        self.open_sheet_with(Some(student_id));
    }

    fn open_sheet_with(&mut self, preset: Option<String>) {
        *self.profile_open.write() = false;
        *self.pesan_open.write() = false;
        *self.sheet_preset_student.write() = preset;
        *self.sheet_dirty.write() = false;
        *self.sheet_discard_open.write() = false;
        *self.sheet_open.write() = true;
        self.reset_exit_hint();
    }

    /// Tutup yang diminta pengguna (tombol X, backdrop, Batal): minta konfirmasi bila ada isian.
    pub fn request_close_sheet(&mut self) {
        if !*self.sheet_open.read() {
            return;
        }
        if *self.sheet_dirty.read() {
            *self.sheet_discard_open.write() = true;
        } else {
            self.close_sheet();
        }
    }

    pub fn open_profile(&mut self) {
        self.close_sheet();
        *self.pesan_open.write() = false;
        *self.profile_open.write() = true;
        self.reset_exit_hint();
    }

    /// Buka pratinjau pesan orang tua untuk siswa terpilih (tidak membuka aplikasi lain).
    pub fn open_pesan(&mut self) {
        self.close_sheet();
        *self.profile_open.write() = false;
        *self.pesan_open.write() = true;
        self.reset_exit_hint();
    }

    pub fn close_pesan(&mut self) {
        *self.pesan_open.write() = false;
    }

    pub fn close_sheet(&mut self) {
        *self.sheet_open.write() = false;
        *self.sheet_preset_student.write() = None;
        *self.sheet_dirty.write() = false;
        *self.sheet_discard_open.write() = false;
    }

    /// Tampilkan pesan singkat (mis. "Kejadian tersimpan") lalu hilang sendiri.
    pub fn show_toast(&mut self, message: String) {
        *self.toast.write() = Some(message.clone());
        let mut toast = self.toast;
        spawn(async move {
            sleep_ms(2600).await;
            if toast.read().as_deref() == Some(message.as_str()) {
                *toast.write() = None;
            }
        });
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

/// Tunggu `ms` milidetik. Timer lewat `setTimeout` di webview, karena penggerak
/// waktu tokio tidak selalu aktif di runtime Android.
async fn sleep_ms(ms: u64) {
    let mut eval = document::eval(&format!(
        "setTimeout(() => dioxus.send('ok'), {ms});"
    ));
    let _ = eval.recv::<String>().await;
}

