use base64::{engine::general_purpose::STANDARD, Engine as _};
use ring::{
    aead, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use std::num::NonZeroU32;

const MAGIC: &[u8] = b"MKEY1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
const ITERATIONS: u32 = 600_000;

#[derive(Debug, PartialEq, Eq)]
pub enum KeyError {
    InvalidBlob,
    BadPassword,
    Randomness,
}

pub fn generate() -> [u8; KEY_LEN] {
    let mut key = [0u8; KEY_LEN];
    SystemRandom::new()
        .fill(&mut key)
        .expect("OS random source unavailable");
    key
}

pub fn export(key: &[u8; KEY_LEN], password: &str) -> Vec<u8> {
    let rng = SystemRandom::new();
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    rng.fill(&mut salt).expect("OS random source unavailable");
    rng.fill(&mut nonce).expect("OS random source unavailable");
    let wrapping = derive(password, &salt);
    let unbound = aead::UnboundKey::new(&aead::AES_256_GCM, &wrapping).expect("valid AES key");
    let less_safe = aead::LessSafeKey::new(unbound);
    let mut plaintext = key.to_vec();
    less_safe
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(MAGIC),
            &mut plaintext,
        )
        .expect("AES-GCM encryption cannot fail");
    let mut blob = MAGIC.to_vec();
    blob.extend_from_slice(&salt);
    blob.extend_from_slice(&nonce);
    blob.extend_from_slice(&plaintext);
    blob
}

pub fn import(blob: &[u8], password: &str) -> Result<[u8; KEY_LEN], KeyError> {
    if blob.len() < MAGIC.len() + SALT_LEN + NONCE_LEN + KEY_LEN + aead::AES_256_GCM.tag_len()
        || !blob.starts_with(MAGIC)
    {
        return Err(KeyError::InvalidBlob);
    }
    let salt_start = MAGIC.len();
    let nonce_start = salt_start + SALT_LEN;
    let data_start = nonce_start + NONCE_LEN;
    let wrapping = derive(password, &blob[salt_start..nonce_start]);
    let unbound =
        aead::UnboundKey::new(&aead::AES_256_GCM, &wrapping).map_err(|_| KeyError::InvalidBlob)?;
    let less_safe = aead::LessSafeKey::new(unbound);
    let mut data = blob[data_start..].to_vec();
    let plaintext = less_safe
        .open_in_place(
            aead::Nonce::try_assume_unique_for_key(&blob[nonce_start..data_start])
                .map_err(|_| KeyError::InvalidBlob)?,
            aead::Aad::from(MAGIC),
            &mut data,
        )
        .map_err(|_| KeyError::BadPassword)?;
    if plaintext.len() != KEY_LEN {
        return Err(KeyError::InvalidBlob);
    }
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(plaintext);
    Ok(key)
}

fn derive(password: &str, salt: &[u8]) -> [u8; KEY_LEN] {
    let mut out = [0u8; KEY_LEN];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(ITERATIONS).unwrap(),
        salt,
        password.as_bytes(),
        &mut out,
    );
    out
}

pub fn to_b64(key: &[u8; KEY_LEN]) -> String {
    STANDARD.encode(key)
}

pub fn from_b64(value: &str) -> Result<[u8; KEY_LEN], KeyError> {
    let bytes = STANDARD.decode(value).map_err(|_| KeyError::InvalidBlob)?;
    if bytes.len() != KEY_LEN {
        return Err(KeyError::InvalidBlob);
    }
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&bytes);
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::engine_env;

    #[test]
    fn generate_is_random() {
        assert_ne!(generate(), generate());
    }
    #[test]
    fn export_import_round_trip() {
        let key = generate();
        assert_eq!(
            import(&export(&key, "correct horse"), "correct horse"),
            Ok(key)
        );
    }
    #[test]
    fn wrong_password_is_bad_password() {
        let blob = export(&generate(), "correct horse");
        assert_eq!(import(&blob, "wrong"), Err(KeyError::BadPassword));
    }
    #[test]
    fn corrupt_blob_is_error() {
        let mut blob = export(&generate(), "password");
        let last = blob.len() - 1;
        blob[last] ^= 1;
        assert!(import(&blob, "password").is_err());
    }
    #[test]
    fn engine_env_only_passes_nonempty_key() {
        let with = engine_env(1, "t", "", "", "", "", "", "abc");
        assert_eq!(
            with.iter()
                .find(|(k, _)| k == "MELORI_NAMES_KEY")
                .map(|(_, v)| v.as_str()),
            Some("abc")
        );
        let without = engine_env(1, "t", "", "", "", "", "", "");
        assert!(!without.iter().any(|(k, _)| k == "MELORI_NAMES_KEY"));
    }
}
