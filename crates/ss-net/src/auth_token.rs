use serde::{Deserialize, Serialize};
use ss_math::sha256_hex;
use ss_rules::Seat;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedSeatToken {
    pub room_id: String,
    pub seat: Seat,
    pub issued_epoch_s: u64,
    pub expires_epoch_s: u64,
    pub nonce_hex: String,
    pub signature_hex: String,
}

/// Issues and verifies room-scoped, expiring seat authorization tokens using
/// canonical SHA-256 domain-separated keyed hashing (constant-time equality compare).
#[derive(Debug, Clone)]
pub struct RoomTokenAuthority {
    secret_key: String,
}

impl RoomTokenAuthority {
    pub fn new(secret_key: impl Into<String>) -> Self {
        Self {
            secret_key: secret_key.into(),
        }
    }

    pub fn issue(
        &self,
        room_id: &str,
        seat: Seat,
        now_epoch_s: u64,
        ttl_secs: u64,
        nonce_hex: &str,
    ) -> SignedSeatToken {
        let expires_epoch_s = now_epoch_s.saturating_add(ttl_secs);
        let sig = self.compute_mac(room_id, seat, now_epoch_s, expires_epoch_s, nonce_hex);
        SignedSeatToken {
            room_id: room_id.to_string(),
            seat,
            issued_epoch_s: now_epoch_s,
            expires_epoch_s,
            nonce_hex: nonce_hex.to_string(),
            signature_hex: sig,
        }
    }

    pub fn verify(
        &self,
        token: &SignedSeatToken,
        expected_room: &str,
        expected_seat: Seat,
        now_epoch_s: u64,
    ) -> Result<(), &'static str> {
        if token.room_id != expected_room {
            return Err("token room mismatch");
        }
        if token.seat != expected_seat {
            return Err("token seat mismatch");
        }
        if now_epoch_s > token.expires_epoch_s {
            return Err("token expired");
        }
        let expected_sig = self.compute_mac(
            &token.room_id,
            token.seat,
            token.issued_epoch_s,
            token.expires_epoch_s,
            &token.nonce_hex,
        );
        if !ct_eq_str(&expected_sig, &token.signature_hex) {
            return Err("invalid token MAC signature");
        }
        Ok(())
    }

    fn compute_mac(
        &self,
        room_id: &str,
        seat: Seat,
        issued: u64,
        expires: u64,
        nonce: &str,
    ) -> String {
        let msg = format!(
            "ss-auth-v1|{}|{}|{}|{}|{}|{}",
            self.secret_key,
            room_id,
            seat.label(),
            issued,
            expires,
            nonce
        );
        sha256_hex(msg.as_bytes())
    }
}

fn ct_eq_str(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_token_authority_verifies_scope_and_expiry() {
        let auth = RoomTokenAuthority::new("local-dev-key-2026");
        let mut tok = auth.issue("ss-001", Seat::South, 1000, 300, "n01");
        assert!(auth.verify(&tok, "ss-001", Seat::South, 1100).is_ok());
        assert!(auth.verify(&tok, "ss-001", Seat::North, 1100).is_err());
        assert!(auth.verify(&tok, "ss-001", Seat::South, 1400).is_err());
        tok.signature_hex.replace_range(0..2, "ff");
        assert!(auth.verify(&tok, "ss-001", Seat::South, 1100).is_err());
    }
}
