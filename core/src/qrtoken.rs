//! Single-use + TTL QR fallback tokens.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub type TokenId = String;

#[derive(Debug, Clone)]
pub struct QrToken {
    pub id: TokenId,
    pub ttl_seconds: u64,
    pub created_at: u64,
    pub used: bool,
}

impl QrToken {
    pub fn is_valid(&self, now: u64) -> bool {
        !self.used && now < self.created_at.saturating_add(self.ttl_seconds)
    }

    pub fn mark_used(&mut self) {
        self.used = true;
    }
}

#[derive(Default)]
pub struct QrTokenStore {
    tokens: Mutex<HashMap<TokenId, QrToken>>,
}

impl QrTokenStore {
    pub fn issue(&self, id: TokenId, ttl_seconds: u64) {
        let now = now_seconds();
        let token = QrToken {
            id: id.clone(),
            ttl_seconds,
            created_at: now,
            used: false,
        };
        self.tokens.lock().unwrap().insert(id, token);
    }

    /// Single-use consume: valid and unused returns true and marks used.
    pub fn consume(&self, id: &str, now: u64) -> bool {
        let mut tokens = self.tokens.lock().unwrap();
        if let Some(tok) = tokens.get_mut(id) {
            if tok.is_valid(now) {
                tok.mark_used();
                return true;
            }
        }
        false
    }

    pub fn is_used(&self, id: &str) -> bool {
        self.tokens
            .lock()
            .unwrap()
            .get(id)
            .map(|t| t.used)
            .unwrap_or(false)
    }
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_valid_within_ttl() {
        let store = QrTokenStore::default();
        let now = 1000;
        store.issue("tok-1".to_string(), 300);
        let tok = QrToken {
            id: "tok-1".to_string(),
            ttl_seconds: 300,
            created_at: now,
            used: false,
        };
        assert!(tok.is_valid(now + 100));
    }

    #[test]
    fn token_expired_after_ttl() {
        let tok = QrToken {
            id: "t".to_string(),
            ttl_seconds: 60,
            created_at: 1000,
            used: false,
        };
        assert!(!tok.is_valid(1100));
    }

    #[test]
    fn single_use_consume_marks_used() {
        let store = QrTokenStore::default();
        store.issue("single".to_string(), 300);
        assert!(store.consume("single", 1050));
        assert!(!store.consume("single", 1060)); // already used
    }

    #[test]
    fn expired_token_not_consumed() {
        let store = QrTokenStore::default();
        store.issue("exp".to_string(), 60);
        // Issue stamps created_at = now(); pass a far-future now to guarantee expiry.
        assert!(!store.consume("exp", u64::MAX));
    }
}
