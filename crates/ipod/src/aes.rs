//! AES-128 on one block, as FIPS-197 defines it: what [`crate::hash72`] needs, and nothing more
//! (no modes, no other key sizes). Its S-boxes are [`crate::hash58`]'s, computed from the same
//! definition.

use crate::hash58::{INVERSE_SBOX, SBOX, multiply};

/// The round keys of a 128-bit key: eleven of 16 bytes.
pub(crate) struct Aes128 {
    round_keys: [[u8; 16]; 11],
}

impl Aes128 {
    /// The key schedule (FIPS-197, 5.2).
    pub(crate) fn new(key: &[u8; 16]) -> Self {
        let mut words = [[0u8; 4]; 44];
        for (i, word) in key.as_chunks::<4>().0.iter().enumerate() {
            words[i] = *word;
        }
        let mut rcon = 1u8;
        for i in 4..44 {
            let mut temp = words[i - 1];
            if i % 4 == 0 {
                temp.rotate_left(1);
                temp = temp.map(|b| SBOX[usize::from(b)]);
                temp[0] ^= rcon;
                rcon = multiply(rcon, 2);
            }
            for (j, byte) in temp.iter().enumerate() {
                words[i][j] = words[i - 4][j] ^ byte;
            }
        }
        let mut round_keys = [[0u8; 16]; 11];
        for (round, key) in round_keys.iter_mut().enumerate() {
            for column in 0..4 {
                key[column * 4..column * 4 + 4].copy_from_slice(&words[round * 4 + column]);
            }
        }
        Self { round_keys }
    }

    /// One block encrypted (FIPS-197, 5.1).
    pub(crate) fn encrypt(&self, block: &[u8; 16]) -> [u8; 16] {
        let mut state = xor(block, &self.round_keys[0]);
        for (round, key) in self.round_keys.iter().enumerate().skip(1) {
            state = state.map(|b| SBOX[usize::from(b)]);
            state = shift_rows(&state);
            if round < 10 {
                state = mix_columns(&state, [2, 3, 1, 1]);
            }
            state = xor(&state, key);
        }
        state
    }

    /// One block decrypted (FIPS-197, 5.3).
    pub(crate) fn decrypt(&self, block: &[u8; 16]) -> [u8; 16] {
        let mut state = xor(block, &self.round_keys[10]);
        for round in (0..10).rev() {
            state = inverse_shift_rows(&state);
            state = state.map(|b| INVERSE_SBOX[usize::from(b)]);
            state = xor(&state, &self.round_keys[round]);
            if round > 0 {
                state = mix_columns(&state, [14, 11, 13, 9]);
            }
        }
        state
    }
}

/// Two blocks XORed.
pub(crate) fn xor(a: &[u8; 16], b: &[u8; 16]) -> [u8; 16] {
    std::array::from_fn(|i| a[i] ^ b[i])
}

/// Row `r` of the state (its bytes `r`, `r + 4`, …) rotated left by `r`.
fn shift_rows(state: &[u8; 16]) -> [u8; 16] {
    std::array::from_fn(|i| {
        let (row, column) = (i % 4, i / 4);
        state[row + 4 * ((column + row) % 4)]
    })
}

/// [`shift_rows`] undone.
fn inverse_shift_rows(state: &[u8; 16]) -> [u8; 16] {
    std::array::from_fn(|i| {
        let (row, column) = (i % 4, i / 4);
        state[row + 4 * ((column + 4 - row) % 4)]
    })
}

/// Each column multiplied by the circulant matrix whose first row is `coefficients`: `[2, 3, 1,
/// 1]` mixes, `[14, 11, 13, 9]` unmixes.
fn mix_columns(state: &[u8; 16], coefficients: [u8; 4]) -> [u8; 16] {
    std::array::from_fn(|i| {
        let (row, column) = (i % 4, i / 4);
        (0..4).fold(0, |sum, k| {
            sum ^ multiply(coefficients[(k + 4 - row) % 4], state[column * 4 + k])
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn bytes(hex: &str) -> [u8; 16] {
        std::array::from_fn(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
    }

    #[test]
    fn it_is_fips_197s_aes_128() {
        // Appendix C.1, and Appendix B's key and block.
        let aes = Aes128::new(&bytes("000102030405060708090a0b0c0d0e0f"));
        let block = bytes("00112233445566778899aabbccddeeff");
        assert_eq!(hex(&aes.encrypt(&block)), "69c4e0d86a7b0430d8cdb78070b4c55a");
        assert_eq!(aes.decrypt(&aes.encrypt(&block)), block);
        let aes = Aes128::new(&bytes("2b7e151628aed2a6abf7158809cf4f3c"));
        assert_eq!(
            hex(&aes.encrypt(&bytes("3243f6a8885a308d313198a2e0370734"))),
            "3925841d02dc09fbdc118597196a0b32"
        );
        assert_eq!(hex(&aes.round_keys[10]), "d014f9a8c9ee2589e13f0cc8b6630ca6");
    }
}
