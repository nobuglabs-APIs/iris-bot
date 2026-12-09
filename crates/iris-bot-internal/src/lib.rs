//! Internal helpers shared by the Iris-Bot gateway, LLM gateway, and tests.
//!
//! Two boundaries live here:
//!
//! - short-lived turn tokens signed with HMAC-SHA256, so the runtime and the
//!   LLM gateway can verify a turn without holding provider credentials;
//! - encrypted-at-rest secrets (Engine service keys and provider API keys).
//!
//! This crate is intentionally small and has no knowledge of HTTP or storage.

use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    AeadCore, Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose, Engine as _};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

const SECRET_AAD: &[u8] = b"iris-bot-secret-v1";
const TOKEN_VERSION: u8 = 1;

#[derive(Debug, Error)]
pub enum InternalError {
    #[error("invalid key: {0}")]
    InvalidKey(String),
    #[error("invalid token: {0}")]
    InvalidToken(String),
    #[error("token expired")]
    ExpiredToken,
    #[error("cryptography failure")]
    Crypto,
    #[error("serialization failure")]
    Serialization,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TurnClaims {
    pub v: u8,
    pub project_id: String,
    pub conversation_id: String,
    pub exp: i64,
}

/// Claims of a scoped gateway grant. A grant is issued by a control plane (or
/// an administrator) and authorizes a narrow set of operations on exactly one
/// project. It never replaces the admin token and carries no provider or
/// Engine credentials.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GrantClaims {
    pub v: u8,
    pub project_id: String,
    pub scopes: Vec<String>,
    pub exp: i64,
}

/// Signs a short-lived turn token. The token is scoped to exactly one project
/// and one conversation; it carries no provider or Engine credentials.
pub fn sign_turn(
    secret: &[u8],
    project_id: &str,
    conversation_id: &str,
    ttl_seconds: i64,
) -> Result<String, InternalError> {
    if secret.len() < 16 {
        return Err(InternalError::InvalidKey(
            "signing key must contain at least 16 bytes".to_owned(),
        ));
    }
    if project_id.is_empty() || conversation_id.is_empty() {
        return Err(InternalError::InvalidToken(
            "project_id and conversation_id are required".to_owned(),
        ));
    }
    let exp = now_unix().saturating_add(ttl_seconds.max(1));
    let claims = TurnClaims {
        v: TOKEN_VERSION,
        project_id: project_id.to_owned(),
        conversation_id: conversation_id.to_owned(),
        exp,
    };
    let payload = serde_json::to_vec(&claims).map_err(|_| InternalError::Serialization)?;
    let payload_b64 = general_purpose::URL_SAFE_NO_PAD.encode(payload);
    let signature = sign(secret, payload_b64.as_bytes())?;
    Ok(format!("{payload_b64}.{signature}"))
}

/// Verifies a turn token and returns its claims. Both signature and expiry are
/// checked with a constant-time signature comparison.
pub fn verify_turn(secret: &[u8], token: &str) -> Result<TurnClaims, InternalError> {
    let mut parts = token.split('.');
    let payload_b64 = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| InternalError::InvalidToken("missing payload".to_owned()))?;
    let signature = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| InternalError::InvalidToken("missing signature".to_owned()))?;
    if parts.next().is_some() {
        return Err(InternalError::InvalidToken("too many parts".to_owned()));
    }

    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret)
        .map_err(|_| InternalError::InvalidKey("invalid signing key".to_owned()))?;
    mac.update(payload_b64.as_bytes());
    let supplied = general_purpose::URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| InternalError::InvalidToken("invalid signature encoding".to_owned()))?;
    mac.verify_slice(&supplied)
        .map_err(|_| InternalError::InvalidToken("signature mismatch".to_owned()))?;

    let payload = general_purpose::URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| InternalError::InvalidToken("invalid payload encoding".to_owned()))?;
    let claims = serde_json::from_slice::<TurnClaims>(&payload)
        .map_err(|_| InternalError::InvalidToken("invalid payload".to_owned()))?;
    if claims.v != TOKEN_VERSION {
        return Err(InternalError::InvalidToken(
            "unsupported version".to_owned(),
        ));
    }
    if claims.project_id.is_empty() || claims.conversation_id.is_empty() {
        return Err(InternalError::InvalidToken("missing claims".to_owned()));
    }
    if claims.exp < now_unix() {
        return Err(InternalError::ExpiredToken);
    }
    Ok(claims)
}

/// Signs a scoped gateway grant. The grant is bound to one project and one
/// list of scopes, and expires after `ttl_seconds`.
pub fn sign_grant(
    secret: &[u8],
    project_id: &str,
    scopes: &[String],
    ttl_seconds: i64,
) -> Result<String, InternalError> {
    if secret.len() < 16 {
        return Err(InternalError::InvalidKey(
            "signing key must contain at least 16 bytes".to_owned(),
        ));
    }
    if project_id.is_empty() || scopes.is_empty() {
        return Err(InternalError::InvalidToken(
            "project_id and at least one scope are required".to_owned(),
        ));
    }
    if ttl_seconds <= 0 {
        return Err(InternalError::InvalidToken(
            "ttl_seconds must be positive".to_owned(),
        ));
    }
    let exp = now_unix().saturating_add(ttl_seconds);
    let claims = GrantClaims {
        v: TOKEN_VERSION,
        project_id: project_id.to_owned(),
        scopes: scopes.to_vec(),
        exp,
    };
    let payload = serde_json::to_vec(&claims).map_err(|_| InternalError::Serialization)?;
    let payload_b64 = general_purpose::URL_SAFE_NO_PAD.encode(payload);
    let signature = sign(secret, payload_b64.as_bytes())?;
    Ok(format!("{payload_b64}.{signature}"))
}

/// Verifies a scoped gateway grant and returns its claims.
pub fn verify_grant(secret: &[u8], token: &str) -> Result<GrantClaims, InternalError> {
    let mut parts = token.split('.');
    let payload_b64 = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| InternalError::InvalidToken("missing payload".to_owned()))?;
    let signature = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| InternalError::InvalidToken("missing signature".to_owned()))?;
    if parts.next().is_some() {
        return Err(InternalError::InvalidToken("too many parts".to_owned()));
    }

    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret)
        .map_err(|_| InternalError::InvalidKey("invalid signing key".to_owned()))?;
    mac.update(payload_b64.as_bytes());
    let supplied = general_purpose::URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| InternalError::InvalidToken("invalid signature encoding".to_owned()))?;
    mac.verify_slice(&supplied)
        .map_err(|_| InternalError::InvalidToken("signature mismatch".to_owned()))?;

    let payload = general_purpose::URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| InternalError::InvalidToken("invalid payload".to_owned()))?;
    let claims = serde_json::from_slice::<GrantClaims>(&payload)
        .map_err(|_| InternalError::InvalidToken("invalid payload".to_owned()))?;
    if claims.v != TOKEN_VERSION {
        return Err(InternalError::InvalidToken(
            "unsupported version".to_owned(),
        ));
    }
    if claims.project_id.is_empty() || claims.scopes.is_empty() {
        return Err(InternalError::InvalidToken("missing claims".to_owned()));
    }
    if claims.exp < now_unix() {
        return Err(InternalError::ExpiredToken);
    }
    Ok(claims)
}

/// Encrypts a secret with AES-256-GCM. The returned value is base64 of
/// `nonce || ciphertext` and is safe to store in a text column.
pub fn encrypt_secret(key: &[u8], plaintext: &str) -> Result<String, InternalError> {
    let cipher = cipher(key)?;
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(
            &nonce,
            aes_gcm::aead::Payload {
                msg: plaintext.as_bytes(),
                aad: SECRET_AAD,
            },
        )
        .map_err(|_| InternalError::Crypto)?;
    let mut output = Vec::with_capacity(nonce.len() + ciphertext.len());
    output.extend_from_slice(&nonce);
    output.extend_from_slice(&ciphertext);
    Ok(general_purpose::STANDARD.encode(output))
}

pub fn decrypt_secret(key: &[u8], value: &str) -> Result<String, InternalError> {
    let cipher = cipher(key)?;
    let raw = general_purpose::STANDARD
        .decode(value)
        .map_err(|_| InternalError::Crypto)?;
    if raw.len() <= 12 {
        return Err(InternalError::Crypto);
    }
    let (nonce, ciphertext) = raw.split_at(12);
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(nonce),
            aes_gcm::aead::Payload {
                msg: ciphertext,
                aad: SECRET_AAD,
            },
        )
        .map_err(|_| InternalError::Crypto)?;
    String::from_utf8(plaintext).map_err(|_| InternalError::Crypto)
}

/// Accepts either a 64-character hex string or a base64-encoded key of exactly
/// `expected_len` bytes. This lets operators use familiar hex secrets while
/// still supporting generated base64 values.
pub fn parse_key(raw: &str, expected_len: usize) -> Result<Vec<u8>, InternalError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(InternalError::InvalidKey("key is empty".to_owned()));
    }
    if trimmed.len() == expected_len * 2 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut output = Vec::with_capacity(expected_len);
        for index in (0..trimmed.len()).step_by(2) {
            let byte = u8::from_str_radix(&trimmed[index..index + 2], 16)
                .map_err(|_| InternalError::InvalidKey("invalid hex key".to_owned()))?;
            output.push(byte);
        }
        return Ok(output);
    }
    let decoded = general_purpose::STANDARD
        .decode(trimmed)
        .or_else(|_| general_purpose::URL_SAFE_NO_PAD.decode(trimmed))
        .map_err(|_| InternalError::InvalidKey("key must be hex or base64".to_owned()))?;
    if decoded.len() != expected_len {
        return Err(InternalError::InvalidKey(format!(
            "key must contain exactly {expected_len} bytes"
        )));
    }
    Ok(decoded)
}

/// Constant-time comparison for admin tokens and other short secrets.
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut difference = left.len() ^ right.len();
    for index in 0..left.len().max(right.len()) {
        difference |= usize::from(left.get(index).unwrap_or(&0) ^ right.get(index).unwrap_or(&0));
    }
    difference == 0
}

fn cipher(key: &[u8]) -> Result<Aes256Gcm, InternalError> {
    if key.len() != 32 {
        return Err(InternalError::InvalidKey(
            "secret encryption key must contain 32 bytes".to_owned(),
        ));
    }
    Aes256Gcm::new_from_slice(key).map_err(|_| InternalError::InvalidKey("invalid key".to_owned()))
}

fn sign(secret: &[u8], payload: &[u8]) -> Result<String, InternalError> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret)
        .map_err(|_| InternalError::InvalidKey("invalid signing key".to_owned()))?;
    mac.update(payload);
    Ok(general_purpose::URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_token_roundtrip_and_expiry() {
        let secret = b"0123456789abcdef0123456789abcdef";
        let token = sign_turn(secret, "project-a", "conversation-b", 60).unwrap();
        let claims = verify_turn(secret, &token).unwrap();
        assert_eq!(claims.project_id, "project-a");
        assert_eq!(claims.conversation_id, "conversation-b");

        let expired = format!(
            "{}.{}",
            general_purpose::URL_SAFE_NO_PAD.encode(
                serde_json::to_vec(&TurnClaims {
                    v: TOKEN_VERSION,
                    project_id: "p".to_owned(),
                    conversation_id: "c".to_owned(),
                    exp: 1,
                })
                .unwrap()
            ),
            sign(secret, b"payload").unwrap()
        );
        assert!(verify_turn(secret, &expired).is_err());
    }

    #[test]
    fn turn_token_rejects_tampering() {
        let secret = b"0123456789abcdef0123456789abcdef";
        let token = sign_turn(secret, "project-a", "conversation-b", 60).unwrap();

        // Tamper with the payload. The signature is computed over the encoded
        // payload, so any change must invalidate it.
        let mut tampered = token.clone();
        let dot = tampered.find('.').expect("token shape");
        let index = dot / 2;
        let byte = tampered.as_bytes()[index];
        tampered.replace_range(
            index..index + 1,
            &if byte == b'A' { "B" } else { "A" }.to_owned(),
        );
        assert!(verify_turn(secret, &tampered).is_err());

        // Tamper with the signature. The last base64 character only carries two
        // significant bits, so flipping it can decode to the same bytes; use a
        // character in the middle of the signature instead.
        let mut tampered = token.clone().into_bytes();
        let signature_start = token.rfind('.').expect("token shape") + 1;
        let index = signature_start + 5;
        let byte = tampered[index];
        tampered[index] = if byte == b'A' { b'B' } else { b'A' };
        let tampered = String::from_utf8(tampered).unwrap();
        assert!(verify_turn(secret, &tampered).is_err());
    }

    #[test]
    fn grant_roundtrip_scopes_to_one_project() {
        let secret = b"0123456789abcdef0123456789abcdef";
        let scopes = vec!["project:read".to_owned(), "tools:write".to_owned()];
        let token = sign_grant(secret, "project-a", &scopes, 60).unwrap();
        let claims = verify_grant(secret, &token).unwrap();
        assert_eq!(claims.project_id, "project-a");
        assert_eq!(claims.scopes, scopes);
        assert!(verify_grant(b"different-signing-key-32-bytes-long", &token).is_err());
    }

    #[test]
    fn grant_rejects_expiry_and_empty_scopes() {
        let secret = b"0123456789abcdef0123456789abcdef";
        assert!(sign_grant(secret, "project-a", &[], 60).is_err());
        assert!(sign_grant(secret, "project-a", &["read".to_owned()], -10).is_err());
        assert!(sign_grant(secret, "project-a", &["read".to_owned()], 0).is_err());
    }

    #[test]
    fn secret_encryption_roundtrip() {
        let key = parse_key(&"11".repeat(32), 32).unwrap();
        let encrypted = encrypt_secret(&key, "qbe_live_secret").unwrap();
        assert_ne!(encrypted, "qbe_live_secret");
        assert_eq!(decrypt_secret(&key, &encrypted).unwrap(), "qbe_live_secret");
    }

    #[test]
    fn key_parser_accepts_hex_and_base64() {
        let hex = "ab".repeat(32);
        assert_eq!(parse_key(&hex, 32).unwrap(), vec![0xab; 32]);
        let base64 = general_purpose::STANDARD.encode([0xcd; 32]);
        assert_eq!(parse_key(&base64, 32).unwrap(), vec![0xcd; 32]);
    }
}
