//! Text sorted as the interface sorts it (`src/helpers/compare.ts`, `Intl.Collator("es")`), near
//! enough for P0: case and accents folded first, `ñ` after `n`, then the text as it is to break
//! ties. P1 decides between this fold and a real collator (RECORD/2026-12-03.
//! jackbird-rust-ui-engine.WIP.md, 23:30, "Sorting text").

use std::cmp::Ordering;

/// The letter a character sorts as, and whether it sorts after that letter (`ñ`, `ç`).
fn fold(c: char) -> (char, bool) {
    match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => ('a', false),
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => ('e', false),
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => ('i', false),
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => ('o', false),
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => ('u', false),
        'ñ' | 'Ñ' => ('n', true),
        'ç' | 'Ç' => ('c', false),
        _ => (c.to_lowercase().next().unwrap_or(c), false),
    }
}

/// Compares two texts as the interface's lists sort them.
pub fn compare(left: &str, right: &str) -> Ordering {
    let folded = left.chars().map(fold).cmp(right.chars().map(fold));
    folded.then_with(|| left.cmp(right))
}

#[cfg(test)]
mod tests {
    use super::compare;
    use std::cmp::Ordering::*;

    #[test]
    fn case_and_accents_are_folded() {
        assert_eq!(compare("abba", "Beatles"), Less);
        assert_eq!(compare("Álbum", "album b"), Less);
        assert_eq!(compare("éxito", "Exodo"), Less);
        assert_eq!(compare("Éxodo", "exodo"), Greater);
    }

    #[test]
    fn enye_sorts_after_n() {
        assert_eq!(compare("nz", "ña"), Less);
        assert_eq!(compare("ña", "o"), Less);
    }

    #[test]
    fn ties_break_on_the_text() {
        assert_eq!(compare("a", "A"), Greater);
        assert_eq!(compare("same", "same"), Equal);
    }
}
