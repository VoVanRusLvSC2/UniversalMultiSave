//! Streaming Galaxy lexer. Offsets exposed to the compiler count Unicode
//! scalars, while slices into the source use byte positions.
#[macro_use]
mod templates;
pub mod audit;
pub mod calls;
pub mod clicks;
pub mod codecs;
pub mod consequences;
pub mod declarations;
pub mod delimiters;
pub mod effects;
pub mod events;
pub mod field_schema;
pub mod fragment;
pub mod frames;
pub mod handles;
pub mod inline;
pub mod integer;
pub mod inventory;
pub mod keys;
pub mod layout;
pub mod libraries;
pub mod linker;
pub mod liveness;
pub mod markers;
pub mod observers;
pub mod ownership;
mod packed;
pub mod positions;
pub mod presentation;
pub mod recovery;
pub mod schedule;
pub mod schema;
pub mod source;
pub mod statements;
pub mod storage;
pub mod transfer;
pub mod triggers;
pub mod vision;
pub mod widgets;
use std::fmt;
use unicode_general_category::{get_general_category, GeneralCategory::*};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Name,
    Number,
    String,
    Operator,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Number => "number",
            Self::String => "string",
            Self::Operator => "operator",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub start: usize,
    pub end: usize,
    pub line: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Unterminated(pub usize);

impl fmt::Display for Unterminated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Unterminated literal or comment on line {}", self.0)
    }
}

fn decimal(ch: char) -> bool {
    ch.is_ascii_digit() || (!ch.is_ascii() && get_general_category(ch) == DecimalNumber)
}

fn word(ch: char) -> bool {
    ch == '_'
        || ch.is_ascii_alphanumeric()
        || (!ch.is_ascii()
            && matches!(
                get_general_category(ch),
                UppercaseLetter
                    | LowercaseLetter
                    | TitlecaseLetter
                    | ModifierLetter
                    | OtherLetter
                    | DecimalNumber
                    | LetterNumber
                    | OtherNumber
            ))
}

#[derive(Default)]
pub struct Cursor {
    byte: usize,
    offset: usize,
    newlines: usize,
    failed: bool,
}

impl Cursor {
    fn advance(&mut self, text: &str) {
        self.byte += text.len();
        self.offset += text.chars().count();
        self.newlines += text.as_bytes().iter().filter(|&&b| b == b'\n').count();
    }

    /// Keep a cursor bound to one immutable source. Do not validate the suffix
    /// until requested: symbol queries may stop at the first declaration.
    pub fn next_token<'a>(&mut self, source: &'a str) -> Result<Option<Token<'a>>, Unterminated> {
        while !self.failed && self.byte < source.len() {
            let tail = &source[self.byte..];
            let line = self.newlines + 1;
            let first = tail.chars().next().unwrap();
            let skip = if tail.starts_with("//") {
                tail.find('\n').unwrap_or(tail.len())
            } else if let Some(after) = tail.strip_prefix("/*") {
                match after.find("*/") {
                    Some(end) => end + 4,
                    None => {
                        self.failed = true;
                        return Err(Unterminated(line));
                    }
                }
            } else if first.is_whitespace() || ('\x1c'..='\x1f').contains(&first) {
                tail.find(|c: char| !c.is_whitespace() && !('\x1c'..='\x1f').contains(&c))
                    .unwrap_or(tail.len())
            } else {
                0
            };
            if skip > 0 {
                self.advance(&tail[..skip]);
                continue;
            }

            let (kind, size) = if first == '"' {
                let Some(size) = source::string_len(tail, false) else {
                    self.failed = true;
                    return Err(Unterminated(line));
                };
                (Kind::String, size)
            } else if first.is_ascii_alphabetic() || first == '_' {
                (Kind::Name, tail.find(|c| !word(c)).unwrap_or(tail.len()))
            } else if decimal(first) {
                let mut end = tail.find(|c| !decimal(c)).unwrap_or(tail.len());
                if tail.as_bytes().get(end) == Some(&b'.') {
                    end += 1;
                    end += tail[end..]
                        .find(|c| !decimal(c))
                        .unwrap_or(tail.len() - end);
                }
                (Kind::Number, end)
            } else {
                let pair = matches!(
                    tail.as_bytes().get(..2),
                    Some(b"==" | b"!=" | b">=" | b"<=" | b"&&" | b"||")
                );
                (Kind::Operator, if pair { 2 } else { first.len_utf8() })
            };
            let text = &tail[..size];
            let start = self.offset;
            self.advance(text);
            return Ok(Some(Token {
                kind,
                text,
                start,
                end: self.offset,
                line,
            }));
        }
        Ok(None)
    }
}

pub fn tokens(source: &str) -> impl Iterator<Item = Result<Token<'_>, Unterminated>> {
    let mut cursor = Cursor::default();
    std::iter::from_fn(move || cursor.next_token(source).transpose())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_trivia_and_quotes() {
        let src = "/*界\n*/xЖ_2 != \"//x\\\"😀\"\r\n// ({\n75.";
        let ts = tokens(src).collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(
            ts.iter().map(|t| t.text).collect::<Vec<_>>(),
            ["xЖ_2", "!=", "\"//x\\\"😀\"", "75."]
        );
        assert_eq!((ts[0].start, ts[0].line, ts[3].line), (6, 2, 4));
        for t in ts {
            assert_eq!(
                src.chars()
                    .skip(t.start)
                    .take(t.end - t.start)
                    .collect::<String>(),
                t.text
            );
        }
    }
    #[test]
    fn malformed_suffix_is_lazy() {
        for suffix in ["/*/", "\"abc", "\"\\\n\""] {
            let source = format!("x\n{suffix}");
            let mut it = tokens(&source);
            assert_eq!(it.next().unwrap().unwrap().text, "x");
            assert_eq!(it.next(), Some(Err(Unterminated(2))));
            assert!(it.next().is_none());
        }
    }
    #[test]
    fn operator_boundaries() {
        let text = "a==3.14&&b<=2.||!c;>=++ != 1.2.3";
        let result = tokens(text).map(|t| t.unwrap().text).collect::<Vec<_>>();
        assert_eq!(
            result,
            [
                "a", "==", "3.14", "&&", "b", "<=", "2.", "||", "!", "c", ";", ">=", "+", "+",
                "!=", "1.2", ".", "3"
            ]
        );
    }
}
