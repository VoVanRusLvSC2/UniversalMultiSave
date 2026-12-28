//! Delimiter matching works on a token stream so comments and strings are opaque.
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum DelimiterError {
    Unexpected(String, usize),
    Unclosed(usize),
}
impl fmt::Display for DelimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unexpected(s, line) => write!(f, "Unexpected {s} on line {line}"),
            Self::Unclosed(line) => write!(f, "Unclosed block on line {line}"),
        }
    }
}

#[derive(Default)]
pub struct Delimiters {
    stack: Vec<(u8, usize, usize)>,
}
impl Delimiters {
    pub fn push(
        &mut self,
        text: &str,
        line: usize,
        index: usize,
    ) -> Result<Option<usize>, DelimiterError> {
        let expected = match text {
            "(" => b')',
            "[" => b']',
            "{" => b'}',
            ")" | "]" | "}" => {
                if let Some((closing, open, _)) = self.stack.pop() {
                    if closing == text.as_bytes()[0] {
                        return Ok(Some(open));
                    }
                }
                return Err(DelimiterError::Unexpected(text.to_owned(), line));
            }
            _ => return Ok(None),
        };
        self.stack.push((expected, index, line));
        Ok(None)
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn finish(self) -> Result<(), DelimiterError> {
        if let Some((_, _, line)) = self.stack.last() {
            return Err(DelimiterError::Unclosed(*line));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pairs(source: &str) -> Result<Vec<(usize, usize)>, DelimiterError> {
        let mut matcher = Delimiters::default();
        let mut pairs = Vec::new();
        for (i, t) in crate::tokens(source).enumerate() {
            let t = t.unwrap();
            if let Some(open) = matcher.push(t.text, t.line, i)? {
                pairs.push((i, open));
            }
        }
        matcher.finish()?;
        Ok(pairs)
    }
    #[test]
    fn pairs_in_closing_order() {
        assert_eq!(
            pairs(r#"{ f( "]", a[0] /* ) */ ); }"#).unwrap(),
            vec![(8, 6), (9, 2), (11, 0)]
        );
        assert_eq!(
            pairs("a(\n ]"),
            Err(DelimiterError::Unexpected("]".into(), 2))
        );
        assert_eq!(pairs("{\n a(\n ["), Err(DelimiterError::Unclosed(3)));
    }
}
