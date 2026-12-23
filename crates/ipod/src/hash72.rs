//! `hash72`, the signature the iPod nano 5G checks on its `iTunesCDB`.
//!
//! What libgpod's `src/itdb_hash72.c` describes, its key included; no code is copied from it
//! (`RECORD/2026-11-14.ipod-sync.WIP.md`, 2026-12-23). Checked on the owner's nano 5G: the two
//! `iTunesCDB`s Music signed on it decrypt with [`KEY`] to their own SHA-1s.
//!
//! - **The signature** ([`signature`], 46 bytes at `0x72`): `01 00`, then 12 random bytes in the
//!   clear, then 32 bytes: AES-128 in CBC mode with [`KEY`] of the database's [`digest`] (20
//!   bytes) followed by those 12 random bytes.
//! - **The digest** ([`digest`]): the SHA-1 of the file as it is on the disk (compressed, for an
//!   `iTunesCDB`) with [`ZEROED`] zeroed. The scheme at `0x30` is signed as it is: Music leaves
//!   `1` there on the nano 5G, and its `hash58` field holds a signature no GUID verifies.
//! - **The secret** ([`Secret`]): the key is the same for every nano; what ties a signature to a
//!   device is the CBC IV, and the IV goes with the random bytes it was used with (each database
//!   Music signed on the owner's nano has its own pair, and so does the `HashInfo` libgpod keeps).
//!   The pair is taken from a database Music signed on that nano ([`Secret::from_database`]) and
//!   used again to sign others.
//! - **`Locations.itdb.cbk`** ([`checksum_book`]): as the nano 6G's and 7G's
//!   ([`crate::hashab::checksum_book`]), but for the signature, this one's: the signature of the
//!   SHA-1 of the SHA-1s of every 1 KB block of `Locations.itdb`, that SHA-1, then the blocks'.
//!   Music writes one on the nano 5G too, beside the SQLite library.

use std::ops::Range;

use crate::aes::{Aes128, xor};
use crate::hashab::block_digests;
use crate::sha1::sha1;

/// The scheme `mhbd` names at `0x30` for `hash72`; the nano 5G's Music writes [`crate::hash58`]'s
/// there.
pub const SCHEME: u16 = 2;
/// Where the signature is, in the `mhbd` header.
pub const SIGNATURE: Range<usize> = 0x72..0xA0;
/// The header fields zeroed while the digest is made: the database ID (`0x18`), the `hash58`
/// field (`0x58`) and the signature, as for `hashAB`.
pub const ZEROED: [Range<usize>; 3] = [0x18..0x20, 0x58..0x6C, SIGNATURE];
/// The signature's first two bytes.
pub const HEADER: [u8; 2] = [0x01, 0x00];
/// The AES-128 key, the same for every nano 5G.
pub const KEY: [u8; 16] = [
    0x61, 0x8C, 0xA1, 0x0D, 0xC7, 0xF5, 0x7F, 0xD3, 0xB4, 0x72, 0x3E, 0x08, 0x15, 0x74, 0x63, 0xD7,
];

/// What signs a database for one nano 5G: the random bytes of a signature Music wrote on it, and
/// the IV they were encrypted with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Secret {
    /// The random bytes, in the clear in the signature.
    pub random: [u8; 12],
    /// The CBC IV.
    pub iv: [u8; 16],
}

impl Secret {
    /// The secret of a signature, given the digest it was made of; `None` when the signature
    /// does not start with [`HEADER`] or its second block does not hold the digest's last bytes
    /// and its random ones (so it was not made of this digest).
    pub fn from_signature(digest: &[u8; 20], signature: &[u8; 46]) -> Option<Self> {
        if signature[..2] != HEADER {
            return None;
        }
        let random: [u8; 12] = signature[2..14].try_into().ok()?;
        let first: [u8; 16] = signature[14..30].try_into().ok()?;
        let second: [u8; 16] = signature[30..46].try_into().ok()?;
        let aes = Aes128::new(&KEY);
        let plain = xor(&aes.decrypt(&second), &first);
        if plain[..4] != digest[16..] || plain[4..] != random {
            return None;
        }
        let iv = xor(&aes.decrypt(&first), digest[..16].try_into().ok()?);
        Some(Self { random, iv })
    }

    /// The secret of a database signed with `hash72` (one Music wrote on the nano), or `None`
    /// when it carries no `hash72` signature of its own bytes.
    pub fn from_database(database: &[u8]) -> Option<Self> {
        let signature: [u8; 46] = database.get(SIGNATURE)?.try_into().ok()?;
        Self::from_signature(&digest(database)?, &signature)
    }
}

/// The SHA-1 the signature is made of: of a copy of `database` with [`ZEROED`] zeroed. `None`
/// when it is shorter than its header's signature.
pub fn digest(database: &[u8]) -> Option<[u8; 20]> {
    if database.len() < SIGNATURE.end {
        return None;
    }
    let mut copy = database.to_vec();
    for range in ZEROED {
        copy[range].fill(0);
    }
    Some(sha1(&copy))
}

/// The signature of `digest` with `secret`.
pub fn signature(digest: &[u8; 20], secret: &Secret) -> [u8; 46] {
    let aes = Aes128::new(&KEY);
    let mut plain = [0u8; 32];
    plain[..20].copy_from_slice(digest);
    plain[20..].copy_from_slice(&secret.random);
    let (head, tail) = plain.split_at(16);
    let first = aes.encrypt(&xor(head.try_into().unwrap(), &secret.iv));
    let second = aes.encrypt(&xor(tail.try_into().unwrap(), &first));
    let mut out = [0u8; 46];
    out[..2].copy_from_slice(&HEADER);
    out[2..14].copy_from_slice(&secret.random);
    out[14..30].copy_from_slice(&first);
    out[30..].copy_from_slice(&second);
    out
}

/// Signs `database` in place with `secret`: the signature at `0x72`, the other fields (the scheme
/// at `0x30` among them) left as they are. False (and nothing changed) when it is too short.
pub fn sign_database(database: &mut [u8], secret: &Secret) -> bool {
    let Some(digest) = digest(database) else {
        return false;
    };
    database[SIGNATURE].copy_from_slice(&signature(&digest, secret));
    true
}

/// Whether `database` carries the signature `secret` makes of it.
pub fn verify_database(database: &[u8], secret: &Secret) -> bool {
    digest(database).is_some_and(|d| database[SIGNATURE] == signature(&d, secret))
}

/// `Locations.itdb.cbk` for `locations`, signed with `secret`.
pub fn checksum_book(locations: &[u8], secret: &Secret) -> Vec<u8> {
    let blocks = block_digests(locations);
    let digest = sha1(&blocks);
    let mut out = signature(&digest, secret).to_vec();
    out.extend_from_slice(&digest);
    out.extend(blocks);
    out
}

/// Whether `book` is a `Locations.itdb.cbk` for `locations` signed with `secret`.
pub fn verify_checksum_book(book: &[u8], locations: &[u8], secret: &Secret) -> bool {
    book == checksum_book(locations, secret)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes<const N: usize>(hex: &str) -> [u8; N] {
        std::array::from_fn(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
    }

    /// The two `iTunesCDB`s Music signed on the owner's nano 5G (2026-12-23): each one's digest,
    /// its signature, and the IV that signature was made with. The databases themselves are the
    /// owner's library and are not kept.
    const MUSIC: [(&str, &str, &str); 2] = [
        (
            "bb2db5f5e29656d49bca2c352a3d3386e3eac822",
            "010052e9db624e37b2521aa7ea7f668d8a01e9c918e1264d41d3f6a68b0bcc335aa602294aa64c815bbbec4dce32",
            "cb38815a0cb6d4370a8c3fc054409d11",
        ),
        (
            "3d5c2d9f0a1a0661964700ff86a5c5fc81438c94",
            "0100c1c74bb664b206ec1a5d8abbd4a3e0ae6808fa81a78fa7cae2d47d4c67b9a6f1e51a81600c90721fa85efd96",
            "41ccf4d32b8e6d64ffbd71462d1a8ac5",
        ),
    ];

    #[test]
    fn musics_signatures_are_made_again_byte_for_byte() {
        for (digest, signature, iv) in MUSIC {
            let digest: [u8; 20] = bytes(digest);
            let signature: [u8; 46] = bytes(signature);
            let secret = Secret::from_signature(&digest, &signature).expect("Music's signature reads");
            assert_eq!(secret.iv, bytes::<16>(iv));
            assert_eq!(secret.random, signature[2..14]);
            assert_eq!(super::signature(&digest, &secret), signature);
        }
    }

    #[test]
    fn a_signature_of_another_digest_is_refused() {
        let (digest, signature, _) = MUSIC[0];
        let mut digest: [u8; 20] = bytes(digest);
        let signature: [u8; 46] = bytes(signature);
        // A byte the second block holds: refused.
        digest[19] ^= 1;
        assert_eq!(Secret::from_signature(&digest, &signature), None);
        // Another header: refused.
        digest[19] ^= 1;
        let mut other = signature;
        other[0] = 2;
        assert_eq!(Secret::from_signature(&digest, &other), None);
    }

    #[test]
    fn a_signed_database_verifies_and_keeps_its_other_fields() {
        let (digest, signature, _) = MUSIC[0];
        let secret = Secret::from_signature(&bytes(digest), &bytes(signature)).unwrap();
        let mut database: Vec<u8> = (0..0x400u32).map(|i| (i * 7 + 3) as u8).collect();
        let before = database.clone();
        assert!(!verify_database(&database, &secret));
        assert_eq!(Secret::from_database(&database), None);
        assert!(sign_database(&mut database, &secret));
        assert!(verify_database(&database, &secret));
        assert_eq!(Secret::from_database(&database), Some(secret));
        // Only the signature changed: the scheme at 0x30 is as it was.
        for (i, (a, b)) in before.iter().zip(&database).enumerate() {
            if !SIGNATURE.contains(&i) {
                assert_eq!(a, b, "byte {i:#x}");
            }
        }
        // The zeroed fields are not signed; any other byte breaks it.
        let mut other = database.clone();
        other[0x18] ^= 0xFF;
        other[0x60] ^= 0xFF;
        assert!(verify_database(&other, &secret));
        let mut broken = database.clone();
        broken[0x30] ^= 1;
        assert!(!verify_database(&broken, &secret));
        assert_eq!(Secret::from_database(&broken), None);
        // Too short to sign.
        assert!(!sign_database(&mut [0u8; 0x90], &secret));
    }

    #[test]
    fn musics_checksum_book_signature_reads_with_the_same_key() {
        // The owner's nano's `Locations.itdb.cbk` (2026-12-23): the SHA-1 it signs, and its
        // signature.
        let digest: [u8; 20] = bytes("7b75c2b287f2e10327289e1ade18dafc046ac063");
        let signature: [u8; 46] =
            bytes("0100bf61959156c9ab23611d6b2af6758324174dc21c5c9e8c83b30fdca347d140ff44faf1f6a0d26447307eb052");
        let secret = Secret::from_signature(&digest, &signature).expect("Music's signature reads");
        assert_eq!(super::signature(&digest, &secret), signature);
    }

    #[test]
    fn a_checksum_book_is_the_signature_the_digest_and_the_blocks() {
        let (digest, signature, _) = MUSIC[0];
        let secret = Secret::from_signature(&bytes(digest), &bytes(signature)).unwrap();
        let locations: Vec<u8> = (0..2500u32).map(|i| (i * 13) as u8).collect();
        let book = checksum_book(&locations, &secret);
        assert_eq!(book.len(), 46 + 20 + 3 * 20);
        let blocks = &book[66..];
        assert_eq!(blocks[..20], sha1(&locations[..1024]));
        assert_eq!(blocks[40..], sha1(&locations[2048..]));
        let master: [u8; 20] = sha1(blocks);
        assert_eq!(book[46..66], master);
        assert_eq!(
            Secret::from_signature(&master, book[..46].try_into().unwrap()),
            Some(secret)
        );
        assert!(verify_checksum_book(&book, &locations, &secret));
        let mut changed = locations.clone();
        changed[2000] ^= 1;
        assert!(!verify_checksum_book(&book, &changed, &secret));
    }
}
