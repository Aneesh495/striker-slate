use sha2::{Digest, Sha256};

use crate::fixed::Fixed;
use crate::vec2::Vec2Fx;

/// Returns lowercase hexadecimal SHA-256 of arbitrary byte slice.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex_encode(&digest)
}

/// Returns raw 32-byte SHA-256 digest of arbitrary byte slice.
pub fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(bytes);
    let mut out = [0_u8; 32];
    out.copy_from_slice(&digest);
    out
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const LUT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(LUT[(b >> 4) as usize] as char);
        out.push(LUT[(b & 0x0F) as usize] as char);
    }
    out
}

/// Length-delimited canonical SHA-256 stream builder preventing field concatenation ambiguity.
#[derive(Clone, Default)]
pub struct DigestBuilder {
    hasher: Sha256,
}

impl DigestBuilder {
    pub fn new(domain_tag: &str) -> Self {
        let mut builder = Self {
            hasher: Sha256::new(),
        };
        builder.update_str(domain_tag);
        builder
    }

    pub fn update_bytes(&mut self, bytes: &[u8]) {
        self.hasher.update((bytes.len() as u64).to_le_bytes());
        self.hasher.update(bytes);
    }

    pub fn update_str(&mut self, s: &str) {
        self.update_bytes(s.as_bytes());
    }

    pub fn update_u64(&mut self, v: u64) {
        self.hasher.update(v.to_le_bytes());
    }

    pub fn update_i64(&mut self, v: i64) {
        self.hasher.update(v.to_le_bytes());
    }

    pub fn update_bool(&mut self, b: bool) {
        self.hasher.update([u8::from(b)]);
    }

    pub fn update_fixed(&mut self, f: Fixed) {
        self.update_i64(f.raw());
    }

    pub fn update_vec2(&mut self, v: Vec2Fx) {
        self.update_fixed(v.x);
        self.update_fixed(v.y);
    }

    pub fn finalize_hex(self) -> String {
        let digest = self.hasher.finalize();
        hex_encode(&digest)
    }

    pub fn finalize_bytes(self) -> [u8; 32] {
        let digest = self.hasher.finalize();
        let mut out = [0_u8; 32];
        out.copy_from_slice(&digest);
        out
    }
}
