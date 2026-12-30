//! Ed25519 release key generation, detached signing, and signature verification.

use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};

use crate::error::{Result, UpdateError};

/// Filename for the Ed25519 signing secret key written by [`write_keypair_files`].
pub const RELEASE_KEY_FILENAME: &str = "release.key";
/// Filename for the Ed25519 verifying public key written by [`write_keypair_files`].
pub const RELEASE_PUB_FILENAME: &str = "release.pub";

/// Base64-encoded Ed25519 signing and verifying key pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeypairB64 {
    pub secret_b64: String,
    pub public_b64: String,
}

/// Generate a fresh Ed25519 key pair using the OS cryptographic RNG.
#[must_use]
pub fn generate_keypair() -> KeypairB64 {
    let signing = SigningKey::generate(&mut OsRng);
    let verifying = signing.verifying_key();
    KeypairB64 {
        secret_b64: STANDARD.encode(signing.to_bytes()),
        public_b64: STANDARD.encode(verifying.to_bytes()),
    }
}

/// Generate a new Ed25519 key pair and write `release.key` and `release.pub` into `dir`.
pub fn write_keypair_files(dir: &Path) -> Result<(KeypairB64, PathBuf, PathBuf)> {
    fs::create_dir_all(dir).map_err(|e| UpdateError::io(dir, e))?;
    let pair = generate_keypair();
    let key_path = dir.join(RELEASE_KEY_FILENAME);
    let pub_path = dir.join(RELEASE_PUB_FILENAME);
    fs::write(&key_path, format!("{}\n", pair.secret_b64))
        .map_err(|e| UpdateError::io(&key_path, e))?;
    fs::write(&pub_path, format!("{}\n", pair.public_b64))
        .map_err(|e| UpdateError::io(&pub_path, e))?;
    Ok((pair, key_path, pub_path))
}

/// Load a Base64-encoded Ed25519 key from disk, trimming surrounding whitespace.
pub fn load_key_b64(path: &Path) -> Result<String> {
    let raw = fs::read_to_string(path).map_err(|e| UpdateError::io(path, e))?;
    let trimmed = raw.trim().to_owned();
    if trimmed.is_empty() {
        return Err(UpdateError::KeyInvalid(format!(
            "key file is empty: {}",
            path.display()
        )));
    }
    Ok(trimmed)
}

/// Sign `data` with a Base64-encoded 32-byte Ed25519 secret key, returning Base64 signature.
pub fn sign_bytes(secret_b64: &str, data: &[u8]) -> Result<String> {
    let secret_bytes = decode_fixed::<32>(secret_b64.trim(), "secret key")?;
    let signing_key = SigningKey::from_bytes(&secret_bytes);
    let signature: Signature = signing_key.sign(data);
    Ok(STANDARD.encode(signature.to_bytes()))
}

/// Verify a detached Base64-encoded Ed25519 signature against `data` and `public_b64`.
pub fn verify_signature(public_b64: &str, data: &[u8], sig_b64: &str) -> Result<()> {
    let pub_bytes = decode_fixed::<32>(public_b64.trim(), "public key")?;
    let verifying_key = VerifyingKey::from_bytes(&pub_bytes)
        .map_err(|e| UpdateError::KeyInvalid(format!("invalid Ed25519 public key: {e}")))?;

    let sig_raw = STANDARD
        .decode(sig_b64.trim())
        .map_err(|e| UpdateError::SignatureInvalid(format!("invalid Base64 signature: {e}")))?;
    let sig_bytes: [u8; 64] = sig_raw.try_into().map_err(|v: Vec<u8>| {
        UpdateError::SignatureInvalid(format!("expected 64-byte signature, got {}", v.len()))
    })?;
    let signature = Signature::from_bytes(&sig_bytes);

    verifying_key
        .verify(data, &signature)
        .map_err(|e| UpdateError::SignatureInvalid(e.to_string()))
}

fn decode_fixed<const N: usize>(b64: &str, label: &str) -> Result<[u8; N]> {
    let decoded = STANDARD
        .decode(b64)
        .map_err(|e| UpdateError::KeyInvalid(format!("invalid Base64 {label}: {e}")))?;
    decoded.try_into().map_err(|v: Vec<u8>| {
        UpdateError::KeyInvalid(format!("expected {N}-byte {label}, got {}", v.len()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keygen_write_sign_verify_and_reject_tamper() {
        let dir = tempfile::tempdir().unwrap();
        let (pair, key_path, pub_path) = write_keypair_files(dir.path()).unwrap();
        assert!(key_path.is_file());
        assert!(pub_path.is_file());

        let loaded_secret = load_key_b64(&key_path).unwrap();
        let loaded_pub = load_key_b64(&pub_path).unwrap();
        assert_eq!(loaded_secret, pair.secret_b64);
        assert_eq!(loaded_pub, pair.public_b64);

        let payload = br#"{"latest_version":"1.5.0"}"#;
        let sig = sign_bytes(&loaded_secret, payload).unwrap();
        verify_signature(&loaded_pub, payload, &sig).unwrap();

        let tampered = br#"{"latest_version":"9.9.9"}"#;
        assert!(matches!(
            verify_signature(&loaded_pub, tampered, &sig),
            Err(UpdateError::SignatureInvalid(_))
        ));

        let other = generate_keypair();
        assert!(matches!(
            verify_signature(&other.public_b64, payload, &sig),
            Err(UpdateError::SignatureInvalid(_))
        ));
    }
}
