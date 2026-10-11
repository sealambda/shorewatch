//! Frame crypto (spec section 6.4).
//!
//! - `K_enc` = AES-ECB(K, 0x01 ‖ 0x00×15), `K_mic` = AES-ECB(K, 0x02 ‖ 0x00×15)
//! - Body: AES-128-CTR with `K_enc`, counter block
//!   0x01 ‖ `ver_type` ‖ `src_id` (3) ‖ seq (3) ‖ 0x00×7 ‖ block index (1 byte, from 1)
//! - MIC: first 4 bytes of AES-CMAC(K_mic, header ‖ ciphertext)

use aes::Aes128;
use aes::cipher::{Array, BlockCipherEncrypt, KeyInit, KeyIvInit, StreamCipher};
use cmac::{Cmac, Mac};

/// Community key length (AES-128).
pub const KEY_LEN: usize = 16;
/// Truncated CMAC length carried in every frame.
pub const MIC_LEN: usize = 4;
/// Cleartext header length that seeds the counter block.
pub const HEADER_LEN: usize = 7;

type Aes128Ctr = ctr::Ctr32BE<Aes128>;

/// Keys derived from the deployment's community key.
#[derive(Clone, PartialEq, Eq)]
pub struct Keys {
    k_enc: [u8; KEY_LEN],
    k_mic: [u8; KEY_LEN],
}

impl core::fmt::Debug for Keys {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Keys { .. }")
    }
}

fn aes_ecb(key: &[u8; KEY_LEN], block: [u8; 16]) -> [u8; 16] {
    let cipher = Aes128::new(&Array::from(*key));
    let mut b = Array::from(block);
    cipher.encrypt_block(&mut b);
    b.into()
}

impl Keys {
    /// Derives `K_enc` and `K_mic` from the community key K.
    #[must_use]
    pub fn derive(community_key: &[u8; KEY_LEN]) -> Self {
        let mut c_enc = [0u8; 16];
        c_enc[0] = 0x01;
        let mut c_mic = [0u8; 16];
        c_mic[0] = 0x02;
        Self {
            k_enc: aes_ecb(community_key, c_enc),
            k_mic: aes_ecb(community_key, c_mic),
        }
    }

    #[must_use]
    pub fn k_enc(&self) -> &[u8; KEY_LEN] {
        &self.k_enc
    }

    #[must_use]
    pub fn k_mic(&self) -> &[u8; KEY_LEN] {
        &self.k_mic
    }

    /// The initial CTR counter block for a frame with this cleartext header.
    #[must_use]
    pub fn counter_block(header: &[u8; HEADER_LEN]) -> [u8; 16] {
        let mut iv = [0u8; 16];
        iv[0] = 0x01;
        iv[1..8].copy_from_slice(header);
        iv[15] = 0x01;
        iv
    }

    /// Encrypts or decrypts `data` in place (CTR is symmetric).
    pub fn apply_ctr(&self, header: &[u8; HEADER_LEN], data: &mut [u8]) {
        let iv = Self::counter_block(header);
        let mut c = Aes128Ctr::new(&Array::from(self.k_enc), &Array::from(iv));
        c.apply_keystream(data);
    }

    /// CMAC over `header ‖ ciphertext`, not yet finalised.
    fn cmac(&self, header: &[u8], ciphertext: &[u8]) -> Cmac<Aes128> {
        let mut mac = <Cmac<Aes128> as KeyInit>::new(&Array::from(self.k_mic));
        mac.update(header);
        mac.update(ciphertext);
        mac
    }

    /// Truncated CMAC over `header ‖ ciphertext`.
    #[must_use]
    pub fn mic(&self, header: &[u8], ciphertext: &[u8]) -> [u8; MIC_LEN] {
        let full = self.cmac(header, ciphertext).finalize().into_bytes();
        let mut out = [0u8; MIC_LEN];
        for (o, b) in out.iter_mut().zip(full.iter()) {
            *o = *b;
        }
        out
    }

    /// Constant-time check of a received MIC, by the `digest` crate (ADR 0100).
    #[must_use]
    pub fn verify_mic(&self, header: &[u8], ciphertext: &[u8], mic: &[u8]) -> bool {
        // The crate accepts any tag of 1 to 16 bytes: a 1-byte MIC would pass
        // one time in 256.
        mic.len() == MIC_LEN
            && self
                .cmac(header, ciphertext)
                .verify_truncated_left(mic)
                .is_ok()
    }
}

/// Parses a 32-character hex key (as typed on the provisioning console).
#[must_use]
pub fn parse_hex_key(s: &str) -> Option<[u8; KEY_LEN]> {
    let bytes = s.trim().as_bytes();
    if bytes.len() != KEY_LEN * 2 {
        return None;
    }
    let mut out = [0u8; KEY_LEN];
    let (pairs, _) = bytes.as_chunks::<2>();
    for (o, &[hi, lo]) in out.iter_mut().zip(pairs) {
        let (hi, lo) = (hex_nibble(hi)?, hex_nibble(lo)?);
        *o = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(c: u8) -> Option<u8> {
    char::from(c)
        .to_digit(16)
        .and_then(|d| u8::try_from(d).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(s: &str) -> [u8; 16] {
        parse_hex_key(s).unwrap()
    }

    #[test]
    fn cmac_rfc4493_vectors() {
        // RFC 4493 section 4, K = 2b7e1516 28aed2a6 abf71588 09cf4f3c.
        let k = h("2b7e151628aed2a6abf7158809cf4f3c");
        let mut mac = <Cmac<Aes128> as KeyInit>::new(&Array::from(k));
        mac.update(&[]);
        assert_eq!(
            mac.finalize().into_bytes().as_slice(),
            &h("bb1d6929e95937287fa37d129b756746")
        );
        let msg = h("6bc1bee22e409f96e93d7e117393172a");
        let mut mac = <Cmac<Aes128> as KeyInit>::new(&Array::from(k));
        mac.update(&msg);
        assert_eq!(
            mac.finalize().into_bytes().as_slice(),
            &h("070a16b46b4d4144f79bdd9dd04a287c")
        );
    }

    #[test]
    fn aes_fips197_vector() {
        // FIPS-197 appendix C.1.
        let k = h("000102030405060708090a0b0c0d0e0f");
        let p = h("00112233445566778899aabbccddeeff");
        assert_eq!(aes_ecb(&k, p), h("69c4e0d86a7b0430d8cdb78070b4c55a"));
    }

    #[test]
    fn ctr_round_trip_and_counter_layout() {
        let keys = Keys::derive(&[7u8; 16]);
        let header = [0x01, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06];
        let iv = Keys::counter_block(&header);
        assert_eq!(
            iv,
            [1, 1, 1, 2, 3, 4, 5, 6, 0, 0, 0, 0, 0, 0, 0, 1],
            "counter block layout from spec 6.4"
        );
        // Single block: keystream = AES(K_enc, counter block).
        let mut data = [0u8; 14];
        keys.apply_ctr(&header, &mut data);
        let ks = aes_ecb(keys.k_enc(), iv);
        assert_eq!(&data[..], &ks[..14]);
        keys.apply_ctr(&header, &mut data);
        assert_eq!(data, [0u8; 14]);
    }

    #[test]
    fn mic_rejects_tampering() {
        let keys = Keys::derive(&[1u8; 16]);
        let mic = keys.mic(b"header!", b"body");
        assert!(keys.verify_mic(b"header!", b"body", &mic));
        assert!(!keys.verify_mic(b"header?", b"body", &mic));
        assert!(!keys.verify_mic(b"header!", b"bodY", &mic));
        assert!(!keys.verify_mic(b"header!", b"body", &mic[..3]));
        assert!(!keys.verify_mic(b"header!", b"body", &mic[..1]));
        assert!(!keys.verify_mic(b"header!", b"body", &[]));
    }

    #[test]
    fn mic_rejects_equal_xor_delta_in_two_bytes() {
        // Spec 6.4: receivers drop any MIC that differs from the CMAC prefix.
        // Errors of equal XOR delta in two bytes must not cancel each other out.
        let keys = Keys::derive(&[1u8; 16]);
        let mic = keys.mic(b"header!", b"body");
        for (i, j) in [(0, 1), (0, 3), (1, 2), (2, 3)] {
            for delta in [0x01u8, 0x5A, 0xFF] {
                let mut bad = mic;
                bad[i] ^= delta;
                bad[j] ^= delta;
                assert!(
                    !keys.verify_mic(b"header!", b"body", &bad),
                    "bytes {i},{j} delta {delta:#04x}"
                );
            }
        }
        let mut long = [0u8; MIC_LEN + 1];
        long[..MIC_LEN].copy_from_slice(&mic);
        assert!(!keys.verify_mic(b"header!", b"body", &long));
    }

    #[test]
    fn hex_key_parsing() {
        assert!(parse_hex_key("00").is_none());
        assert!(parse_hex_key("zz0102030405060708090a0b0c0d0e0f").is_none());
        assert_eq!(
            parse_hex_key("000102030405060708090A0B0C0D0E0F").unwrap()[15],
            0x0f
        );
    }
}
