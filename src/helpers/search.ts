/**
 * The words a search's results light: folded as the engine folds them (without capitals, accents,
 * other marks or punctuation). The search itself is the engine's (crates/ui-engine's
 * `domain/search.rs`, `library/find.rs`). See RECORD/2026-11-03.deck-design-system.WIP.md
 * (2026-11-20).
 */

/** `text` folded for comparing: small letters, no accents or marks, words of letters and digits split by one space. */
export function foldText(text: string): string {
  return text
    .normalize("NFKD")
    .replace(/\p{M}+/gu, "")
    .toLowerCase()
    .replace(
      /[ßæœøłđ]/g,
      (letter) =>
        ({ ß: "ss", æ: "ae", œ: "oe", ø: "o", ł: "l", đ: "d" })[letter] ??
        letter,
    )
    .replace(/['’`´]/g, "")
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}

/** The words of a query, folded; none for an empty one. */
export function queryWords(query: string): string[] {
  const folded = foldText(query);
  return folded ? folded.split(" ") : [];
}

/**
 * A query without its filters (`bpm:120-128`, `key:8A`, `genre:house`, `style:"deep house"`: the
 * engine's `domain/filters.rs`), which no text lights.
 */
export function withoutFilters(query: string): string {
  return query.replace(
    /(^|\s)(bpm|tempo|key|genre|style):("[^"]*"?|\S+)/giu,
    "$1",
  );
}

/** A piece of a text, and whether it is where a word of the query is found. */
export type Part = { text: string; hit: boolean };

/** One character folded as `foldText` folds it (a mark gone, a sign a space). */
function foldChar(char: string): string {
  const folded = foldText(char);
  if (folded) return folded;
  return /['’`´]/.test(char) || /^\p{M}+$/u.test(char) ? "" : " ";
}

/**
 * `text` in pieces, those where a word of `query` is found marked (as it is found: without
 * capitals, accents or marks), to light them. Words run together ("acdc" in "AC/DC") are not lit.
 */
export function highlightParts(text: string, query: string): Part[] {
  const words = queryWords(withoutFilters(query));
  if (!text) return [];
  if (words.length === 0) return [{ text, hit: false }];
  // The folded text, each of its letters knowing the character of `text` it comes from.
  let folded = "";
  const from: number[] = [];
  const chars = Array.from(text);
  chars.forEach((char, at) => {
    for (const letter of foldChar(char)) {
      folded += letter;
      from.push(at);
    }
  });
  const lit = new Array<boolean>(chars.length).fill(false);
  for (const word of words) {
    for (
      let at = folded.indexOf(word);
      at >= 0;
      at = folded.indexOf(word, at + 1)
    ) {
      for (let i = at; i < at + word.length; i++) lit[from[i]] = true;
    }
  }
  // What folds to nothing goes with what is round it: a mark with its letter, an apostrophe lit
  // inside a word lit on both sides.
  chars.forEach((char, at) => {
    if (foldChar(char) !== "" || at === 0) return;
    lit[at] = /^\p{M}+$/u.test(char)
      ? lit[at - 1]
      : lit[at - 1] && !!lit[at + 1];
  });
  const parts: Part[] = [];
  chars.forEach((char, at) => {
    const last = parts[parts.length - 1];
    if (last && last.hit === lit[at]) last.text += char;
    else parts.push({ text: char, hit: lit[at] });
  });
  return parts;
}
