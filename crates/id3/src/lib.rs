//! ID3v2 tags (v2.2, v2.3 and v2.4) as frames, kept byte for byte.
//!
//! A tag is read into its frames as they are stored (`id`, `flags`, `body`),
//! without parsing what is in them, and written back from frames, so a frame
//! nobody edits goes back exactly as it came. The codecs of the frames that
//! are edited (text frames, pictures) are separate and decode leniently: a
//! broken string reads as well as it can instead of failing.
//!
//! Written from the specifications (id3.org's informal standards for
//! ID3v2.2, v2.3 and v2.4). No I/O, no dependencies. See
//! `RECORD/2026-08-11.musikmatch-rust-migration.WIP.md` (21:45 to 22:20).

mod comment;
mod error;
mod genre;
mod picture;
mod sync;
mod tag;
mod text;
mod user;

pub use comment::{Comment, decode_comment, encode_comment};
pub use error::Error;
pub use genre::{genre_name, genres};
pub use picture::{Picture, decode_picture, encode_picture};
pub use sync::{resynchronise, unsynchronise};
pub use tag::{Frame, Tag, Version, read, tag_len, write};
pub use text::{decode_text, encode_text, encode_texts};
pub use user::{FileId, UserText, decode_file_id, decode_user_text, encode_file_id, encode_user_text};

#[cfg(test)]
mod tests;
