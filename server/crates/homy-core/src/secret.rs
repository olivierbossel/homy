//! The server key: it seals the credentials of connected storages (XChaCha20-Poly1305). It comes
//! from `HOMY_SECRET_KEY`, or is generated once into `$HOMY_DATA_DIR/secret.key`. Losing it makes
//! sealed credentials unreadable: storages then need their credentials entered again.

use crate::{Error, Result};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use std::path::Path;

#[derive(Clone)]
pub struct ServerKey([u8; 32]);

impl std::fmt::Debug for ServerKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ServerKey(..)")
    }
}

fn parse(text: &str) -> Option<[u8; 32]> {
    let t = text.trim();
    let bytes = B64
        .decode(t)
        .ok()
        .or_else(|| hex::decode(t).ok())
        .filter(|b| b.len() == 32)?;
    bytes.try_into().ok()
}

impl ServerKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// `HOMY_SECRET_KEY` (`env`, base64 or hex of 32 bytes), else the key file in `data_dir`,
    /// created on first start.
    pub fn load(env: Option<&str>, data_dir: &Path) -> std::result::Result<Self, String> {
        if let Some(v) = env.filter(|v| !v.trim().is_empty()) {
            return parse(v)
                .map(Self)
                .ok_or_else(|| "HOMY_SECRET_KEY must be 32 bytes, base64 or hex".into());
        }
        let file = data_dir.join("secret.key");
        if let Ok(text) = std::fs::read_to_string(&file) {
            return parse(&text)
                .map(Self)
                .ok_or_else(|| format!("{} is not a valid key", file.display()));
        }
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
        std::fs::write(&file, B64.encode(key)).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600));
        }
        tracing::warn!(
            "generated a server key in {}: back it up with your data, or set HOMY_SECRET_KEY",
            file.display()
        );
        Ok(Self(key))
    }

    pub fn seal(&self, plain: &[u8]) -> Vec<u8> {
        let cipher = XChaCha20Poly1305::new((&self.0).into());
        let mut nonce = [0u8; 24];
        rand::thread_rng().fill_bytes(&mut nonce);
        let sealed = cipher
            .encrypt(XNonce::from_slice(&nonce), plain)
            .expect("encryption does not fail");
        [nonce.as_slice(), &sealed].concat()
    }

    /// An HMAC-SHA256 of `message`, in hex: for links that work without a session.
    pub fn sign(&self, message: &str) -> String {
        use hmac::{Hmac, Mac};
        let mut mac = <Hmac<sha2::Sha256> as Mac>::new_from_slice(&self.0).expect("any key length");
        mac.update(b"homy-link\0");
        mac.update(message.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    /// Whether `signature` is [`ServerKey::sign`] of `message` (in constant time).
    pub fn verify(&self, message: &str, signature: &str) -> bool {
        use hmac::{Hmac, Mac};
        let Ok(sig) = hex::decode(signature) else {
            return false;
        };
        let mut mac = <Hmac<sha2::Sha256> as Mac>::new_from_slice(&self.0).expect("any key length");
        mac.update(b"homy-link\0");
        mac.update(message.as_bytes());
        mac.verify_slice(&sig).is_ok()
    }

    pub fn open(&self, sealed: &[u8]) -> Result<Vec<u8>> {
        if sealed.len() < 24 {
            return Err(Error::internal("sealed value is too short"));
        }
        let cipher = XChaCha20Poly1305::new((&self.0).into());
        cipher
            .decrypt(XNonce::from_slice(&sealed[..24]), &sealed[24..])
            .map_err(|_| {
                Error::Unavailable(
                    "the stored credentials can't be read with this server key: enter them again"
                        .into(),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_round_trip() {
        let k = ServerKey::from_bytes([7; 32]);
        let s = k.seal(b"password");
        assert_ne!(&s[24..], b"password");
        assert_eq!(k.open(&s).unwrap(), b"password");
        assert!(ServerKey::from_bytes([8; 32]).open(&s).is_err());
    }

    #[test]
    fn key_file_is_created_once() {
        let dir = std::env::temp_dir().join(format!("homy-key-{}", crate::new_id()));
        let a = ServerKey::load(None, &dir).unwrap();
        let b = ServerKey::load(None, &dir).unwrap();
        assert_eq!(a.0, b.0);
        assert!(ServerKey::load(Some("short"), &dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
