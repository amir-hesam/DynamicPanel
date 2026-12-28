use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use anyhow::{anyhow, Context, Result};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, RngCore};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use totp_rs::{Algorithm as TotpAlgorithm, Secret, TOTP};

/// Hash a password or PIN with Argon2id (NFR-01).
pub fn hash_secret(secret: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let params = Params::new(19456, 2, 1, None).map_err(|e| anyhow!("argon2 params: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let hash = argon2
        .hash_password(secret.as_bytes(), &salt)
        .map_err(|e| anyhow!("argon2 hash: {e}"))?;
    Ok(hash.to_string())
}

/// Verify a password or PIN against an Argon2id PHC string.
pub fn verify_secret(secret: &str, phc: &str) -> Result<bool> {
    let parsed = PasswordHash::new(phc).map_err(|e| anyhow!("invalid password hash: {e}"))?;
    Ok(Argon2::default()
        .verify_password(secret.as_bytes(), &parsed)
        .is_ok())
}

/// Generate a URL-safe CSPRNG token of at least `num_bytes` entropy.
pub fn generate_token(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    OsRng.fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

/// Generate a CSPRNG 8-digit numeric PIN (INS-06).
pub fn generate_8_digit_pin() -> String {
    let mut buf = [0u8; 4];
    loop {
        OsRng.fill_bytes(&mut buf);
        let n = u32::from_be_bytes(buf) % 100_000_000;
        if n >= 10_000_000 {
            return format!("{n:08}");
        }
    }
}

/// Generate a CSPRNG 8-to-10-digit numeric memo for TON invoices (TON-01).
pub fn generate_ton_memo() -> String {
    let mut buf = [0u8; 8];
    loop {
        OsRng.fill_bytes(&mut buf);
        let n = u64::from_be_bytes(buf) % 10_000_000_000;
        if n >= 10_000_000 {
            return format!("{n}");
        }
    }
}

/// Validate a TON wallet address (EQ.../UQ... 48 chars or raw 0:<64 hex>).
pub fn validate_ton_wallet(addr: &str) -> bool {
    let a = addr.trim();
    if let Some(rest) = a.strip_prefix("EQ").or_else(|| a.strip_prefix("UQ")) {
        return rest.len() == 46
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    }
    if let Some(hex_part) = a.strip_prefix("0:") {
        return hex_part.len() == 64 && hex_part.chars().all(|c| c.is_ascii_hexdigit());
    }
    false
}

/// Normalize TON memo: trim and convert Persian (۰-۹) and Arabic (٠-٩) digits to ASCII (TON-10).
pub fn normalize_ton_memo(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| match c {
            '۰'..='۹' => char::from_u32('0' as u32 + (c as u32 - '۰' as u32)).unwrap_or(c),
            '٠'..='٩' => char::from_u32('0' as u32 + (c as u32 - '٠' as u32)).unwrap_or(c),
            other => other,
        })
        .collect()
}

pub fn sha256_hex(input: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(input);
    hex::encode(h.finalize())
}

/// Compute HMAC-SHA256 hex signature for webhooks (API-05).
pub fn hmac_sha256_hex(secret: &[u8], payload: &[u8]) -> Result<String> {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret)
        .map_err(|e| anyhow!("hmac init: {e}"))?;
    mac.update(payload);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

/// AES-256-GCM master key stored in a separate restricted file (NFR-02).
#[derive(Clone)]
pub struct MasterKey {
    key: [u8; 32],
}

impl MasterKey {
    pub fn load_or_create(path: &Path) -> Result<Self> {
        if path.exists() {
            let raw = fs::read_to_string(path).context("read master key")?;
            let bytes = hex::decode(raw.trim()).context("decode master key hex")?;
            if bytes.len() != 32 {
                return Err(anyhow!("master key must be 32 bytes"));
            }
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            return Ok(Self { key });
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context("create master key dir")?;
        }
        let mut key = [0u8; 32];
        OsRng.fill_bytes(&mut key);
        fs::write(path, hex::encode(key)).context("write master key")?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))
                .context("chmod 0600 master key")?;
        }
        Ok(Self { key })
    }

    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>> {
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| anyhow!("cipher init: {e}"))?;
        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|e| anyhow!("encrypt: {e}"))?;
        let mut out = Vec::with_capacity(12 + ciphertext.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>> {
        if data.len() < 12 {
            return Err(anyhow!("ciphertext too short"));
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| anyhow!("cipher init: {e}"))?;
        let (nonce_bytes, ct) = data.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);
        cipher
            .decrypt(nonce, ct)
            .map_err(|e| anyhow!("decrypt: {e}"))
    }
}

pub fn generate_totp(account_name: &str, issuer: &str) -> Result<(String, String)> {
    let mut secret_bytes = [0u8; 20];
    OsRng.fill_bytes(&mut secret_bytes);
    let secret = Secret::Raw(secret_bytes.to_vec());
    let base32 = secret.to_encoded().to_string();
    let totp = TOTP::new(
        TotpAlgorithm::SHA1,
        6,
        1,
        30,
        secret.to_bytes().map_err(|e| anyhow!("totp bytes: {e}"))?,
        Some(issuer.to_string()),
        account_name.to_string(),
    )
    .map_err(|e| anyhow!("totp new: {e}"))?;
    let url = totp.get_url();
    Ok((base32, url))
}

pub fn verify_totp(secret_base32: &str, code: &str) -> Result<bool> {
    let secret = Secret::Encoded(secret_base32.to_string())
        .to_bytes()
        .map_err(|e| anyhow!("decode totp secret: {e}"))?;
    let totp = TOTP::new(TotpAlgorithm::SHA1, 6, 1, 30, secret, None, String::new())
        .map_err(|e| anyhow!("totp init: {e}"))?;
    Ok(totp.check_current(code.trim()).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2_roundtrip() {
        let hash = hash_secret("S3cure!Pass").unwrap();
        assert!(verify_secret("S3cure!Pass", &hash).unwrap());
        assert!(!verify_secret("wrong", &hash).unwrap());
    }

    #[test]
    fn master_key_encrypt_decrypt() {
        let dir = std::env::temp_dir().join(format!("dp-mk-test-{}", generate_token(6)));
        let path = dir.join("master.key");
        let mk = MasterKey::load_or_create(&path).unwrap();
        let ct = mk.encrypt(b"secret-token-123").unwrap();
        assert_ne!(ct, b"secret-token-123");
        let pt = mk.decrypt(&ct).unwrap();
        assert_eq!(pt, b"secret-token-123");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn pin_and_token_format() {
        let pin = generate_8_digit_pin();
        assert_eq!(pin.len(), 8);
        assert!(pin.chars().all(|c| c.is_ascii_digit()));
        let tok = generate_token(24);
        assert!(tok.len() >= 32);
    }
}
