//! Text sorted as the interface sorts it (`src/helpers/compare.ts`: `Intl.Collator(locale)`), by
//! CLDR's collation on every platform (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P1): ICU4X's
//! natively (feature `icu`), the page's own `Intl.Collator` in the browser (`crates/ui-engine-wasm`
//! brings it). Both follow CLDR, so a list sorts the same everywhere, and as it does today.

use std::cmp::Ordering;

/// Compares texts as a language sorts them.
pub trait Collator: Send {
    /// `left` against `right` in `locale` ("en", "es"; another falls back to CLDR's root order).
    fn compare(&self, left: &str, right: &str, locale: &str) -> Ordering;
}

/// CLDR's collation from ICU4X's built-in data: English's (CLDR's root) and Spanish's.
#[cfg(feature = "icu")]
pub struct Icu {
    en: icu_collator::CollatorBorrowed<'static>,
    es: icu_collator::CollatorBorrowed<'static>,
}

#[cfg(feature = "icu")]
impl Icu {
    /// The collators, made once.
    pub fn new() -> Self {
        use icu_collator::{Collator as IcuCollator, options::CollatorOptions};
        use icu_locale_core::locale;
        // ICU4X's data is built in: making a collator for a locale it has cannot fail.
        let make = |locale: icu_locale_core::Locale| {
            IcuCollator::try_new(locale.into(), CollatorOptions::default()).expect("ICU4X's built-in collation data")
        };
        Icu {
            en: make(locale!("en")),
            es: make(locale!("es")),
        }
    }
}

#[cfg(feature = "icu")]
impl Default for Icu {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "icu")]
impl Collator for Icu {
    fn compare(&self, left: &str, right: &str, locale: &str) -> Ordering {
        match locale {
            "es" => self.es.compare(left, right),
            _ => self.en.compare(left, right),
        }
    }
}

#[cfg(all(test, feature = "icu"))]
mod tests {
    use super::{Collator, Icu};
    use std::cmp::Ordering::*;

    fn es(left: &str, right: &str) -> std::cmp::Ordering {
        Icu::new().compare(left, right, "es")
    }

    #[test]
    fn case_and_accents_come_after_the_letters() {
        assert_eq!(es("abba", "Beatles"), Less);
        assert_eq!(es("Álbum", "album b"), Less);
        assert_eq!(es("éxito", "Exodo"), Less);
        // Same letters: the accent decides, then the case (lower first).
        assert_eq!(es("Éxodo", "exodo"), Greater);
        assert_eq!(es("a", "A"), Less);
        assert_eq!(es("same", "same"), Equal);
    }

    #[test]
    fn enye_is_a_letter_in_spanish_alone() {
        assert_eq!(es("nz", "ña"), Less);
        assert_eq!(es("ña", "o"), Less);
        // In English, ñ is an n with a tilde.
        assert_eq!(Icu::new().compare("ña", "nz", "en"), Less);
    }

    #[test]
    fn numbers_and_punctuation_as_cldr_has_them() {
        assert_eq!(es("10 Track", "2 Track"), Less);
        assert_eq!(es("_Intro", "Abba"), Less);
        assert_eq!(es("Abba", "abba/x"), Less);
    }
}
