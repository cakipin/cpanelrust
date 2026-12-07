//! Envelope encryption AES-256-GCM untuk tabel `secrets`.
//! AAD mengikat ciphertext ke `purpose` + `tenant_id` agar tidak bisa dipindah antar-konteks.
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use rand::{rngs::OsRng, RngCore};
use thiserror::Error;
use zeroize::Zeroizing;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CryptoError {
    #[error("master key harus 32 byte")]
    BadKeyLength,
    #[error("dekripsi gagal")]
    Decrypt,
    #[error("enkripsi gagal")]
    Encrypt,
}

pub struct MasterKey(Zeroizing<[u8; 32]>);

impl MasterKey {
    pub fn from_bytes(b: &[u8]) -> Result<Self, CryptoError> {
        let arr: [u8; 32] = b.try_into().map_err(|_| CryptoError::BadKeyLength)?;
        Ok(Self(Zeroizing::new(arr)))
    }

    pub fn generate() -> Self {
        let mut k = [0u8; 32];
        OsRng.fill_bytes(&mut k);
        Self(Zeroizing::new(k))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

pub struct Sealed {
    pub ciphertext: Vec<u8>,
    pub nonce: [u8; 12],
}

fn aad(purpose: &str, tenant: Option<&str>) -> Vec<u8> {
    format!("{purpose}|{}", tenant.unwrap_or("-")).into_bytes()
}

pub fn seal(
    key: &MasterKey,
    plaintext: &[u8],
    purpose: &str,
    tenant: Option<&str>,
) -> Result<Sealed, CryptoError> {
    let cipher =
        Aes256Gcm::new_from_slice(key.as_bytes()).map_err(|_| CryptoError::BadKeyLength)?;
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let aad = aad(purpose, tenant);
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| CryptoError::Encrypt)?;
    Ok(Sealed { ciphertext, nonce })
}

pub fn open(
    key: &MasterKey,
    sealed: &Sealed,
    purpose: &str,
    tenant: Option<&str>,
) -> Result<Vec<u8>, CryptoError> {
    let cipher =
        Aes256Gcm::new_from_slice(key.as_bytes()).map_err(|_| CryptoError::BadKeyLength)?;
    let aad = aad(purpose, tenant);
    cipher
        .decrypt(
            Nonce::from_slice(&sealed.nonce),
            Payload {
                msg: &sealed.ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| CryptoError::Decrypt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let k = MasterKey::generate();
        let s = seal(&k, b"rahasia", "totp", Some("t1")).unwrap();
        assert_eq!(open(&k, &s, "totp", Some("t1")).unwrap(), b"rahasia");
    }

    #[test]
    fn wrong_key_fails() {
        let s = seal(&MasterKey::generate(), b"x", "totp", None).unwrap();
        assert_eq!(
            open(&MasterKey::generate(), &s, "totp", None),
            Err(CryptoError::Decrypt)
        );
    }

    #[test]
    fn wrong_aad_fails() {
        let k = MasterKey::generate();
        let s = seal(&k, b"x", "totp", Some("t1")).unwrap();
        assert!(open(&k, &s, "totp", Some("t2")).is_err());
        assert!(open(&k, &s, "dns", Some("t1")).is_err());
    }

    #[test]
    fn tampered_ciphertext_fails() {
        let k = MasterKey::generate();
        let mut s = seal(&k, b"data", "p", None).unwrap();
        s.ciphertext[0] ^= 1;
        assert!(open(&k, &s, "p", None).is_err());
    }

    #[test]
    fn nonce_is_unique() {
        let k = MasterKey::generate();
        let a = seal(&k, b"x", "p", None).unwrap();
        let b = seal(&k, b"x", "p", None).unwrap();
        assert_ne!(a.nonce, b.nonce);
    }

    #[test]
    fn bad_key_length_rejected() {
        assert!(MasterKey::from_bytes(&[0u8; 16]).is_err());
    }
}
