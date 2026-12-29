//! Demo clock dan util waktu WIB (UTC+7) tanpa dependency tanggal eksternal.
//! Satu sumber waktu untuk jadwal, aturan 14 hari, dan evaluasi 2 minggu.
//! `now_unix()` = waktu nyata + offset (default 0). Offset hanya bisa diubah
//! lewat env saat mulai atau endpoint admin yang terotorisasi.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const WIB_OFFSET_SECS: i64 = 7 * 3600;
const SHORT_DAY: [&str; 7] = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"];
const FULL_DAY: [&str; 7] = ["Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"];
const SHORT_MONTH: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

#[derive(Debug)]
pub struct DemoClock {
    offset_secs: AtomicI64,
}

impl DemoClock {
    pub fn new(offset_secs: i64) -> Self {
        Self { offset_secs: AtomicI64::new(offset_secs) }
    }

    pub fn offset(&self) -> i64 {
        self.offset_secs.load(Ordering::Relaxed)
    }

    pub fn set_offset(&self, offset_secs: i64) {
        self.offset_secs.store(offset_secs, Ordering::Relaxed);
    }

    pub fn now_unix(&self) -> i64 {
        real_now_unix().saturating_add(self.offset())
    }

    /// Atur demo clock ke jam HH:MM WIB pada tanggal demo saat ini (real + offset
    /// sekarang). Offset tetap, jadi waktu terus berjalan normal setelahnya.
    pub fn set_jam(&self, jam: &str) -> Result<(), String> {
        let minutes = parse_hhmm(jam).ok_or_else(|| "Format jam harus HH:MM.".to_string())?;
        let current = wib(self.now_unix());
        let target_local_days = current.days;
        let target_local_secs = target_local_days * 86_400 + minutes as i64 * 60;
        let target_unix = target_local_secs - WIB_OFFSET_SECS;
        self.set_offset(target_unix - real_now_unix());
        Ok(())
    }
}

pub fn real_now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct Wib {
    pub unix: i64,
    pub days: i64,
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub iso_date: String,
    pub hari: &'static str,
    pub hari_short: &'static str,
    pub tanggal: String,
    pub tanggal_jam: String,
}

pub fn wib(unix: i64) -> Wib {
    let local = unix + WIB_OFFSET_SECS;
    let days = local.div_euclid(86_400);
    let sod = local.rem_euclid(86_400) as u32;
    let hour = sod / 3600;
    let minute = (sod % 3600) / 60;
    let (year, month, day) = civil_from_days(days);
    let weekday = weekday_index(days);
    let iso_date = format!("{year:04}-{month:02}-{day:02}");
    let tanggal = format!("{}, {} {}", SHORT_DAY[weekday], day, SHORT_MONTH[(month - 1) as usize]);
    let tanggal_jam = format!("{tanggal} {hour:02}:{minute:02}");
    Wib {
        unix,
        days,
        year,
        month,
        day,
        hour,
        minute,
        iso_date,
        hari: FULL_DAY[weekday],
        hari_short: SHORT_DAY[weekday],
        tanggal,
        tanggal_jam,
    }
}

pub fn weekday_index(days: i64) -> usize {
    // 1970-01-01 (days=0) adalah Kamis; indeks 0 = Minggu.
    (days + 4).rem_euclid(7) as usize
}

/// Algoritma Howard Hinnant: hari sejak 1970-01-01 -> (tahun, bulan, tanggal).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Tanggal (tahun, bulan, tanggal) -> hari sejak 1970-01-01.
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

pub fn parse_iso_days(iso: &str) -> Option<i64> {
    let mut parts = iso.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

pub fn iso_from_days(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn iso_today_plus(unix: i64, delta_days: i64) -> String {
    let days = (unix + WIB_OFFSET_SECS).div_euclid(86_400);
    iso_from_days(days + delta_days)
}

/// Tanggal ISO -> ("Sen, 29 Des", "Senin").
pub fn display_from_iso(iso: &str) -> (String, &'static str) {
    let days = parse_iso_days(iso).unwrap_or(0);
    let (_, month, day) = civil_from_days(days);
    let weekday = weekday_index(days);
    (
        format!("{}, {} {}", SHORT_DAY[weekday], day, SHORT_MONTH[(month - 1) as usize]),
        FULL_DAY[weekday],
    )
}

pub fn parse_hhmm(value: &str) -> Option<u32> {
    let (h, m) = value.trim().split_once(':')?;
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    if h >= 24 || m >= 60 {
        return None;
    }
    Some(h * 60 + m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_tanggal_dan_hari() {
        let days = days_from_civil(2026, 12, 29);
        assert_eq!(iso_from_days(days), "2026-12-29");
        assert_eq!(parse_iso_days("2026-12-29"), Some(days));
        let (tanggal, hari) = display_from_iso("2026-12-29");
        assert!(tanggal.contains("29 Des"));
        assert_eq!(hari, "Selasa");
    }
}
