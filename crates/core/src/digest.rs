use data_encoding::{BASE64, HEXLOWER, HEXLOWER_PERMISSIVE};
use sha2::{Digest as _, Sha256, Sha512};
use std::fmt;

/// An expected checksum. The length is part of the type, so a truncated value
/// from a feed cannot be constructed.
#[derive(Clone, PartialEq, Eq)]
pub enum Digest {
    Sha256([u8; 32]),
    Sha512([u8; 64]),
}

impl Digest {
    pub fn sha256_hex(s: &str) -> Option<Self> {
        let bytes = HEXLOWER_PERMISSIVE.decode(s.as_bytes()).ok()?;
        Some(Digest::Sha256(bytes.try_into().ok()?))
    }

    pub fn sha512_hex(s: &str) -> Option<Self> {
        let bytes = HEXLOWER_PERMISSIVE.decode(s.as_bytes()).ok()?;
        Some(Digest::Sha512(bytes.try_into().ok()?))
    }

    pub fn sha512_base64(s: &str) -> Option<Self> {
        let bytes = BASE64.decode(s.as_bytes()).ok()?;
        Some(Digest::Sha512(bytes.try_into().ok()?))
    }

    pub fn hasher(&self) -> Hasher {
        match self {
            Digest::Sha256(_) => Hasher::Sha256(Sha256::new()),
            Digest::Sha512(_) => Hasher::Sha512(Sha512::new()),
        }
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Digest::Sha256(b) => write!(f, "sha256:{}", HEXLOWER.encode(b)),
            Digest::Sha512(b) => write!(f, "sha512:{}", HEXLOWER.encode(b)),
        }
    }
}

impl fmt::Debug for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

pub enum Hasher {
    Sha256(Sha256),
    Sha512(Sha512),
}

impl Hasher {
    pub fn update(&mut self, data: &[u8]) {
        match self {
            Hasher::Sha256(h) => h.update(data),
            Hasher::Sha512(h) => h.update(data),
        }
    }

    pub fn finish(self) -> Digest {
        match self {
            Hasher::Sha256(h) => Digest::Sha256(h.finalize().into()),
            Hasher::Sha512(h) => Digest::Sha512(h.finalize().into()),
        }
    }
}
