//! Pure-Rust stream ciphers (ChaCha20 RFC 8439 and Salsa20/20) for KeePass KDBX
//! outer encryption and inner protected-value stream decryption/encryption.

use zeroize::{Zeroize, ZeroizeOnDrop};

/// Inner stream cipher used by KDBX to protect sensitive XML `<Value Protected="True">` fields.
pub enum InnerStreamCipher {
    /// No inner stream cipher (`ID = 0`).
    None,
    /// Salsa20/20 (`ID = 1`, standard for KDBX 3.1).
    Salsa20(Salsa20),
    /// ChaCha20 RFC 8439 (`ID = 2`, standard for KDBX 4.x).
    ChaCha20(ChaCha20),
}

impl InnerStreamCipher {
    /// XORs `data` in-place with the next bytes from the inner keystream.
    pub fn apply_keystream(&mut self, data: &mut [u8]) {
        match self {
            Self::None => {}
            Self::Salsa20(cipher) => cipher.apply_keystream(data),
            Self::ChaCha20(cipher) => cipher.apply_keystream(data),
        }
    }
}

/// RFC 8439 ChaCha20 stream cipher (256-bit key, 96-bit nonce, 32-bit counter).
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ChaCha20 {
    key: [u32; 8],
    nonce: [u32; 3],
    counter: u32,
    keystream: [u8; 64],
    pos: usize,
}

impl ChaCha20 {
    /// Creates a new ChaCha20 instance initialized at block counter `0`.
    pub fn new(key: &[u8; 32], nonce: &[u8; 12]) -> Self {
        let mut key_words = [0u32; 8];
        for (i, chunk) in key.chunks_exact(4).enumerate() {
            key_words[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        let mut nonce_words = [0u32; 3];
        for (i, chunk) in nonce.chunks_exact(4).enumerate() {
            nonce_words[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        Self {
            key: key_words,
            nonce: nonce_words,
            counter: 0,
            keystream: [0u8; 64],
            pos: 64,
        }
    }

    #[inline]
    fn quarter_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
        state[a] = state[a].wrapping_add(state[b]);
        state[d] = (state[d] ^ state[a]).rotate_left(16);
        state[c] = state[c].wrapping_add(state[d]);
        state[b] = (state[b] ^ state[c]).rotate_left(12);
        state[a] = state[a].wrapping_add(state[b]);
        state[d] = (state[d] ^ state[a]).rotate_left(8);
        state[c] = state[c].wrapping_add(state[d]);
        state[b] = (state[b] ^ state[c]).rotate_left(7);
    }

    fn refill(&mut self) {
        let initial: [u32; 16] = [
            0x6170_7865,
            0x3320_646e,
            0x7962_2d32,
            0x6b20_6574,
            self.key[0],
            self.key[1],
            self.key[2],
            self.key[3],
            self.key[4],
            self.key[5],
            self.key[6],
            self.key[7],
            self.counter,
            self.nonce[0],
            self.nonce[1],
            self.nonce[2],
        ];
        let mut working = initial;

        for _ in 0..10 {
            // Column rounds
            Self::quarter_round(&mut working, 0, 4, 8, 12);
            Self::quarter_round(&mut working, 1, 5, 9, 13);
            Self::quarter_round(&mut working, 2, 6, 10, 14);
            Self::quarter_round(&mut working, 3, 7, 11, 15);
            // Diagonal rounds
            Self::quarter_round(&mut working, 0, 5, 10, 15);
            Self::quarter_round(&mut working, 1, 6, 11, 12);
            Self::quarter_round(&mut working, 2, 7, 8, 13);
            Self::quarter_round(&mut working, 3, 4, 9, 14);
        }

        for (i, (w, init)) in working.iter().zip(initial.iter()).enumerate() {
            let bytes = w.wrapping_add(*init).to_le_bytes();
            self.keystream[i * 4..i * 4 + 4].copy_from_slice(&bytes);
        }

        self.counter = self.counter.wrapping_add(1);
        self.pos = 0;
    }

    /// XORs `data` in-place with the ChaCha20 keystream.
    pub fn apply_keystream(&mut self, data: &mut [u8]) {
        for byte in data.iter_mut() {
            if self.pos >= 64 {
                self.refill();
            }
            *byte ^= self.keystream[self.pos];
            self.pos += 1;
        }
    }
}

/// Salsa20/20 stream cipher (256-bit key, 64-bit nonce, 64-bit counter).
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Salsa20 {
    key: [u32; 8],
    nonce: [u32; 2],
    counter: u64,
    keystream: [u8; 64],
    pos: usize,
}

impl Salsa20 {
    /// Creates a new Salsa20/20 instance initialized at block counter `0`.
    pub fn new(key: &[u8; 32], nonce: &[u8; 8]) -> Self {
        let mut key_words = [0u32; 8];
        for (i, chunk) in key.chunks_exact(4).enumerate() {
            key_words[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        let mut nonce_words = [0u32; 2];
        for (i, chunk) in nonce.chunks_exact(4).enumerate() {
            nonce_words[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        Self {
            key: key_words,
            nonce: nonce_words,
            counter: 0,
            keystream: [0u8; 64],
            pos: 64,
        }
    }

    #[inline]
    fn quarter_round(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
        x[b] ^= x[a].wrapping_add(x[d]).rotate_left(7);
        x[c] ^= x[b].wrapping_add(x[a]).rotate_left(9);
        x[d] ^= x[c].wrapping_add(x[b]).rotate_left(13);
        x[a] ^= x[d].wrapping_add(x[c]).rotate_left(18);
    }

    fn refill(&mut self) {
        let ctr_lo = self.counter as u32;
        let ctr_hi = (self.counter >> 32) as u32;
        let initial: [u32; 16] = [
            0x6170_7865,
            self.key[0],
            self.key[1],
            self.key[2],
            self.key[3],
            0x3320_646e,
            self.nonce[0],
            self.nonce[1],
            ctr_lo,
            ctr_hi,
            0x7962_2d32,
            self.key[4],
            self.key[5],
            self.key[6],
            self.key[7],
            0x6b20_6574,
        ];
        let mut working = initial;

        for _ in 0..10 {
            // Column rounds
            Self::quarter_round(&mut working, 0, 4, 8, 12);
            Self::quarter_round(&mut working, 5, 9, 13, 1);
            Self::quarter_round(&mut working, 10, 14, 2, 6);
            Self::quarter_round(&mut working, 15, 3, 7, 11);
            // Row rounds
            Self::quarter_round(&mut working, 0, 1, 2, 3);
            Self::quarter_round(&mut working, 5, 6, 7, 4);
            Self::quarter_round(&mut working, 10, 11, 8, 9);
            Self::quarter_round(&mut working, 15, 12, 13, 14);
        }

        for (i, (w, init)) in working.iter().zip(initial.iter()).enumerate() {
            let bytes = w.wrapping_add(*init).to_le_bytes();
            self.keystream[i * 4..i * 4 + 4].copy_from_slice(&bytes);
        }

        self.counter = self.counter.wrapping_add(1);
        self.pos = 0;
    }

    /// XORs `data` in-place with the Salsa20/20 keystream.
    pub fn apply_keystream(&mut self, data: &mut [u8]) {
        for byte in data.iter_mut() {
            if self.pos >= 64 {
                self.refill();
            }
            *byte ^= self.keystream[self.pos];
            self.pos += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chacha20_matches_rfc8439_section_2_4_2_vector() {
        let key: [u8; 32] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
            0x1c, 0x1d, 0x1e, 0x1f,
        ];
        let nonce: [u8; 12] = [
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4a, 0x00, 0x00, 0x00, 0x00,
        ];
        let mut cipher = ChaCha20::new(&key, &nonce);
        // RFC 8439 section 2.4.2 starts at counter = 1, so skip block 0.
        let mut skip = [0u8; 64];
        cipher.apply_keystream(&mut skip);

        let plaintext = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let mut buf = plaintext.to_vec();
        cipher.apply_keystream(&mut buf);

        let expected: [u8; 16] = [
            0x6e, 0x2e, 0x35, 0x9a, 0x25, 0x68, 0xf9, 0x80, 0x41, 0xba, 0x07, 0x28, 0xdd, 0x0d,
            0x69, 0x81,
        ];
        assert_eq!(&buf[..16], &expected);
    }

    #[test]
    fn salsa20_roundtrip_should_match_plaintext() {
        let key = [0x42u8; 32];
        let nonce = [0xE8, 0x30, 0x09, 0x4B, 0x97, 0x20, 0x5D, 0x2A];
        let msg = b"FerriVault KeePass Salsa20 test";
        let mut buf = msg.to_vec();
        Salsa20::new(&key, &nonce).apply_keystream(&mut buf);
        assert_ne!(&buf, msg);
        Salsa20::new(&key, &nonce).apply_keystream(&mut buf);
        assert_eq!(&buf, msg);
    }
}
