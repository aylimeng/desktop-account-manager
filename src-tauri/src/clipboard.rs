use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

pub const CLIPBOARD_TTL_SECS: u64 = 30;

pub trait ClipboardBackend {
    fn read_text(&self) -> AppResult<Option<String>>;
    fn write_text(&self, text: &str) -> AppResult<()>;
}

pub struct SystemClipboard;

impl ClipboardBackend for SystemClipboard {
    fn read_text(&self) -> AppResult<Option<String>> {
        let mut cb = arboard::Clipboard::new()
            .map_err(|e| AppError::InternalError(format!("clipboard_init_failed: {}", e)))?;
        match cb.get_text() {
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(e) => Err(AppError::InternalError(format!("clipboard_read_failed: {}", e))),
        }
    }

    fn write_text(&self, text: &str) -> AppResult<()> {
        let mut cb = arboard::Clipboard::new()
            .map_err(|e| AppError::InternalError(format!("clipboard_init_failed: {}", e)))?;
        cb.set_text(text.to_string())
            .map_err(|e| AppError::InternalError(format!("clipboard_write_failed: {}", e)))?;
        Ok(())
    }
}

#[derive(Default)]
struct ClipboardState {
    last_pw_hash: Option<[u8; 32]>,
    expires_at: Option<Instant>,
    generation: u64,
}

#[derive(Clone)]
pub struct ClipboardManager {
    state: Arc<Mutex<ClipboardState>>,
}

impl Default for ClipboardManager {
    fn default() -> Self {
        Self::new()
    }
}

pub fn sha256_bytes(text: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let result = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    out
}

impl ClipboardManager {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(ClipboardState::default())),
        }
    }

    pub fn copy_plain_text(&self, text: &str) -> AppResult<()> {
        SystemClipboard.write_text(text)?;
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AppError::InternalError("clipboard_mutex_poisoned".to_string()))?;
        guard.last_pw_hash = None;
        guard.expires_at = None;
        guard.generation = guard.generation.wrapping_add(1);
        Ok(())
    }

    pub fn copy_password_with_backend<B: ClipboardBackend>(
        &self,
        backend: &B,
        secret: Zeroizing<String>,
        ttl_secs: u64,
    ) -> AppResult<u64> {
        let hash = sha256_bytes(&secret);
        backend.write_text(&secret)?;

        let mut guard = self
            .state
            .lock()
            .map_err(|_| AppError::InternalError("clipboard_mutex_poisoned".to_string()))?;
        guard.last_pw_hash = Some(hash);
        guard.expires_at = Some(Instant::now() + Duration::from_secs(ttl_secs));
        guard.generation = guard.generation.wrapping_add(1);
        Ok(guard.generation)
    }

    pub fn copy_password_with_ttl(
        &self,
        app: AppHandle,
        secret: Zeroizing<String>,
        ttl_secs: u64,
    ) -> AppResult<()> {
        let gen = self.copy_password_with_backend(&SystemClipboard, secret, ttl_secs)?;
        let manager = self.clone();

        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(ttl_secs));
            if let Ok(cleared) = manager.clear_if_matches_for_gen(&SystemClipboard, gen) {
                if cleared {
                    let _ = app.emit("clipboard-cleared", ());
                }
            }
        });
        Ok(())
    }

    pub fn clear_if_matches_for_gen<B: ClipboardBackend>(
        &self,
        backend: &B,
        expected_gen: u64,
    ) -> AppResult<bool> {
        let target_hash = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AppError::InternalError("clipboard_mutex_poisoned".to_string()))?;
            if guard.generation != expected_gen {
                return Ok(false);
            }
            let hash = guard.last_pw_hash.take();
            guard.expires_at = None;
            hash
        };

        let Some(expected_hash) = target_hash else {
            return Ok(false);
        };

        if let Some(current) = backend.read_text()? {
            if sha256_bytes(&current) == expected_hash {
                backend.write_text("")?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn clear_if_matches_with_backend<B: ClipboardBackend>(
        &self,
        backend: &B,
    ) -> AppResult<bool> {
        let target_hash = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| AppError::InternalError("clipboard_mutex_poisoned".to_string()))?;
            let hash = guard.last_pw_hash.take();
            guard.expires_at = None;
            guard.generation = guard.generation.wrapping_add(1);
            hash
        };

        let Some(expected_hash) = target_hash else {
            return Ok(false);
        };

        if let Some(current) = backend.read_text()? {
            if sha256_bytes(&current) == expected_hash {
                backend.write_text("")?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn clear_if_matches(&self) -> AppResult<bool> {
        self.clear_if_matches_with_backend(&SystemClipboard)
    }

    pub fn remaining_seconds(&self) -> u64 {
        let Ok(guard) = self.state.lock() else {
            return 0;
        };
        match (guard.last_pw_hash, guard.expires_at) {
            (Some(_), Some(exp)) => {
                let now = Instant::now();
                if exp > now {
                    (exp - now).as_secs().saturating_add(1).min(CLIPBOARD_TTL_SECS)
                } else {
                    0
                }
            }
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockClipboard {
        content: Mutex<Option<String>>,
    }

    impl MockClipboard {
        fn new() -> Self {
            Self {
                content: Mutex::new(None),
            }
        }

        fn current(&self) -> Option<String> {
            self.content.lock().unwrap().clone()
        }
    }

    impl ClipboardBackend for MockClipboard {
        fn read_text(&self) -> AppResult<Option<String>> {
            Ok(self.content.lock().unwrap().clone())
        }

        fn write_text(&self, text: &str) -> AppResult<()> {
            *self.content.lock().unwrap() = Some(text.to_string());
            Ok(())
        }
    }

    #[test]
    fn test_clipboard_fingerprint_clears_matching_secret() {
        let manager = ClipboardManager::new();
        let mock = MockClipboard::new();

        let gen = manager
            .copy_password_with_backend(&mock, Zeroizing::new("Secret#123".to_string()), 30)
            .expect("copy");
        assert_eq!(mock.current().as_deref(), Some("Secret#123"));

        let cleared = manager
            .clear_if_matches_for_gen(&mock, gen)
            .expect("clear");
        assert!(cleared);
        assert_eq!(mock.current().as_deref(), Some(""));
    }

    #[test]
    fn test_clipboard_fingerprint_preserves_user_new_text() {
        let manager = ClipboardManager::new();
        let mock = MockClipboard::new();

        let gen = manager
            .copy_password_with_backend(&mock, Zeroizing::new("Secret#123".to_string()), 30)
            .expect("copy");

        // 用户中途复制了其他内容
        mock.write_text("UserNewImportantText").expect("user copy");

        let cleared = manager
            .clear_if_matches_for_gen(&mock, gen)
            .expect("clear check");
        assert!(!cleared);
        assert_eq!(mock.current().as_deref(), Some("UserNewImportantText"));
    }
}
