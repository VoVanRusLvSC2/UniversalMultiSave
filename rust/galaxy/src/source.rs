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

/// Return None for an incomplete fragment. Callers must never publish a
/// partially masked buffer as a complete view of a source file.
pub fn mask(source: &str, view: View) -> Option<String> {
    let mut output = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find(['/', '"']) {
        output.push_str(&rest[..start]);
        rest = &rest[start..];
        let block = rest.starts_with("/*");
        let size = if block {
            rest[2..].find("*/")? + 4
        } else if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with('"') {
            string_len(rest, view == View::Declarations)?
        } else {
            output.push('/');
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
    Some(output)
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comment_views_keep_offsets() {
        let text = "/*😀\r\n*/\"//x\" //c\n/";
        assert_eq!(
            mask(text, View::Recovery).unwrap(),
            "   \r\n  \"//x\" //c\n/"
        );
        let clean = mask(text, View::Declarations).unwrap();
        assert_eq!(clean.chars().count(), text.chars().count());
        assert_eq!(clean.trim(), "/");
        assert!(mask("/*oops", View::Recovery).is_none());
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
