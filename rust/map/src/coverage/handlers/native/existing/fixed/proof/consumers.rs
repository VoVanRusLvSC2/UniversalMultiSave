//! Recovery records a call as an escape when the effect depends on argument
//! position. Resolve those uses against the original call spans. A window
//! used as an anchor is read-only. The first argument of that same setter
//! moves the window and requires a different layout contract.
use super::{offset, publisher::decoration, Index, Names, Token};

fn direct_use(args: &[Token<'_>], path: &[&str]) -> Option<Option<usize>> {
    let mut slot = 0;
    let mut first = 0;
    let mut depth = 0usize;
    let mut found = None;
    for i in 0..=args.len() {
        let term = args.get(i).map(|t| t.text);
        match term {
            Some("(" | "[") => depth += 1,
            Some(")" | "]") => depth = depth.checked_sub(1)?,
            None | Some(",") if depth == 0 => {
                let arg = &args[first..i];
                if arg
                    .windows(path.len())
                    .any(|w| w.iter().map(|t| t.text).eq(path.iter().copied()))
                {
                    // A subexpression, alias, or two uses in different slots
                    // must not be reduced to the one safe parent argument.
                    if arg.len() != path.len() || found.replace(slot).is_some() {
                        return None;
                    }
                }
                slot += 1;
                first = i + 1;
            }
            _ => {}
        }
    }
    (depth == 0).then_some(found)
}

impl Index<'_> {
    // A wrapper can use the argument correctly while independently mutating
    // the same window through LastCreated or another opaque action.
    pub(super) fn child_wrapper(&self, method: &str, imports: &Names) -> Option<()> {
        let f = self.functions.iter().find(|f| f[2] == method)?;
        let (start, end) = (offset(&f[0])?, offset(&f[1])?);
        if start >= end {
            return None;
        }
        for (_, child) in self.calls.range(start..end) {
            let name = child[3].as_str()?;
            if name == "DialogLastCreated"
                || !decoration(name)
                || imports.contains(name)
                || self.functions.iter().any(|f| f[2] == name)
            {
                return None;
            }
        }
        Some(())
    }

    pub(super) fn prove_consumer(&self, family: &str, method: &str, imports: &Names) -> Option<()> {
        if imports.contains(method) || family.is_empty() || family.contains('[') {
            return None;
        }
        let mut path = vec![];
        for part in family.split('.') {
            if !path.is_empty() {
                path.push(".");
            }
            path.push(part);
        }
        let mut seen = false;
        for (&pos, call) in self.calls.iter().filter(|(_, c)| c[3] == method) {
            let at = self.position(pos)?;
            let end = offset(&call[1])?;
            let next = self.terms.partition_point(|t| t.start < end);
            if self.at(at) != method
                || self.at(at + 1) != "("
                || next < at + 3
                || self.at(next - 1) != ")"
                || self.terms[next - 1].end != end
            {
                return None;
            }
            let Some(slot) = direct_use(&self.terms[at + 2..next - 1], &path)? else {
                continue;
            };
            let safe = match method {
                // Index::new compared the complete helper body to the
                // retention template. A name match alone is insufficient.
                "UMSL47_HideDialog" => self.retained && slot == 0 && call[4] == 1,
                "DialogSetPositionRelative" => {
                    slot == 2 && call[4] == 6 && !self.functions.iter().any(|f| f[2] == method)
                }
                "DialogControlCreate" => {
                    slot == 0 && call[4] == 2 && !self.functions.iter().any(|f| f[2] == method)
                }
                _ => {
                    if !seen {
                        self.child_wrapper(method, imports)?;
                    }
                    self.forwarded(method, slot, imports)
                }
            };
            if !safe {
                return None;
            }
            seen = true;
        }
        seen.then_some(())
    }
}
