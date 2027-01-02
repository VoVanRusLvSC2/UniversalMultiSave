//! Source-preserving Galaxy call syntax, including declarations and nested calls.
//! Semantic analysis classifies the sites later. Offsets are Unicode scalars.
use crate::{delimiters::Delimiters, tokens, Kind, Token};

#[derive(Debug, PartialEq, Eq)]
pub struct Call<'s> {
    pub name: &'s str,
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub index: usize,
    pub after: usize,
    pub spans: Vec<(usize, usize)>,
}

/// Parse all tokens before producing the first site. A bad suffix must never
/// leave the rewriter with a valid-looking partial index.
pub struct Syntax<'s> {
    pub items: Vec<Token<'s>>,
    pub(crate) closes: Vec<usize>,
}

impl<'s> Syntax<'s> {
    pub fn parse(source: &'s str) -> Result<Self, String> {
        Self::parse_context(source, false)
    }

    /// The GUI editor can split a block across adjacent Custom Script
    /// nodes. Only outer braces may be incomplete, never an expression.
    pub(crate) fn fragment(source: &'s str) -> Result<Self, String> {
        Self::parse_context(source, true)
    }

    fn parse_context(source: &'s str, fragment: bool) -> Result<Self, String> {
        let items = tokens(source)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut closes = vec![0; items.len()];
        let mut stack = Delimiters::default();
        for (i, t) in items.iter().enumerate() {
            if fragment && stack.is_empty() && matches!(t.text, "{" | "}") {
                continue;
            }
            if let Some(open) = stack.push(t.text, t.line, i).map_err(|e| e.to_string())? {
                closes[open] = i;
                closes[i] = open;
            }
        }
        stack.finish().map_err(|e| e.to_string())?;
        Ok(Self { items, closes })
    }

    /// Return the matching close only for a complete opening delimiter.
    pub fn closing_token(&self, open: usize) -> Option<usize> {
        self.closes.get(open).copied().filter(|&close| close > open)
    }

    /// A Recovery statement can extend into trailing comment trivia. Confirm
    /// both ends against the original tokens before splicing either document.
    pub fn statement_end(&self, start: usize, end: usize, name: &str) -> Result<usize, String> {
        let mismatch = || format!("Recovery statement mismatch for {name} at {start}");
        let i = self
            .items
            .binary_search_by_key(&start, |t| t.start)
            .map_err(|_| mismatch())?;
        if self.items[i].text != name || self.items.get(i + 1).is_none_or(|t| t.text != "(") {
            return Err(mismatch());
        }
        let terminator = self
            .items
            .get(self.closes[i + 1] + 1)
            .ok_or_else(mismatch)?;
        if terminator.text != ";" || terminator.end > end {
            return Err(mismatch());
        }
        Ok(terminator.end)
    }

    pub fn calls<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = Call<'s>> + 'a {
        self.items.windows(2).enumerate().filter_map(move |(i, w)| {
            let t = &w[0];
            if t.kind != Kind::Name || w[1].text != "(" || !t.text.starts_with(prefix) {
                return None;
            }
            let stop = self.closes[i + 1];
            let mut j = i + 2;
            let mut begin = j;
            let mut spans = Vec::new();
            while j < stop {
                if self.items[j].text == "," {
                    spans.push((self.items[begin].start, self.items[j - 1].end));
                    begin = j + 1;
                }
                // Skip a complete child expression when finding commas at this level.
                j = self.closes[j].max(j) + 1;
            }
            if begin < stop {
                spans.push((self.items[begin].start, self.items[stop - 1].end));
            }
            Some(Call {
                name: t.text,
                line: t.line,
                start: t.start,
                end: self.items[stop].end,
                index: i,
                after: stop + 1,
                spans,
            })
        })
    }
}

/// One complete call statement with an optional literal first argument.
/// A matching name inside a condition, assignment, prototype or another
/// argument is never a safe place to inject the next statement.
#[derive(Debug, PartialEq, Eq)]
pub struct Statement<'s> {
    pub start: usize,
    pub end: usize,
    pub literal: Option<&'s str>,
}

pub fn statements<'s>(source: &'s str, name: &str) -> Result<Vec<Statement<'s>>, String> {
    let syntax = Syntax::parse(source)?;
    Ok(direct(&syntax, name))
}

pub(crate) fn direct<'s>(syntax: &Syntax<'s>, name: &str) -> Vec<Statement<'s>> {
    let ts = &syntax.items;
    let mut result = Vec::new();
    for call in syntax.calls(name) {
        if call.name != name
            || (call.index > 0 && !matches!(ts[call.index - 1].text, "{" | "}" | ";" | ":"))
        {
            continue;
        }
        let Some(last) = ts.get(call.after).filter(|t| t.text == ";") else {
            continue;
        };
        let first = &ts[call.index + 2];
        let literal = if first.kind == Kind::String
            && call.spans.first() == Some(&(first.start, first.end))
        {
            Some(&first.text[1..first.text.len() - 1])
        } else {
            None
        };
        result.push(Statement {
            start: call.start,
            end: last.end,
            literal,
        });
    }
    result
}

/// Preserve the original argument text, including comments and whitespace
/// inside expressions. A quoted comma is never a separator.
pub fn arguments(text: &str) -> Result<Vec<&str>, String> {
    let mut args = Vec::new();
    if text.trim().is_empty() {
        return Ok(args);
    }
    let mut cursor = crate::Cursor::default();
    let mut delimiters = Delimiters::default();
    let mut start = 0;
    while let Some(t) = cursor.next_token(text).map_err(|e| e.to_string())? {
        if t.text == "," && delimiters.is_empty() {
            args.push(text[start..cursor.byte - 1].trim());
            start = cursor.byte;
        }
        delimiters
            .push(t.text, t.line, 0)
            .map_err(|e| e.to_string())?;
    }
    delimiters.finish().map_err(|e| e.to_string())?;
    args.push(text[start..].trim());
    Ok(args)
}

#[cfg(test)]
mod argument_tests {
    #[test]
    fn nested_and_quoted() {
        assert_eq!(
            super::arguments("x[a(1,2)], \"😄,\", /*,*/ f(x, y)").unwrap(),
            ["x[a(1,2)]", "\"😄,\"", "/*,*/ f(x, y)"]
        );
        assert!(super::arguments("(a], x").is_err());
        assert!(super::arguments("f(a, b").is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn statement_guard_rejects_stale_positions_and_wrong_callee() {
        let source = "Event(Compute(\";\", 2)); // trailer";
        let syntax = Syntax::parse(source).unwrap();
        let stop = source.find(" //").unwrap();
        assert_eq!(
            syntax.statement_end(0, source.len(), "Event").unwrap(),
            stop
        );
        assert!(syntax.statement_end(1, source.len(), "Event").is_err());
        assert!(syntax.statement_end(0, stop - 1, "Event").is_err());
        assert!(syntax.statement_end(0, source.len(), "Other").is_err());
    }
    #[test]
    fn only_direct_literal_calls() {
        let src = r#"void Startup(string x);
        void f() { // Startup("bad");
          Startup(/* before */ "key", nested(";", 1)
          ) /* after */ ;
          StartupMore("no"); foo(Startup("nested"));
          x = Startup("value"); if (test) Startup("branch");
          Startup("x" + "y"); Startup();
        }"#;
        let sites = statements(src, "Startup").unwrap();
        assert_eq!(sites.len(), 3);
        assert_eq!(sites[0].literal, Some("key"));
        assert_eq!(sites[1].literal, None);
        assert_eq!(sites[2].literal, None);
        assert!(src[sites[0].start..sites[0].end].ends_with("/* after */ ;"));
    }
    #[test]
    fn nested_and_quoted() {
        let text = "/*😀*/\nf( x[a(1,2)], \"hi,()\", {1,2} /* */ ); g()";
        let tree = Syntax::parse(text).unwrap();
        let calls: Vec<_> = tree.calls("").collect();
        assert_eq!(
            calls.iter().map(|c| c.name).collect::<Vec<_>>(),
            ["f", "a", "g"]
        );
        assert_eq!((calls[0].line, calls[0].start), (2, 6));
        let args = calls[0]
            .spans
            .iter()
            .map(|&(i, j)| text.chars().skip(i).take(j - i).collect::<String>())
            .collect::<Vec<_>>();
        assert_eq!(args, ["x[a(1,2)]", "\"hi,()\"", "{1,2}"]);
        assert!(calls[2].spans.is_empty());
        assert!(tree.calls("a").eq(calls.into_iter().skip(1).take(1)));
    }

    #[test]
    fn errors_precede_results() {
        assert_eq!(
            Syntax::parse("ok();\n bad([)]").err().unwrap(),
            "Unexpected ) on line 2"
        );
        assert_eq!(
            Syntax::parse("ok();\n ( /*").err().unwrap(),
            "Unterminated literal or comment on line 2"
        );
    }
}
