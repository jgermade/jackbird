//! `hash58`, the signature the iPod classic (6G, 6.5G, 7G) and the nano 3G and 4G check on their
//! `iTunesDB` (scheme `1` at `mhbd` `0x30`).
//!
//! Written from what libgpod's `src/itdb_hash58.c` does (BSD-3, "Copyright (C) 2007 Christophe
//! Fergeau … heavily based on the proof-of-concept code written by wtbw"), read on 2026-11-29; no
//! code or table is copied from it (`RECORD/2026-11-14.ipod-sync.WIP.md`, 2026-11-29 13:40):
//!
//! - **The key** ([`key`]): the device's 8-byte FireWire GUID as four pairs of bytes; each pair's
//!   least common multiple (1 when either is 0), whose high and low bytes are each looked up in
//!   AES's S-box and in its inverse, 16 bytes in all; then the SHA-1 of [`FIXED`] and those 16.
//!   libgpod's two tables are those two (48 entries of each compared); they are computed here
//!   from AES's definition ([`SBOX`], [`INVERSE_SBOX`]).
//! - **The signature** ([`signature`]): an HMAC-SHA1 with that key over the whole database, with
//!   the scheme `1` at `0x30` and [`ZEROED`] zeroed first; written at `0x58..0x6C`
//!   ([`SIGNATURE`]), the other fields left as they were.

use std::ops::Range;

use sha1::{Digest, Sha1};

/// The scheme `mhbd` names at `0x30` for `hash58`.
pub const SCHEME: u16 = 1;
/// Where the signature is, in the `mhbd` header.
pub const SIGNATURE: Range<usize> = 0x58..0x6C;
/// The header fields zeroed while the signature is made: the database ID (`0x18`), 20 bytes at
/// `0x32`, and the signature itself.
pub const ZEROED: [Range<usize>; 3] = [0x18..0x20, 0x32..0x46, SIGNATURE];
/// The bytes hashed before the GUID's.
pub const FIXED: [u8; 18] = [
    0x67, 0x23, 0xFE, 0x30, 0x45, 0x33, 0xF8, 0x90, 0x99, 0x21, 0x07, 0xC1, 0xD0, 0x12, 0xB2, 0xA1, 0x07, 0x81,
];

/// A product in AES's field, GF(2⁸) modulo x⁸ + x⁴ + x³ + x + 1.
pub(crate) const fn multiply(mut a: u8, mut b: u8) -> u8 {
    let mut product = 0u8;
    while b != 0 {
        if b & 1 != 0 {
            product ^= a;
        }
        let carry = a & 0x80 != 0;
        a <<= 1;
        if carry {
            a ^= 0x1B;
        }
        b >>= 1;
    }
    product
}

/// AES's S-box: each byte's inverse in its field (0 for 0), then its affine map.
const fn sbox() -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut x = 0usize;
    while x < 256 {
        let mut inverse = 0u8;
        if x != 0 {
            let mut y = 1usize;
            while y < 256 {
                if multiply(x as u8, y as u8) == 1 {
                    inverse = y as u8;
                    break;
                }
                y += 1;
            }
        }
        let b = inverse;
        table[x] = b ^ b.rotate_left(1) ^ b.rotate_left(2) ^ b.rotate_left(3) ^ b.rotate_left(4) ^ 0x63;
        x += 1;
    }
    table
}

/// The S-box's inverse.
const fn inverse_sbox() -> [u8; 256] {
    let forward = sbox();
    let mut table = [0u8; 256];
    let mut x = 0usize;
    while x < 256 {
        table[forward[x] as usize] = x as u8;
        x += 1;
    }
    table
}

/// AES's S-box (libgpod's `table1`).
pub const SBOX: [u8; 256] = sbox();
/// Its inverse (libgpod's `table2`).
pub const INVERSE_SBOX: [u8; 256] = inverse_sbox();

/// The least common multiple of two bytes, 1 when either is 0 (it fits 16 bits: at most 255 × 254).
fn lcm(a: u8, b: u8) -> u16 {
    if a == 0 || b == 0 {
        return 1;
    }
    let (mut x, mut y) = (u32::from(a), u32::from(b));
    while y != 0 {
        (x, y) = (y, x % y);
    }
    (u32::from(a) * u32::from(b) / x) as u16
}

/// The HMAC key for a device's FireWire GUID.
pub fn key(guid: &[u8; 8]) -> [u8; 20] {
    let mut y = [0u8; 16];
    for (i, [a, b]) in guid.as_chunks::<2>().0.iter().enumerate() {
        let [hi, lo] = lcm(*a, *b).to_be_bytes();
        y[i * 4] = SBOX[usize::from(hi)];
        y[i * 4 + 1] = INVERSE_SBOX[usize::from(hi)];
        y[i * 4 + 2] = SBOX[usize::from(lo)];
        y[i * 4 + 3] = INVERSE_SBOX[usize::from(lo)];
    }
    let mut hasher = Sha1::new();
    hasher.update(FIXED);
    hasher.update(y);
    hasher.finalize().into()
}

/// HMAC-SHA1 (RFC 2104) of `data` under `key`.
pub fn hmac_sha1(key: &[u8], data: &[u8]) -> [u8; 20] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..20].copy_from_slice(&Sha1::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |byte: u8| block.map(|b| b ^ byte);
    let inner: [u8; 20] = Sha1::new().chain_update(pad(0x36)).chain_update(data).finalize().into();
    Sha1::new()
        .chain_update(pad(0x5C))
        .chain_update(inner)
        .finalize()
        .into()
}

/// The signature of `database` for `guid`, whatever its header holds now: made over a copy with
/// the scheme set and [`ZEROED`] zeroed. `None` when it is shorter than its header's signature.
pub fn signature(database: &[u8], guid: &[u8; 8]) -> Option<[u8; 20]> {
    if database.len() < SIGNATURE.end {
        return None;
    }
    let mut copy = database.to_vec();
    copy[0x30..0x32].copy_from_slice(&SCHEME.to_le_bytes());
    for range in ZEROED {
        copy[range].fill(0);
    }
    Some(hmac_sha1(&key(guid), &copy))
}

/// Signs `database` in place for `guid`: the scheme at `0x30` and the signature at `0x58`. False
/// (and nothing changed) when it is too short.
pub fn sign_database(database: &mut [u8], guid: &[u8; 8]) -> bool {
    let Some(signature) = signature(database, guid) else {
        return false;
    };
    database[0x30..0x32].copy_from_slice(&SCHEME.to_le_bytes());
    database[SIGNATURE].copy_from_slice(&signature);
    true
}

/// Whether `database` names `hash58` and carries its signature for `guid`.
pub fn verify_database(database: &[u8], guid: &[u8; 8]) -> bool {
    database.len() >= SIGNATURE.end
        && database[0x30..0x32] == SCHEME.to_le_bytes()
        && signature(database, guid).is_some_and(|s| database[SIGNATURE] == s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn the_tables_are_aes_s_box_and_its_inverse() {
        // FIPS-197's first and last rows, and its 0x40 row, as libgpod's tables have them.
        assert_eq!(hex(&SBOX[..16]), "637c777bf26b6fc53001672bfed7ab76");
        assert_eq!(hex(&SBOX[0x40..0x50]), "09832c1a1b6e5aa0523bd6b329e32f84");
        assert_eq!(hex(&SBOX[0xF0..]), "8ca1890dbfe6426841992d0fb054bb16");
        assert_eq!(hex(&INVERSE_SBOX[..16]), "52096ad53036a538bf40a39e81f3d7fb");
        assert_eq!(hex(&INVERSE_SBOX[0x40..0x50]), "72f8f66486689816d4a45ccc5d65b692");
        assert_eq!(hex(&INVERSE_SBOX[0xF0..]), "172b047eba77d626e169146355210c7d");
        assert!((0..256).all(|x| usize::from(INVERSE_SBOX[usize::from(SBOX[x])]) == x));
    }

    #[test]
    fn the_hmac_is_rfc_2202s() {
        assert_eq!(
            hex(&hmac_sha1(&[0x0B; 20], b"Hi There")),
            "b617318655057264e28bc0b6fb378c8ef146be00"
        );
        assert_eq!(
            hex(&hmac_sha1(b"Jefe", b"what do ya want for nothing?")),
            "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
        );
        // A key longer than a block is hashed first (test case 6).
        assert_eq!(
            hex(&hmac_sha1(
                &[0xAA; 80],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "aa4ae5e15272d00e95705637ce8a3b55ed402112"
        );
    }

    #[test]
    fn the_least_common_multiple_is_one_for_a_zero_byte() {
        assert_eq!(lcm(0, 7), 1);
        assert_eq!(lcm(7, 0), 1);
        assert_eq!(lcm(4, 6), 12);
        assert_eq!(lcm(255, 254), 64770);
    }

    #[test]
    fn a_signed_database_verifies_and_keeps_its_other_fields() {
        let guid = [0x00, 0x0A, 0x27, 0x00, 0x13, 0x57, 0x9B, 0xDF];
        let mut database: Vec<u8> = (0..0x400u32).map(|i| (i * 7 + 3) as u8).collect();
        let before = database.clone();
        assert!(!verify_database(&database, &guid));
        assert!(sign_database(&mut database, &guid));
        assert!(verify_database(&database, &guid));
        assert_eq!(database[0x30..0x32], [1, 0]);
        // Only the scheme and the signature changed: the database ID and 0x32.. are as they were.
        for (i, (a, b)) in before.iter().zip(&database).enumerate() {
            if !(0x30..0x32).contains(&i) && !SIGNATURE.contains(&i) {
                assert_eq!(a, b, "byte {i:#x}");
            }
        }
        // The zeroed fields are not signed: changing them keeps it valid; any other byte breaks it.
        let mut other = database.clone();
        other[0x18] ^= 0xFF;
        other[0x40] ^= 0xFF;
        assert!(verify_database(&other, &guid));
        let mut broken = database.clone();
        broken[0x200] ^= 1;
        assert!(!verify_database(&broken, &guid));
        // Another GUID, another signature.
        assert!(!verify_database(
            &database,
            &[0x00, 0x0A, 0x27, 0x00, 0x13, 0x57, 0x9B, 0xDE]
        ));
        // Too short to sign.
        assert!(!sign_database(&mut [0u8; 0x60], &guid));
    }
}
