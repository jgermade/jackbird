//! What changes between a file's name and its new one, for the rename preview: both names cut into
//! words, runs of spaces and single marks, and the longest run of pieces they share kept; the rest
//! marked, removed on the old name's side and added on the new one's. From
//! `src/helpers/namediff.ts`.

use serde::{Deserialize, Serialize};

/// A piece of a name, changed or kept.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Its text.
    pub text: String,
    /// Removed (the old name) or added (the new one).
    pub changed: bool,
}

/// Both names' pieces.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct NameDiff {
    /// The old name's (`changed`: removed).
    pub before: Vec<Piece>,
    /// The new one's (`changed`: added).
    pub after: Vec<Piece>,
}

#[derive(PartialEq)]
enum Class {
    Word,
    Space,
    Mark,
}

/// A character's class: `\p{L}\p{N}` as Rust's alphanumeric (which adds a few marks, Indic vowel
/// signs among them), JavaScript's `\s` as Rust's whitespace (with U+FEFF, which JavaScript has).
fn class(c: char) -> Class {
    if c.is_alphanumeric() {
        Class::Word
    } else if c.is_whitespace() || c == '\u{feff}' {
        Class::Space
    } else {
        Class::Mark
    }
}

/// Words, runs of spaces, and single marks.
fn tokens(name: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = name.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let kind = class(c);
        let mut end = at + c.len_utf8();
        if kind != Class::Mark {
            while let Some(&(next, d)) = chars.peek() {
                if class(d) != kind {
                    break;
                }
                end = next + d.len_utf8();
                chars.next();
            }
        }
        out.push(&name[start.max(at)..end]);
        start = end;
    }
    out
}

/// Neighbouring pieces of the same kind as one; a space kept between two changes counts as
/// changed, so "Biffy Clyro" reads as one change, not two around a shared space.
fn joined(pieces: Vec<Piece>) -> Vec<Piece> {
    let changed_at = |at: Option<usize>| at.and_then(|at| pieces.get(at)).is_some_and(|piece| piece.changed);
    let marked: Vec<Piece> = pieces
        .iter()
        .enumerate()
        .map(|(at, piece)| {
            let space = !piece.text.is_empty() && piece.text.chars().all(|c| class(c) == Class::Space);
            let between = changed_at(at.checked_sub(1)) && changed_at(Some(at + 1));
            Piece {
                changed: piece.changed || (space && between),
                text: piece.text.clone(),
            }
        })
        .collect();
    let mut out: Vec<Piece> = Vec::new();
    for piece in marked {
        match out.last_mut() {
            Some(last) if last.changed == piece.changed => last.text.push_str(&piece.text),
            _ => out.push(piece),
        }
    }
    out
}

/// The old name's pieces and the new one's.
pub fn name_diff(before: &str, after: &str) -> NameDiff {
    let a = tokens(before);
    let b = tokens(after);
    // The longest common run of tokens, by the usual table (names are short).
    let mut table = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i][j] = if a[i] == b[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let piece = |text: &str, changed| Piece {
        text: text.to_string(),
        changed,
    };
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            left.push(piece(a[i], false));
            right.push(piece(b[j], false));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            left.push(piece(a[i], true));
            i += 1;
        } else {
            right.push(piece(b[j], true));
            j += 1;
        }
    }
    left.extend(a[i..].iter().map(|text| piece(text, true)));
    right.extend(b[j..].iter().map(|text| piece(text, true)));
    NameDiff {
        before: joined(left),
        after: joined(right),
    }
}
