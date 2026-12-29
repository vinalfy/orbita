//! State aplikasi Orbita: sesi login, peran, layar, back-stack, overlay, dan data dari server.
//! Navigasi tanpa router: `enum Screen` + back-stack + flag overlay.

use std::time::{Duration, Instant};

use dioxus::prelude::*;

use crate::api::{self, BootstrapRes, LoginRes};
use crate::model::{AgentResponse, AppData, Jadwal, ModeSesi};

pub use crate::model::Peran;

/// Batas waktu tekan-Back dua kali di layar paling awal.
const ROOT_BACK_WINDOW: Duration = Duration::from_millis(2000);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Beranda,
    Jadwal,
    SesiKelas,
    Siswa,
    SiswaDetail,
    KelasWali,
    RuangBk,
    SaranOrbit,
    GantiPin,
}

impl Screen {
    pub fn title(self) -> &'static str {
        match self {
            Screen::Beranda => "Beranda",
            Screen::Jadwal => "Jadwal",
            Screen::SesiKelas => "Sesi Kelas",
            Screen::Siswa => "Siswa",
            Screen::SiswaDetail => "Detail Siswa",
            Screen::KelasWali => "Kelas Wali",
            Screen::RuangBk => "Ruang BK",
            Screen::SaranOrbit => "Saran Orbit",
            Screen::GantiPin => "Ganti PIN",
        }
    }

    pub fn is_tab(self) -> bool {
        matches!(
            self,
            Screen::Beranda | Screen::Jadwal | Screen::KelasWali | Screen::RuangBk
        )
    }

    pub fn is_detail(self) -> bool {
        matches!(
            self,
            Screen::SesiKelas | Screen::Siswa | Screen::SiswaDetail | Screen::SaranOrbit
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabProfil {
    Ringkasan,
    Absensi,
    Nilai,
    Rapor,
    Catatan,
}

impl TabProfil {
    pub fn label(self) -> &'static str {
        match self {
            TabProfil::Ringkasan => "Ringkasan",
            TabProfil::Absensi => "Absensi",
            TabProfil::Nilai => "Nilai",
            TabProfil::Rapor => "Rapor",
            TabProfil::Catatan => "Catatan",
        }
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

/// Catatan konseling hanya boleh dibaca BK, saat mode BK, dan di layar Ruang BK.
pub fn can_read_konseling(roles: &[Peran], mode: ModeSesi, screen: Screen) -> bool {
    roles.contains(&Peran::Bk) && mode == ModeSesi::Bk && screen == Screen::RuangBk
}

pub fn can_access_screen(roles: &[Peran], screen: Screen) -> bool {
    match screen {
        Screen::KelasWali => roles.contains(&Peran::WaliKelas),
        Screen::RuangBk => roles.contains(&Peran::Bk),
        _ => true,
    }
}

/// Item bottom nav mengikuti semua peran akun.
pub fn menu_for(roles: &[Peran]) -> Vec<(Screen, &'static str)> {
    let mut out = vec![
        (Screen::Beranda, "Beranda"),
        (Screen::Jadwal, "Jadwal"),
    ];
    if roles.contains(&Peran::WaliKelas) {
        out.push((Screen::KelasWali, "Kelas Wali"));
    }
    if roles.contains(&Peran::Bk) {
        out.push((Screen::RuangBk, "Ruang BK"));
    }
    out
}

pub fn nav_icon(screen: Screen) -> &'static str {
    match screen {
        Screen::Beranda => "home",
        Screen::Jadwal => "calendar",
        Screen::KelasWali => "users",
        Screen::RuangBk => "shield",
        Screen::Siswa | Screen::SiswaDetail => "user",
        Screen::SesiKelas => "clipboard",
        Screen::SaranOrbit => "chat",
        Screen::GantiPin => "lock",
    }
}

#[derive(Clone, Copy)]
pub struct AppState {
    /// Peran akun dari server. Bisa lebih dari satu.
    pub roles: Signal<Vec<Peran>>,
    pub must_change_pin: Signal<bool>,
    pub token: Signal<String>,
    pub nama: Signal<String>,
    pub gelar: Signal<String>,
    pub username: Signal<String>,
    pub base_url: Signal<String>,
    pub screen: Signal<Screen>,
    pub back: Signal<Vec<Screen>>,
    pub profile_open: Signal<bool>,
    pub selected_student: Signal<Option<String>>,
    pub selected_jadwal: Signal<Option<Jadwal>>,
    pub tab_profil_aktif: Signal<TabProfil>,
    pub draft_absensi: Signal<Vec<crate::model::AbsensiSiswa>>,
    pub sesi_aktif: Signal<Option<crate::model::SesiKelas>>,
    pub saran_terpilih: Signal<Option<String>>,
    pub mode: Signal<ModeSesi>,
    pub filter_kelas: Signal<Option<String>>,
    pub data: Signal<AppData>,
    pub toast: Signal<Option<String>>,
    pub exit_hint: Signal<bool>,
    /// Run Orbit Agent aktif (langkah, status, ringkasan, riwayat persetujuan).
    pub agent: Signal<Option<AgentResponse>>,
    /// Sedang memuat status atau memproses aksi agen.
    pub agent_loading: Signal<bool>,
    /// Sedang mengirim perintah baru ke agen.
    pub agent_kirim: Signal<bool>,
    pub agent_error: Signal<Option<String>>,
    last_root_back: Signal<Option<Instant>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            roles: Signal::new(Vec::new()),
            must_change_pin: Signal::new(false),
            token: Signal::new(String::new()),
            nama: Signal::new(String::new()),
            gelar: Signal::new(String::new()),
            username: Signal::new(String::new()),
            base_url: Signal::new(api::default_server_url().to_string()),
            screen: Signal::new(Screen::Beranda),
            back: Signal::new(Vec::new()),
            profile_open: Signal::new(false),
            selected_student: Signal::new(None),
            selected_jadwal: Signal::new(None),
            tab_profil_aktif: Signal::new(TabProfil::Ringkasan),
            draft_absensi: Signal::new(Vec::new()),
            sesi_aktif: Signal::new(None),
            saran_terpilih: Signal::new(None),
            mode: Signal::new(ModeSesi::Mengajar),
            filter_kelas: Signal::new(None),
            data: Signal::new(AppData::default()),
            toast: Signal::new(None),
            exit_hint: Signal::new(false),
            agent: Signal::new(None),
            agent_loading: Signal::new(false),
            agent_kirim: Signal::new(false),
            agent_error: Signal::new(None),
            last_root_back: Signal::new(None),
        }
    }

    pub fn nama_lengkap(&self) -> String {
        crate::model::format_nama_gelar(&self.nama.read(), &self.gelar.read())
    }

    pub fn login_success(
        &mut self,
        base: String,
        username: String,
        res: LoginRes,
        boot: BootstrapRes,
    ) -> Result<(), String> {
        let roles = match boot.peran_list() {
            Some(Ok(r)) => r,
            Some(Err(e)) => return Err(e),
            None => res.peran_list()?,
        };
        let must_change = res.must_change_pin || boot.must_change_pin;
        let nama = if !boot.nama.trim().is_empty() {
            boot.nama.clone()
        } else if let Some(g) = &boot.data.guru {
            if !g.nama.trim().is_empty() {
                g.nama.clone()
            } else {
                res.nama.clone()
            }
        } else {
            res.nama.clone()
        };
        let gelar = if !boot.gelar.trim().is_empty() {
            boot.gelar.clone()
        } else if let Some(g) = &boot.data.guru {
            if !g.gelar.trim().is_empty() {
                g.gelar.clone()
            } else {
                res.gelar.clone()
            }
        } else {
            res.gelar.clone()
        };

        let username = if username.trim().is_empty() {
            res.username
        } else {
            username
        };
        *self.token.write() = res.token;
        *self.nama.write() = nama;
        *self.gelar.write() = gelar;
        *self.username.write() = username;
        *self.base_url.write() = base;
        *self.roles.write() = roles;
        *self.must_change_pin.write() = must_change;
        *self.data.write() = boot.data;
        *self.screen.write() = if must_change {
            Screen::GantiPin
        } else {
            Screen::Beranda
        };
        self.back.write().clear();
        *self.profile_open.write() = false;
        *self.selected_student.write() = None;
        *self.selected_jadwal.write() = None;
        *self.tab_profil_aktif.write() = TabProfil::Ringkasan;
        *self.draft_absensi.write() = Vec::new();
        *self.sesi_aktif.write() = None;
        *self.saran_terpilih.write() = None;
        *self.filter_kelas.write() = None;
        *self.mode.write() = ModeSesi::Mengajar;
        *self.toast.write() = None;
        self.reset_agent();
        self.reset_exit_hint();
        Ok(())
    }

    pub fn pin_changed(&mut self) {
        *self.must_change_pin.write() = false;
        self.back.write().clear();
        *self.screen.write() = Screen::Beranda;
        *self.mode.write() = ModeSesi::Mengajar;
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
        *self.gelar.write() = String::new();
        *self.username.write() = String::new();
        *self.roles.write() = Vec::new();
        *self.must_change_pin.write() = false;
        *self.data.write() = AppData::default();
        *self.screen.write() = Screen::Beranda;
        *self.mode.write() = ModeSesi::Mengajar;
        self.back.write().clear();
        *self.profile_open.write() = false;
        *self.selected_student.write() = None;
        *self.selected_jadwal.write() = None;
        *self.tab_profil_aktif.write() = TabProfil::Ringkasan;
        *self.draft_absensi.write() = Vec::new();
        *self.sesi_aktif.write() = None;
        *self.saran_terpilih.write() = None;
        *self.filter_kelas.write() = None;
        *self.toast.write() = None;
        self.reset_agent();
        self.reset_exit_hint();
    }

    pub fn reset_agent(&mut self) {
        *self.agent.write() = None;
        *self.agent_loading.write() = false;
        *self.agent_kirim.write() = false;
        *self.agent_error.write() = None;
    }

    /// Simpan respons agen terbaru dan bersihkan galat aksi.
    pub fn terapkan_agen(&mut self, res: AgentResponse) {
        *self.agent.write() = Some(res);
        *self.agent_error.write() = None;
    }

    fn reset_exit_hint(&mut self) {
        *self.exit_hint.write() = false;
        *self.last_root_back.write() = None;
    }

    /// Buka layar baru dan simpan layar sekarang ke back-stack.
    pub fn navigate(&mut self, target: Screen) {
        if *self.must_change_pin.read() && target != Screen::GantiPin {
            return;
        }
        let roles = self.roles.read().clone();
        if !can_access_screen(&roles, target) {
            return;
        }
        self.reset_exit_hint();
        let current = *self.screen.read();
        if current == target {
            return;
        }
        *self.profile_open.write() = false;
        match target {
            Screen::RuangBk => *self.mode.write() = ModeSesi::Bk,
            Screen::SesiKelas | Screen::SiswaDetail => {}
            _ => *self.mode.write() = ModeSesi::Mengajar,
        }
        self.back.write().push(current);
        *self.screen.write() = target;
    }

    pub fn open_sesi(&mut self, jadwal: Jadwal) {
        if *self.must_change_pin.read() {
            return;
        }
        *self.mode.write() = jadwal.mode;
        *self.selected_jadwal.write() = Some(jadwal);
        *self.sesi_aktif.write() = None;
        *self.draft_absensi.write() = Vec::new();
        self.navigate(Screen::SesiKelas);
    }

    pub fn open_student(&mut self, id: String) {
        *self.selected_student.write() = Some(id);
        *self.tab_profil_aktif.write() = TabProfil::Ringkasan;
        self.navigate(Screen::SiswaDetail);
    }

    pub fn open_siswa_list(&mut self, kelas: Option<String>) {
        *self.filter_kelas.write() = kelas;
        self.navigate(Screen::Siswa);
    }

    pub fn open_saran(&mut self, id: String) {
        *self.saran_terpilih.write() = Some(id);
        self.navigate(Screen::SaranOrbit);
    }

    /// Pindah tab bottom nav: kalau target ada di back-stack, potong sampai sana.
    pub fn jump_tab(&mut self, target: Screen) {
        if *self.must_change_pin.read() {
            return;
        }
        let roles = self.roles.read().clone();
        if !target.is_tab() || !can_access_screen(&roles, target) {
            return;
        }
        self.reset_exit_hint();
        let current = *self.screen.read();
        if current == target {
            *self.profile_open.write() = false;
            return;
        }
        *self.profile_open.write() = false;
        *self.mode.write() = if target == Screen::RuangBk {
            ModeSesi::Bk
        } else {
            ModeSesi::Mengajar
        };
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

    /// Logika tombol Back: overlay, lalu pop back-stack, lalu double-back untuk keluar.
    pub fn go_back(&mut self) -> BackOutcome {
        if *self.profile_open.read() {
            *self.profile_open.write() = false;
            return BackOutcome::ClosedOverlay;
        }
        // Wajib ganti PIN: jangan pernah pop ke layar lain.
        if *self.must_change_pin.read() && *self.screen.read() == Screen::GantiPin {
            self.back.write().clear();
        }

        let roles = self.roles.read().clone();
        let mut popped: Option<Screen> = None;
        {
            let mut back = self.back.write();
            while let Some(prev) = back.pop() {
                if prev != Screen::GantiPin && can_access_screen(&roles, prev) {
                    popped = Some(prev);
                    break;
                }
            }
        }
        if let Some(prev) = popped {
            let current = *self.screen.read();
            if prev != Screen::SiswaDetail {
                *self.selected_student.write() = None;
            }
            if prev != Screen::SaranOrbit {
                *self.saran_terpilih.write() = None;
            }
            if prev != Screen::Siswa {
                *self.filter_kelas.write() = None;
            }
            if prev != Screen::SesiKelas {
                *self.sesi_aktif.write() = None;
                *self.draft_absensi.write() = Vec::new();
            }
            *self.mode.write() = if prev == Screen::RuangBk {
                ModeSesi::Bk
            } else if current == Screen::SesiKelas || current == Screen::SiswaDetail {
                *self.mode.read()
            } else {
                ModeSesi::Mengajar
            };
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

    pub fn open_profile(&mut self) {
        if *self.must_change_pin.read() {
            return;
        }
        *self.profile_open.write() = true;
        self.reset_exit_hint();
    }

    pub fn close_profile(&mut self) {
        *self.profile_open.write() = false;
    }

    /// Tampilkan pesan singkat lalu hilang sendiri.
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

async fn sleep_ms(ms: u64) {
    let mut eval = document::eval(&format!(
        "setTimeout(() => dioxus.send('ok'), {ms});"
    ));
    let _ = eval.recv::<String>().await;
}
