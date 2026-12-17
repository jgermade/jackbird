//! jackbird's naming patterns, the Rename tab's and the library's convention (the owner,
//! 2026-12-17: `%album_artist | artist%/%year% - %album%/(%disc%-)%track% - %title%`):
//!
//! - `%word%`: a field's value.
//! - `%a | b | c%`: the first of them with a value.
//! - `( … )`: a group, left out whole when a field in it has no value; its parentheses are not
//!   written. Parentheses with no field in them, or a field alone, are text, parentheses and all
//!   ("(Live)", "(%year%)").
//! - `\(`, `\)`, `\%`, `\\`: the character itself.
//!
//! What a field's value is belongs to the caller: `Some("")` is a known field with nothing in
//! it, `None` a word it does not know (written back as typed, outside a group). With
//! [`fill_values`] a value can be [`Value::Presumed`]: written where it stands alone, and as none
//! in a group (a disc number nothing tells: "[%disc%]" gives "[1]", "(%disc%-)" nothing).

/// A field's value, for [`fill_values`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// What the field holds (empty: nothing).
    Known(String),
    /// What it is taken to be when nothing tells it.
    Presumed(String),
}

/// A piece of a pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    /// Text, as it is.
    Text(String),
    /// A field, or several to choose from: their names as typed (trimmed).
    Field(Vec<String>),
    /// A group, left out when a field in it has no value.
    Group(Vec<Node>),
}

/// A pattern in pieces.
pub fn parse(pattern: &str) -> Vec<Node> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut at = 0;
    parse_until(&chars, &mut at, false)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// A field at `at` (on its opening `%`): its words and where it ends, if it is one.
fn field_at(chars: &[char], at: usize) -> Option<(Vec<String>, usize)> {
    let close = (at + 1..chars.len()).find(|&end| chars[end] == '%')?;
    let inside: String = chars[at + 1..close].iter().collect();
    let words: Vec<String> = inside.split('|').map(|word| word.trim().to_owned()).collect();
    let fine = !words.is_empty() && words.iter().all(|word| !word.is_empty() && word.chars().all(is_word));
    fine.then_some((words, close + 1))
}

fn push_text(out: &mut Vec<Node>, c: char) {
    match out.last_mut() {
        Some(Node::Text(text)) => text.push(c),
        _ => out.push(Node::Text(c.to_string())),
    }
}

fn parse_until(chars: &[char], at: &mut usize, in_group: bool) -> Vec<Node> {
    let mut out = Vec::new();
    while *at < chars.len() {
        let c = chars[*at];
        match c {
            '\\' if *at + 1 < chars.len() => {
                push_text(&mut out, chars[*at + 1]);
                *at += 2;
            }
            '%' => match field_at(chars, *at) {
                Some((words, end)) => {
                    out.push(Node::Field(words));
                    *at = end;
                }
                None => {
                    push_text(&mut out, c);
                    *at += 1;
                }
            },
            '(' => {
                *at += 1;
                let inner = parse_until(chars, at, true);
                let closed = *at <= chars.len() && chars.get(*at - 1) == Some(&')');
                // A field alone in parentheses is text around it ("(%year%)"): as a group it would
                // be the field itself.
                let lone = matches!(inner.as_slice(), [Node::Field(_)]);
                if closed && has_field(&inner) && !lone {
                    out.push(Node::Group(inner));
                } else {
                    // Text: "(", what is in it, and ")" when it closed.
                    push_text(&mut out, '(');
                    for node in inner {
                        match node {
                            Node::Text(text) => text.chars().for_each(|c| push_text(&mut out, c)),
                            other => out.push(other),
                        }
                    }
                    if closed {
                        push_text(&mut out, ')');
                    }
                }
            }
            ')' if in_group => {
                *at += 1;
                return out;
            }
            _ => {
                push_text(&mut out, c);
                *at += 1;
            }
        }
    }
    out
}

fn has_field(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Field(_) => true,
        Node::Group(inner) => has_field(inner),
        Node::Text(_) => false,
    })
}

/// A field's value: the first of its words with one (a presumed one only `alone`, out of a
/// group); `Err(true)` when some word is known but none has a value, `Err(false)` when it knows
/// none of them.
fn value_of(words: &[String], value: &mut impl FnMut(&str) -> Option<Value>, alone: bool) -> Result<String, bool> {
    let mut known = false;
    let mut presumed = None;
    for word in words {
        match value(word) {
            Some(Value::Known(found)) if !found.is_empty() => return Ok(found),
            Some(Value::Presumed(found)) if !found.is_empty() => {
                known = true;
                presumed.get_or_insert(found);
            }
            Some(_) => known = true,
            None => {}
        }
    }
    match presumed {
        Some(found) if alone => Ok(found),
        _ => Err(known),
    }
}

/// The pattern filled in by `value` (see the module's text).
pub fn fill(pattern: &str, mut value: impl FnMut(&str) -> Option<String>) -> String {
    fill_values(pattern, |word| value(word).map(Value::Known))
}

/// The pattern filled in by `value`, whose values may be presumed (see the module's text).
pub fn fill_values(pattern: &str, mut value: impl FnMut(&str) -> Option<Value>) -> String {
    let mut out = String::new();
    fill_nodes(&parse(pattern), &mut value, &mut out);
    out
}

fn fill_nodes(nodes: &[Node], value: &mut impl FnMut(&str) -> Option<Value>, out: &mut String) {
    for node in nodes {
        match node {
            Node::Text(text) => out.push_str(text),
            Node::Field(words) => match value_of(words, value, true) {
                Ok(found) => out.push_str(&found),
                Err(true) => {}
                Err(false) => {
                    out.push('%');
                    out.push_str(&words.join(" | "));
                    out.push('%');
                }
            },
            Node::Group(inner) => {
                if let Some(filled) = fill_group(inner, value) {
                    out.push_str(&filled);
                }
            }
        }
    }
}

/// A group filled in; none when a field in it has no value.
fn fill_group(nodes: &[Node], value: &mut impl FnMut(&str) -> Option<Value>) -> Option<String> {
    let mut out = String::new();
    for node in nodes {
        match node {
            Node::Text(text) => out.push_str(text),
            Node::Field(words) => out.push_str(&value_of(words, value, false).ok()?),
            Node::Group(inner) => out.push_str(&fill_group(inner, value).unwrap_or_default()),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(word: &str) -> Option<String> {
        Some(
            match word {
                "artist" => "Ana",
                "album_artist" | "disc" | "year" => "",
                "album" => "Road",
                "track" => "03",
                "title" => "Night",
                _ => return None,
            }
            .into(),
        )
    }

    #[test]
    fn the_owners_convention() {
        let pattern = "%album_artist | artist%/(%year% - )%album%/(%disc%-)%track% - %title%";
        assert_eq!(fill(pattern, tags), "Ana/Road/03 - Night");
        let more = |word: &str| match word {
            "album_artist" => Some("Various".into()),
            "year" => Some("1999".into()),
            "disc" => Some("2".into()),
            other => tags(other),
        };
        assert_eq!(fill(pattern, more), "Various/1999 - Road/2-03 - Night");
    }

    #[test]
    fn text_parentheses_and_unknown_words_stay() {
        assert_eq!(fill("%title% (Live)", tags), "Night (Live)");
        assert_eq!(fill("%title% \\(%year%\\)", tags), "Night ()");
        assert_eq!(fill("%album% (%title%)", tags), "Road (Night)");
        assert_eq!(fill("%nothing% - %title%", tags), "%nothing% - Night");
        assert_eq!(fill("100% %title%", tags), "100% Night");
        assert_eq!(fill("(%artist% - )%title%", tags), "Ana - Night");
        assert_eq!(fill("((%year%) %artist%)", tags), "");
        assert_eq!(fill("((%year% - )%artist%)", tags), "Ana");
        assert_eq!(fill("(unclosed %title%", tags), "(unclosed Night");
    }

    #[test]
    fn a_presumed_value_stands_alone_not_in_a_group() {
        let value = |word: &str| match word {
            "disc" => Some(Value::Presumed("1".into())),
            other => tags(other).map(Value::Known),
        };
        assert_eq!(fill_values("[%disc%] %title%", value), "[1] Night");
        assert_eq!(fill_values("(%disc%-)%track%", value), "03");
    }

    #[test]
    fn pieces() {
        assert_eq!(
            parse("(%disc%-)%a | b%"),
            vec![
                Node::Group(vec![Node::Field(vec!["disc".into()]), Node::Text("-".into())]),
                Node::Field(vec!["a".into(), "b".into()])
            ]
        );
    }
}
