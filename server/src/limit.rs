//! Rate limit in-memory dan batas ukuran perintah agen.
//!
//! Kunci limiter adalah gabungan bucket + user_id dan (bila tersedia dari
//! `ConnectInfo`) IP klien. Di test `oneshot` tidak ada `ConnectInfo`, jadi
//! hanya bucket akun yang berlaku.

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;

use crate::auth::Session;

pub const WINDOW_SECS: u64 = 60;

pub const TANYA_PER_AKUN: u32 = 20;
pub const TANYA_PER_IP: u32 = 60;
pub const AGENT_PER_AKUN: u32 = 10;
pub const AGENT_PER_IP: u32 = 30;

pub const MAX_PERINTAH_CHARS: usize = 1000;
pub const MAX_RENCANA_LANGKAH: usize = 8;
pub const MAX_TOOL_ITERASI: usize = 6;
pub const VIKEY_MAX_TOKENS: u32 = 800;
pub const VIKEY_TIMEOUT_SECS: u64 = 30;

#[derive(Debug)]
struct Entry {
    window_start: Instant,
    count: u32,
}

#[derive(Default)]
struct Inner {
    entries: HashMap<String, Entry>,
    last_cleanup: Option<Instant>,
}

pub struct RateLimiter {
    inner: Mutex<Inner>,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
        }
    }

    /// Cek sekumpulan bucket (akun dan IP) tanpa menambah hitungan bila salah
    /// satu sudah melewati batas. Mengembalikan detik Retry-After bila ditolak.
    fn check(&self, buckets: &[(&str, u32)]) -> Result<(), u64> {
        self.check_at(buckets, Instant::now())
    }

    fn check_at(&self, buckets: &[(&str, u32)], now: Instant) -> Result<(), u64> {
        let window = Duration::from_secs(WINDOW_SECS);
        let mut inner = self.inner.lock().unwrap();

        // Bersihkan entri kedaluwarsa secara berkala (paling sering sekali per window).
        let should_cleanup = inner
            .last_cleanup
            .map(|t| now.saturating_duration_since(t) >= window)
            .unwrap_or(true);
        if should_cleanup {
            inner.entries.retain(|_, e| now.saturating_duration_since(e.window_start) < window);
            inner.last_cleanup = Some(now);
        }

        let mut retry_after = 0u64;
        for (key, limit) in buckets {
            if let Some(entry) = inner.entries.get(*key) {
                if now.saturating_duration_since(entry.window_start) < window && entry.count >= *limit {
                    let sisa = window.saturating_sub(now.saturating_duration_since(entry.window_start));
                    let detik = sisa.as_secs().max(1);
                    retry_after = retry_after.max(detik);
                }
            }
        }
        if retry_after > 0 {
            return Err(retry_after);
        }

        for (key, _) in buckets {
            let entry = inner.entries.entry((*key).to_string()).or_insert(Entry {
                window_start: now,
                count: 0,
            });
            if now.saturating_duration_since(entry.window_start) >= window {
                entry.window_start = now;
                entry.count = 0;
            }
            entry.count = entry.count.saturating_add(1);
        }
        Ok(())
    }

    pub fn cek_bucket(
        &self,
        bucket: &str,
        user_id: &str,
        ip: Option<IpAddr>,
        limit_akun: u32,
        limit_ip: u32,
    ) -> Result<(), u64> {
        let key_akun = format!("{bucket}:akun:{user_id}");
        let mut buckets: Vec<(String, u32)> = vec![(key_akun, limit_akun)];
        if let Some(ip) = ip {
            buckets.push((format!("{bucket}:ip:{ip}"), limit_ip));
        }
        let refs: Vec<(&str, u32)> = buckets.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        self.check(&refs)
    }

    pub fn cek_tanya(&self, session: &Session, ip: Option<IpAddr>) -> Result<(), u64> {
        self.cek_bucket("tanya", &session.guru_id, ip, TANYA_PER_AKUN, TANYA_PER_IP)
    }

    pub fn cek_agent(&self, session: &Session, ip: Option<IpAddr>) -> Result<(), u64> {
        self.cek_bucket("agent", &session.guru_id, ip, AGENT_PER_AKUN, AGENT_PER_IP)
    }
}

/// IP klien dari `ConnectInfo<SocketAddr>` bila server dijalankan dengan
/// `into_make_service_with_connect_info`; `None` di test `oneshot`.
pub struct ClientIp(pub Option<IpAddr>);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        _state: &S,
    ) -> impl std::future::Future<Output = Result<Self, Self::Rejection>> + Send {
        let ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|info| info.0.ip());
        async move { Ok(ClientIp(ip)) }
    }
}

/// Validasi panjang perintah agen (maks 1000 karakter).
pub fn validasi_perintah(perintah: &str) -> Result<(), String> {
    let trimmed = perintah.trim();
    if trimmed.is_empty() {
        return Err("Perintah wajib diisi.".to_string());
    }
    if trimmed.chars().count() > MAX_PERINTAH_CHARS {
        return Err(format!(
            "Perintah maksimal {MAX_PERINTAH_CHARS} karakter."
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_menolak_setelah_batas_dan_mengembalikan_retry_after() {
        let limiter = RateLimiter::new();
        let t0 = Instant::now();
        for _ in 0..3 {
            assert!(limiter.check_at(&[("tanya:akun:g1", 3)], t0).is_ok());
        }
        let retry = limiter.check_at(&[("tanya:akun:g1", 3)], t0).unwrap_err();
        assert!(retry >= 1 && retry <= WINDOW_SECS);
        // Setelah window lewat, hitungan reset.
        let t1 = t0 + Duration::from_secs(WINDOW_SECS + 1);
        assert!(limiter.check_at(&[("tanya:akun:g1", 3)], t1).is_ok());
    }

    #[test]
    fn limiter_tidak_menambah_akun_saat_ip_ditolak() {
        let limiter = RateLimiter::new();
        let t0 = Instant::now();
        let buckets = [("agent:akun:g1", 2u32), ("agent:ip:1.2.3.4", 1u32)];
        assert!(limiter.check_at(&buckets, t0).is_ok());
        assert!(limiter.check_at(&buckets, t0).is_err());
        // Akun baru terpakai 1 (penolakan IP tidak menambah hitungan), jadi
        // hanya satu panggilan lagi yang lolos sebelum batas 2 tercapai.
        let only_account = [("agent:akun:g1", 2u32)];
        assert!(limiter.check_at(&only_account, t0).is_ok());
        assert!(limiter.check_at(&only_account, t0).is_err());
    }

    #[test]
    fn validasi_perintah_membatasi_1000_karakter() {
        assert!(validasi_perintah("   ").is_err());
        assert!(validasi_perintah(&"a".repeat(MAX_PERINTAH_CHARS)).is_ok());
        assert!(validasi_perintah(&"a".repeat(MAX_PERINTAH_CHARS + 1)).is_err());
    }
}
