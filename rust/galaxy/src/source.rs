//! Source views consumed by the declaration and Recovery AST front ends.
//! Byte positions remain private: the host indexes by Unicode scalar offsets.
use crate::{Cursor, Unterminated};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Declarations,
    Recovery,
}

/// Find the closing quote, accounting for escaped delimiters. An escaped
/// newline is invalid for the Galaxy lexer but valid in a raw editor fragment.
pub(crate) fn string_len(s: &str, allow_continuation: bool) -> Option<usize> {
    let mut chars = s.char_indices().skip(1);
    while let Some((pos, ch)) = chars.next() {
        match ch {
            '"' => return Some(pos + 1),
            '\\' => {
                if chars.next()?.1 == '\n' && !allow_continuation {
                    return None;
                }
            }
            _ => (),
        }
    }
    None
}

/// Recovery also accepts isolated editor fragments. Mask only complete
/// comments and literals. Leave unmatched delimiters visible to diagnostics.
/// Full-file compilation still uses the strict token cursor.
pub fn mask(source: &str, view: View) -> String {
    let mut output = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find(['/', '"']) {
        output.push_str(&rest[..start]);
        rest = &rest[start..];
        let block = rest.starts_with("/*");
        let size = if block {
            rest[2..].find("*/").map(|end| end + 4)
        } else if rest.starts_with("//") {
            Some(rest.find('\n').unwrap_or(rest.len()))
        } else if rest.starts_with('"') {
            string_len(rest, view == View::Declarations)
        } else {
            None
        };
        let Some(size) = size else {
            output.push(rest.as_bytes()[0] as char);
            rest = &rest[1..];
            continue;
        };
        let (part, tail) = rest.split_at(size);
        if block || view == View::Declarations {
            output.extend(part.chars().map(|c| {
                if c == '\n' || (c == '\r' && view == View::Recovery) {
                    c
                } else {
                    ' '
                }
            }));
        } else {
            output.push_str(part);
        }
        rest = tail;
    }
    output.push_str(rest);
    output
}

/// Keep the closing semicolon with the struct. Functions may end a chunk
/// immediately, but never split at a semicolon inside a loop or function.
pub fn chunk_ranges(
    source: &str,
    limit: usize,
) -> Result<Vec<(usize, usize, usize)>, Unterminated> {
    let mut cursor = Cursor::default();
    let mut ranges = Vec::new();
    let (mut depth, mut previous_paren, mut function) = (0i64, false, false);
    let (mut start, mut line) = (0, 0);
    while let Some(token) = cursor.next_token(source)? {
        match token.text {
            "{" => {
                if depth == 0 {
                    function = previous_paren;
                }
                depth += 1;
            }
            "}" => depth -= 1,
            _ => (),
        }
        if depth == 0
            && (token.text == ";" || (token.text == "}" && function))
            && token.end - start >= limit
        {
            ranges.push((line, start, token.end));
            line = cursor.newlines;
            start = token.end;
        }
        previous_paren = token.text == ")";
    }
    if start < cursor.offset {
        ranges.push((line, start, cursor.offset));
    }
    Ok(ranges)
}

/// A malformed tail must reach Recovery as a whole. Never accept a prefix
/// while silently dropping the suffix that failed lexical validation.
pub fn chunks(source: &str) -> Vec<(usize, &str)> {
    let limit = 400_000;
    if source.len() <= limit {
        return vec![(0, source)];
    }
    let Ok(ranges) = chunk_ranges(source, limit) else {
        return vec![(0, source)];
    };
    let mut tail = source;
    let mut result = Vec::with_capacity(ranges.len());
    for (line, start, end) in ranges {
        let byte = tail
            .char_indices()
            .nth(end - start)
            .map_or(tail.len(), |(i, _)| i);
        let (part, rest) = tail.split_at(byte);
        result.push((line, part));
        tail = rest;
    }
    result
}

/// A Galaxy token offset counts Unicode scalars. Avoid a full index for
/// ASCII workers and avoid quadratic slicing of localized scripts.
pub(crate) struct ScalarText<'a>(&'a str, Vec<usize>);
impl<'a> ScalarText<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        let offsets = if source.is_ascii() {
            vec![]
        } else {
            source
                .char_indices()
                .map(|(i, _)| i)
                .chain([source.len()])
                .collect()
        };
        Self(source, offsets)
    }
    pub(crate) fn byte(&self, i: usize) -> usize {
        if self.1.is_empty() {
            i
        } else {
            self.1[i]
        }
    }
    pub(crate) fn slice(&self, a: usize, b: usize) -> &'a str {
        &self.0[self.byte(a)..self.byte(b)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comment_views_keep_offsets() {
        let text = "/*😀\r\n*/\"//x\" //c\n/";
        assert_eq!(mask(text, View::Recovery), "   \r\n  \"//x\" //c\n/");
        let clean = mask(text, View::Declarations);
        assert_eq!(clean.chars().count(), text.chars().count());
        assert_eq!(clean.trim(), "/");
        assert_eq!(mask("/*oops", View::Recovery), "/*oops");
    }
    #[test]
    fn never_split_struct_or_function() {
        let chunks = [
            "struct B { int i; };",
            "\nvoid F(){ G(\"😀;\"); }",
            "\n/*;*/ int x;",
            "\n",
        ];
        let source = chunks.concat();
        let indices = chunk_ranges(&source, 1).unwrap();
        let mut line = 0;
        assert_eq!(indices.len(), chunks.len());
        for ((n, start, end), expected) in indices.into_iter().zip(chunks) {
            assert_eq!(line, n);
            let actual = source
                .chars()
                .skip(start)
                .take(end - start)
                .collect::<String>();
            assert_eq!(actual, expected);
            line += expected.matches('\n').count();
        }
    }
}
