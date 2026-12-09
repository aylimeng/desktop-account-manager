use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::error::{AppError, AppResult};

/// Argon2id 基线参数（文档第 10 章）
pub const ARGON2_MEMORY_KIB: u32 = 64 * 1024; // 64 MiB
pub const ARGON2_ITERATIONS: u32 = 3;
pub const ARGON2_PARALLELISM: u32 = 1;
pub const SALT_LEN: usize = 16;
pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 12;

/// HKDF 域分离标签（禁止一钥多用）
const INFO_DB_KEY: &[u8] = b"AccountManager:v1:sqlcipher-db-key";
const INFO_FIELD_KEY: &[u8] = b"AccountManager:v1:aes-gcm-field-key";
const INFO_VERIFIER_KEY: &[u8] = b"AccountManager:v1:vault-verifier-key";
const VERIFIER_MESSAGE: &[u8] = b"AccountManager:v1:unlock-verifier-check";

const CIPHERTEXT_PREFIX: &str = "v1:";

type HmacSha256 = Hmac<Sha256>;

/// 内存中持有的派生密钥集合，Drop 时自动触发 zeroize 清零
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct DerivedKeys {
    pub db_key: [u8; KEY_LEN],
    pub field_key: [u8; KEY_LEN],
    pub verifier_key: [u8; KEY_LEN],
}

impl DerivedKeys {
    pub fn db_key_hex(&self) -> Zeroizing<String> {
        Zeroizing::new(hex::encode(self.db_key))
    }
}

/// 生成 16 字节密码学安全随机盐
pub fn generate_salt() -> [u8; SALT_LEN] {
    let mut salt = [0u8; SALT_LEN];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    salt
}

/// 解析 Hex 格式的 16 字节盐
pub fn parse_salt_hex(salt_hex: &str) -> AppResult<[u8; SALT_LEN]> {
    let bytes = hex::decode(salt_hex.trim()).map_err(|_| AppError::DataDecryptFailed)?;
    if bytes.len() != SALT_LEN {
        return Err(AppError::DataDecryptFailed);
    }
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&bytes);
    Ok(salt)
}

/// 主密码派生：Argon2id -> HKDF-SHA256 分离出三把独立用途密钥
pub fn derive_keys(master_password: &str, salt: &[u8; SALT_LEN]) -> AppResult<DerivedKeys> {
    let params = Params::new(
        ARGON2_MEMORY_KIB,
        ARGON2_ITERATIONS,
        ARGON2_PARALLELISM,
        Some(KEY_LEN),
    )
    .map_err(|_| AppError::InternalError("argon2_params_invalid".to_string()))?;

    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut master_key = Zeroizing::new([0u8; KEY_LEN]);

    argon2
        .hash_password_into(master_password.as_bytes(), salt, &mut *master_key)
        .map_err(|_| AppError::InternalError("argon2_derive_failed".to_string()))?;

    let hk = Hkdf::<Sha256>::new(Some(salt), &*master_key);

    let mut db_key = [0u8; KEY_LEN];
    let mut field_key = [0u8; KEY_LEN];
    let mut verifier_key = [0u8; KEY_LEN];

    hk.expand(INFO_DB_KEY, &mut db_key)
        .map_err(|_| AppError::InternalError("hkdf_expand_db_failed".to_string()))?;
    hk.expand(INFO_FIELD_KEY, &mut field_key)
        .map_err(|_| AppError::InternalError("hkdf_expand_field_failed".to_string()))?;
    hk.expand(INFO_VERIFIER_KEY, &mut verifier_key)
        .map_err(|_| AppError::InternalError("hkdf_expand_verifier_failed".to_string()))?;

    Ok(DerivedKeys {
        db_key,
        field_key,
        verifier_key,
    })
}

/// 计算存入 app_meta 的解锁校验值（HMAC-SHA256）
pub fn compute_verifier(verifier_key: &[u8; KEY_LEN]) -> AppResult<String> {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(verifier_key)
        .map_err(|_| AppError::InternalError("hmac_init_failed".to_string()))?;
    mac.update(VERIFIER_MESSAGE);
    let result = mac.finalize().into_bytes();
    Ok(hex::encode(result))
}

/// 常量时间比对解锁校验值
pub fn verify_verifier(verifier_key: &[u8; KEY_LEN], stored_verifier_hex: &str) -> bool {
    let Ok(expected_bytes) = hex::decode(stored_verifier_hex.trim()) else {
        return false;
    };
    let Ok(mut mac) = <HmacSha256 as Mac>::new_from_slice(verifier_key) else {
        return false;
    };
    mac.update(VERIFIER_MESSAGE);
    mac.verify_slice(&expected_bytes).is_ok()
}

/// 字段级加密（AES-256-GCM，每条独立 12 字节随机 Nonce）
pub fn encrypt_field(field_key: &[u8; KEY_LEN], plaintext: &str) -> AppResult<String> {
    let cipher = Aes256Gcm::new_from_slice(field_key)
        .map_err(|_| AppError::InternalError("aes_key_init_failed".to_string()))?;

    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|_| AppError::InternalError("aes_encrypt_failed".to_string()))?;

    let mut combined = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&ciphertext);

    Ok(format!("{}{}", CIPHERTEXT_PREFIX, BASE64.encode(combined)))
}

/// 字段级解密（返回 Zeroizing<String>，使用完毕自动清零内存）
pub fn decrypt_field(field_key: &[u8; KEY_LEN], encoded: &str) -> AppResult<Zeroizing<String>> {
    let b64_payload = encoded
        .strip_prefix(CIPHERTEXT_PREFIX)
        .ok_or(AppError::DataDecryptFailed)?;

    let combined = BASE64
        .decode(b64_payload)
        .map_err(|_| AppError::DataDecryptFailed)?;

    if combined.len() <= NONCE_LEN {
        return Err(AppError::DataDecryptFailed);
    }

    let (nonce_bytes, ciphertext) = combined.split_at(NONCE_LEN);
    let cipher = Aes256Gcm::new_from_slice(field_key)
        .map_err(|_| AppError::InternalError("aes_key_init_failed".to_string()))?;
    let nonce = Nonce::from_slice(nonce_bytes);

    let plaintext_bytes = Zeroizing::new(
        cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| AppError::DataDecryptFailed)?,
    );

    let plaintext =
        String::from_utf8(plaintext_bytes.to_vec()).map_err(|_| AppError::DataDecryptFailed)?;

    Ok(Zeroizing::new(plaintext))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn test_argon2_derive_and_hkdf_separation() {
        let salt = generate_salt();
        let start = Instant::now();
        let keys = derive_keys("StrongMasterPass!2026", &salt).expect("derive should succeed");
        let elapsed = start.elapsed();
        println!("Argon2id derive elapsed: {:?}", elapsed);

        assert_ne!(keys.db_key, keys.field_key);
        assert_ne!(keys.db_key, keys.verifier_key);
        assert_ne!(keys.field_key, keys.verifier_key);

        let verifier = compute_verifier(&keys.verifier_key).expect("verifier should compute");
        assert!(verify_verifier(&keys.verifier_key, &verifier));
        assert!(!verify_verifier(&keys.db_key, &verifier));
    }

    #[test]
    fn test_aes_gcm_field_roundtrip_and_tamper_detection() {
        let salt = generate_salt();
        let keys = derive_keys("TestPassword#123", &salt).unwrap();

        let enc1 = encrypt_field(&keys.field_key, "my-secret-password").unwrap();
        let enc2 = encrypt_field(&keys.field_key, "my-secret-password").unwrap();

        assert_ne!(enc1, enc2);

        let dec1 = decrypt_field(&keys.field_key, &enc1).unwrap();
        assert_eq!(dec1.as_str(), "my-secret-password");

        let mut tampered = enc1.clone();
        tampered.push('A');
        assert!(matches!(
            decrypt_field(&keys.field_key, &tampered),
            Err(AppError::DataDecryptFailed)
        ));
    }
}
