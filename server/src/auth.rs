//! Sesi login di memori dan verifikasi PIN (hash Argon2).

use std::collections::HashMap;
use std::sync::Mutex;

use argon2::{Argon2, PasswordHash, PasswordVerifier};
use rand::RngCore;

use crate::model::Role;

#[derive(Clone, Debug)]
pub struct Session {
    pub username: String,
    pub guru_id: String,
    pub nama: String,
    pub gelar: String,
    pub roles: Vec<Role>,
    pub wali_kelas: Option<String>,
    pub must_change_pin: bool,
}

impl Session {
    pub fn has(&self, role: Role) -> bool {
        self.roles.contains(&role)
    }

    pub fn nama_lengkap(&self) -> String {
        crate::model::format_nama_gelar(&self.nama, &self.gelar)
    }

    pub fn is_bk(&self) -> bool {
        self.has(Role::Bk)
    }
}

#[derive(Default)]
pub struct Sessions {
    inner: Mutex<HashMap<String, Session>>,
}

impl Sessions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create(&self, session: Session) -> String {
        let mut bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.inner.lock().unwrap().insert(token.clone(), session);
        token
    }

    pub fn get(&self, token: &str) -> Option<Session> {
        self.inner.lock().unwrap().get(token).cloned()
    }

    pub fn insert(&self, token: String, session: Session) {
        self.inner.lock().unwrap().insert(token, session);
    }

    pub fn update(&self, token: &str, session: Session) {
        if let Some(slot) = self.inner.lock().unwrap().get_mut(token) {
            *slot = session;
        }
    }

    pub fn remove(&self, token: &str) {
        self.inner.lock().unwrap().remove(token);
    }

    /// Matikan semua sesi milik username (dipakai saat admin mereset PIN).
    pub fn remove_user(&self, username: &str) {
        self.inner
            .lock()
            .unwrap()
            .retain(|_, s| s.username != username);
    }
}

pub fn verify_pin(pin: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(pin.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

pub fn pin_enam_digit(pin: &str) -> bool {
    pin.len() == 6 && pin.chars().all(|c| c.is_ascii_digit())
}

pub fn bearer_token(headers: &axum::http::HeaderMap) -> Option<String> {
    let value = headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let token = value.strip_prefix("Bearer ")?.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}
