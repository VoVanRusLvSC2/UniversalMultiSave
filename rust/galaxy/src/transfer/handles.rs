//! Match all uses of a handle through record and array projections.
//! An assignment to an ancestor or an escaping alias invalidates the proof.
use crate::packed::{paired_delimiters, positions, tokens, Words};
use std::ops::Range;

pub(super) struct Tree<'a> {
    pub(super) w: Words<'a>,
    pub(super) pairs: Vec<usize>,
    pub(super) packed: bool,
}

impl<'a> Tree<'a> {
    pub(super) fn new(w: Words<'a>, packed: bool) -> Result<Self, String> {
        let pairs = paired_delimiters(w)?;
        Ok(Self { w, pairs, packed })
    }

    pub(super) fn uses(
        &self,
        path: &str,
        ty: &str,
        skip: &[Range<usize>],
        index: fn(Words) -> bool,
    ) -> Option<Vec<(usize, usize)>> {
        let w = self.w;
        let path = tokens(path).ok()?;
        let root = *path.first()?;
        let mut declared = false;
        let mut uses = Vec::new();
        for (i, &word) in w.iter().enumerate() {
            if word != root || skip.iter().any(|r| r.contains(&i)) {
                continue;
            }
            if i == 0 || w[i - 1] == "." {
                return None;
            }
            // Declarations occur once. A local shadow, address escape or a
            // write to the containing record would otherwise hide an alias.
            if w.get(i + 1) == Some(&";") && !declared {
                let mut before = i.checked_sub(1)?;
                while w[before] == "]" {
                    before = self.pairs[before].checked_sub(1)?;
                }
                let record = path.contains(&".");
                if (!record && w[before] != ty)
                    || (record && !ident(w[before]))
                    || (before > 0 && !matches!(w[before - 1], ";" | "}"))
                {
                    return None;
                }
                declared = true;
                continue;
            }
            let mut j = i + 1;
            let mut k = 1;
            let mut sibling = false;
            while k < path.len() {
                match path[k] {
                    "." if w.get(j) == Some(&".") => {
                        if *w.get(j + 1)? != *path.get(k + 1)? {
                            sibling = true;
                            break;
                        }
                        k += 2;
                        j += 2;
                    }
                    "[" if w.get(j) == Some(&"[") => {
                        let end = self.pairs[j];
                        if !index(&w[j + 1..end]) {
                            return None;
                        }
                        k += 3;
                        j = end + 1;
                    }
                    _ => return None,
                }
            }
            if sibling {
                continue;
            }
            uses.push((i, j));
        }
        declared.then_some(uses)
    }
}
pub(super) fn ident(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && s.chars().all(crate::word)
}
pub(super) fn once(words: Words, fragment: &str) -> Result<Range<usize>, String> {
    let needle = tokens(fragment)?;
    let mut found = positions(words, &needle);
    let at = found
        .next()
        .filter(|_| found.next().is_none())
        .ok_or_else(|| {
            let prefix = &needle[..needle.len().min(5)];
            let at = positions(words, prefix)
                .map(|i| {
                    (
                        words[i..]
                            .iter()
                            .zip(&needle)
                            .take_while(|(a, b)| a == b)
                            .count(),
                        i,
                    )
                })
                .max();
            let head = prefix.join(" ");
            if let Some((n, i)) = at {
                if n == needle.len() {
                    return format!("Duplicate handle transfer: {head}");
                }
                let actual = words
                    .get(i + n)
                    .copied()
                    .filter(|s| !s.starts_with('"'))
                    .unwrap_or("<value>");
                return format!(
                    "Changed handle transfer {head} at token {n}, expected {}, found {actual}",
                    needle[n]
                );
            }
            format!("Missing handle transfer: {head}")
        })?;
    Ok(at..at + needle.len())
}
