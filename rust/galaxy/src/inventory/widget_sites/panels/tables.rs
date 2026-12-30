//! Two alternative producers for a single dialog and literal alias. Only
//! accept a closed set of AST claims. Anonymous headers get their own
//! generation-bound keys so no expression from the game is run during load.
use super::super::{prefix, Assignments, Sites, State, Syntax};
use crate::{delimiters::Delimiters, keys::binding_key, Token};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug)]
pub struct Table {
    pub host: String,
    pub alias: String,
    pub columns: [String; 3],
    pub headers: Vec<String>,
}
struct Builder {
    constructors: Vec<usize>,
    destroy: usize,
    alias: String,
    headers: Vec<(String, usize)>,
    columns: [String; 3],
    claims: Vec<usize>,
    mode: usize,
}
struct View<'a> {
    tokens: Vec<Token<'a>>,
    words: Vec<&'a str>,
    ends: Vec<usize>,
}
fn identifier(word: &str) -> bool {
    word.chars()
        .enumerate()
        .all(|(i, c)| c == '_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit()))
        && !word.is_empty()
}
impl<'a> View<'a> {
    fn new(source: &'a str) -> Option<Self> {
        let tokens = crate::tokens(source).collect::<Result<Vec<_>, _>>().ok()?;
        let words = tokens.iter().map(|t| t.text).collect::<Vec<_>>();
        let mut ends = vec![0; words.len()];
        let mut pairs = Delimiters::default();
        for (i, &word) in words.iter().enumerate() {
            if let Some(start) = pairs.push(word, 1, i).ok()? {
                ends[start] = i;
                ends[i] = start;
            }
        }
        pairs.finish().ok()?;
        Some(Self {
            tokens,
            words,
            ends,
        })
    }
    fn matches(&self, i: usize, needle: &[&str]) -> bool {
        self.words
            .get(i..)
            .is_some_and(|tail| tail.starts_with(needle))
    }
    fn call_end(&self, i: usize) -> Option<usize> {
        if self.words.get(i + 1) != Some(&"(") {
            return None;
        }
        let end = self.ends[i + 1];
        (self.words.get(end + 1) == Some(&";")).then_some(end + 1)
    }
    fn builder(&self, host: &str, at: usize, assign: &Assignments) -> Option<Builder> {
        let w = &self.words;
        let pos = self.tokens.binary_search_by_key(&at, |t| t.start).ok()?;
        let start = pos.checked_sub(2)?;
        if !self.matches(start, &[host, "=", "DialogLastCreated", "(", ")", ";"])
            || w.get(start + 7) != Some(&"[")
        {
            return None;
        }
        let base = *w.get(start + 6)?;
        let slot = *w.get(start + 8)?;
        if !identifier(base)
            || slot.parse::<usize>().ok()?.to_string() != slot
            || !self.matches(start + 9, &["]", "=", "DialogLastCreated", "(", ")", ";"])
        {
            return None;
        }
        let alias = format!("{base}[{slot}]");
        let alias_at = self.tokens[start + 11].start;
        if assign.claims.get(&at)?.1 != prefix(host, "Dialog", &[])
            || assign.claims.get(&alias_at)?.1 != prefix(&alias, "Dialog", &[])
        {
            return None;
        }
        let create = self.ends[start.checked_sub(2)?].checked_sub(1)?;
        if w[create] != "DialogCreate"
            || self.call_end(create)? + 1 != start
            || w[start - 3] != "true"
            || !w[..create].ends_with(&["{", "DialogDestroy", "(", host, ")", ";", "}"])
        {
            return None;
        }
        let test_end = create.checked_sub(8)?;
        if w[test_end] != ")" {
            return None;
        }
        let test = self.ends[test_end];
        if test == 0
            || w[test - 1] != "if"
            || w[test + 1..test_end]
                .iter()
                .filter(|v| !matches!(**v, "(" | ")"))
                .copied()
                .ne([host, "!=", "c_invalidDialogId"])
        {
            return None;
        }
        let mut i = start + 15;
        let mut claims = vec![at, alias_at];
        let mut constructors = vec![];
        let mut headers = vec![];
        let mut named = vec![];
        let mut body_end = None;
        let mut axis = "";
        let mut nested = false;
        while i < w.len() {
            if Some(i) == body_end {
                break;
            }
            match w[i] {
                "while" if body_end.is_none() => {
                    if !self.matches(i, &["while", "(", "true", ")", "{"]) {
                        return None;
                    }
                    let end = self.ends[i + 4];
                    body_end = Some(end);
                    let p = *w.get(i + 5)?;
                    let g = *w.get(i + 9)?;
                    if !identifier(p)
                        || !identifier(g)
                        || !self.matches(
                            i + 5,
                            &[
                                p,
                                "=",
                                "PlayerGroupNextPlayer",
                                "(",
                                g,
                                ",",
                                p,
                                ")",
                                ";",
                                "if",
                                "(",
                                p,
                                "<",
                                "0",
                                ")",
                                "{",
                                "break",
                                ";",
                                "}",
                            ],
                        )
                        || !w[start..i].ends_with(&[
                            g,
                            "=",
                            "PlayerGroupActive",
                            "(",
                            ")",
                            ";",
                            p,
                            "=",
                            "-",
                            "1",
                            ";",
                        ])
                    {
                        return None;
                    }
                    axis = p;
                    i += 24;
                    continue;
                }
                "if" if body_end.is_some() && !nested => {
                    if !self.matches(i, &["if", "(", "(", "PlayerGroupHasPlayer", "("]) {
                        return None;
                    }
                    let open = self.ends[i + 1] + 1;
                    if !self.matches(
                        i + 6,
                        &["[", "1", "]", ",", axis, ")", "==", "true", ")", ")"],
                    ) {
                        return None;
                    }
                    if !self.matches(open, &["{"])
                        || !self.matches(self.ends[open], &["}", "else", "{"])
                        || self.ends[self.ends[open] + 2] + 1 != body_end?
                    {
                        return None;
                    }
                    nested = true;
                    i = open + 1;
                    continue;
                }
                "}" if nested && self.matches(i, &["}", "else", "{"]) => {
                    i += 3;
                    continue;
                }
                "}" if nested && Some(i + 1) == body_end => {
                    i += 1;
                    continue;
                }
                "{" | "}" | "return" | "break" | "continue" | "if" | "for" | "while" => {
                    return None
                }
                "libNtve_gf_CreateDialogItemLabel" | "libNtve_gf_CreateDialogItemImage" => {
                    if !self.matches(i + 1, &["(", host, ","]) {
                        return None;
                    }
                    let kind = if w[i].ends_with("Label") {
                        "Label"
                    } else {
                        "Image"
                    };
                    let end = self.call_end(i)?;
                    if w[i + 2..end].windows(2).any(|p| {
                        p[1] == "("
                            && identifier(p[0])
                            && !matches!(
                                p[0],
                                "StringToText"
                                    | "StringExternal"
                                    | "Color"
                                    | "ColorWithAlpha"
                                    | "PlayerName"
                                    | "PlayerGetColorIndex"
                                    | "IntToText"
                                    | "libNtve_gf_ConvertPlayerColorToColor"
                            )
                    }) {
                        return None;
                    }
                    constructors.push(i);
                    i = end + 1;
                    if w.get(i + 1) == Some(&"[")
                        && self.matches(
                            i + 3,
                            &["]", "=", "DialogControlLastCreated", "(", ")", ";"],
                        )
                    {
                        let name = w[i];
                        let idx = w[i + 2];
                        let claim = self.tokens[i + 5].start;
                        if !identifier(name)
                            || assign.claims.get(&claim)?.1
                                != prefix(&format!("{name}[]"), "Control", &[idx.into()])
                        {
                            return None;
                        }
                        named.push((kind, name, idx, body_end.is_some()));
                        claims.push(claim);
                        i += 9;
                        if kind == "Label"
                            && !self.matches(
                                i,
                                &[
                                    "libNtve_gf_SetDialogItemStyle",
                                    "(",
                                    "DialogControlLastCreated",
                                    "(",
                                    ")",
                                    ",",
                                ],
                            )
                        {
                            return None;
                        }
                        if kind == "Image" {
                            let mut next = i;
                            if w.get(i) == Some(&"libNtve_gf_SetDialogItemColor") {
                                next = self.call_end(i)? + 1;
                            }
                            if !self.matches(
                                next,
                                &[
                                    "DialogControlSetVisible",
                                    "(",
                                    "DialogControlLastCreated",
                                    "(",
                                    ")",
                                    ",",
                                    "PlayerGroupAll",
                                    "(",
                                    ")",
                                    ",",
                                    "false",
                                    ")",
                                    ";",
                                    "DialogControlSetVisible",
                                    "(",
                                    "DialogControlLastCreated",
                                    "(",
                                    ")",
                                    ",",
                                    "PlayerGroupSingle",
                                    "(",
                                    axis,
                                    ")",
                                    ",",
                                    "true",
                                    ")",
                                    ";",
                                ],
                            ) {
                                return None;
                            }
                        }
                    } else if named.is_empty() && body_end.is_none() && headers.len() < 8 {
                        headers.push((kind.to_owned(), self.tokens[end].end));
                    } else {
                        return None;
                    }
                    continue;
                }
                _ if identifier(w[i])
                    && w.get(i + 1) == Some(&"(")
                    && !matches!(
                        w[i],
                        "DialogSetImageVisible"
                            | "DialogControlFadeTransparency"
                            | "DialogControlLastCreated"
                            | "libNtve_gf_SetDialogItemStyle"
                            | "libNtve_gf_SetDialogItemColor"
                            | "DialogControlSetVisible"
                            | "PlayerGroupSingle"
                            | "PlayerGroupAll"
                            | "PlayerGroupActive"
                            | "Color"
                    ) =>
                {
                    return None
                }
                _ => i += 1,
            }
        }
        if headers.is_empty() || body_end.is_none() || axis.is_empty() {
            return None;
        }
        let (mode, names, scores, marks) = match named.as_slice() {
            [("Label", a, x, true), ("Label", b, y, true), ("Image", c, z, true)]
                if *x == axis && *y == axis && *z == axis && !nested =>
            {
                (1, a, b, c)
            }
            [("Label", a, "1", false), ("Label", b, "1", false), ("Label", a2, "2", false), ("Label", b2, "2", false), ("Image", c, x, true), ("Image", c2, y, true)]
                if a == a2 && b == b2 && c == c2 && *x == axis && *y == axis && nested =>
            {
                (2, a, b, c)
            }
            _ => return None,
        };
        let columns = [names.to_string(), scores.to_string(), marks.to_string()];
        if columns.iter().collect::<HashSet<_>>().len() != 3 {
            return None;
        }
        Some(Builder {
            alias,
            headers,
            columns,
            claims,
            mode,
            constructors,
            destroy: create - 6,
        })
    }
    // A named slot can be initialized, published, or used by an observed
    // property setter. Passing its ID into arbitrary user code is an escape.
    fn closed(&self, host: &str, b: &Builder, other: &Builder, sites: &HashSet<usize>) -> bool {
        let w = &self.words;
        let (base, literal) = b.alias.split_once('[').unwrap();
        let literal = literal.trim_end_matches(']');
        for (i, &name) in w.iter().enumerate() {
            let alias = name == base;
            let dialog = name == host;
            if !alias && !dialog && !b.columns.iter().any(|s| s == name) {
                continue;
            }
            if w.get(i + 1) == Some(&";") {
                if i == 0
                    || !(w[i - 1] == "int"
                        || w[i - 1] == "]"
                            && self.ends[i - 1] > 0
                            && w[self.ends[i - 1] - 1] == "int")
                {
                    return false;
                }
                continue;
            }
            let end = if dialog {
                i + 1
            } else if w.get(i + 1) == Some(&"[") {
                self.ends[i + 1] + 1
            } else {
                return false;
            };
            if alias && end == i + 4 && w[i + 2] != literal && w[i + 2].parse::<usize>().is_ok() {
                continue;
            }
            if w.get(end) == Some(&"=") {
                if self.matches(
                    end + 1,
                    &[
                        if dialog || alias {
                            "c_invalidDialogId"
                        } else {
                            "c_invalidDialogControlId"
                        },
                        ";",
                    ],
                ) || self
                    .tokens
                    .get(end + 1)
                    .is_some_and(|t| sites.contains(&t.start))
                {
                    continue;
                }
                return false;
            }
            if (alias || dialog) && self.matches(end, &["!=", "c_invalidDialogId"]) {
                continue;
            }
            if i < 2 || w[i - 1] != "(" {
                return false;
            }
            let ok = if alias {
                w[i - 2] == "DialogSetVisible"
            } else if dialog {
                matches!(w[i - 2], "DialogSetVisible" | "DialogSetImageVisible")
                    || [b, other].iter().any(|source| {
                        source.destroy == i - 2 || source.constructors.contains(&(i - 2))
                    })
            } else {
                matches!(
                    w[i - 2],
                    "DialogControlSetPosition"
                        | "libNtve_gf_SetDialogItemText"
                        | "libNtve_gf_SetDialogItemColor"
                        | "DialogControlSetVisible"
                )
            };
            if !ok {
                return false;
            }
        }
        true
    }
}
pub fn discover(
    source: &str,
    syntax: &Syntax,
    state: &State,
    assign: &Assignments,
    others: &[String],
    suffixes: &mut Sites,
) -> Vec<Table> {
    let writers = syntax.writers();
    let mut candidates = writers
        .iter()
        .filter(|(h, s)| {
            !h.contains(['[', '.'])
                && state.claimed.contains(*h)
                && s.len() == 2
                && s.iter().all(|r| r.0 == "Dialog")
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|r| r.0);
    if candidates.is_empty() {
        return vec![];
    }
    let Some(view) = View::new(source) else {
        return vec![];
    };
    let mut result = vec![];
    for (host, positions) in candidates {
        let Some(a) = view.builder(host, positions[0].1, assign) else {
            continue;
        };
        let Some(b) = view.builder(host, positions[1].1, assign) else {
            continue;
        };
        let base = a.alias.split_once('[').unwrap().0;
        if a.mode == b.mode
            || a.alias != b.alias
            || a.columns != b.columns
            || !a
                .headers
                .iter()
                .map(|h| &h.0)
                .eq(b.headers.iter().map(|h| &h.0))
            || !state.cells.contains(&a.alias)
            || others.iter().any(|s| {
                s.contains(host) || s.contains(base) || a.columns.iter().any(|c| s.contains(c))
            })
        {
            continue;
        }
        let sites = a
            .claims
            .iter()
            .chain(&b.claims)
            .copied()
            .collect::<HashSet<_>>();
        let matches = a.columns.iter().all(|name| {
            let path = format!("{name}[]");
            state.claimed.contains(&path)
                && !syntax.invalid.contains(&path)
                && writers.get(&path).is_some_and(|c| {
                    c.len() == 3
                        && c.iter()
                            .all(|(role, at)| role == "Control" && sites.contains(at))
                })
        });
        if !matches || !view.closed(host, &a, &b, &sites) {
            continue;
        }
        let mut inserts = BTreeMap::new();
        let key = binding_key(host, "Dialog");
        for group in [&a, &b] {
            for (n, (_, end)) in group.headers.iter().enumerate() {
                inserts.insert(
                    *end,
                    format!(
                        " UMSL47_Claim(\"{key}H{}_{n}\",true,UMSL47_DialogControlLastCreated());",
                        group.mode
                    ),
                );
            }
        }
        if inserts.keys().any(|p| suffixes.contains_key(p)) {
            continue;
        }
        suffixes.extend(inserts);
        result.push(Table {
            host: host.clone(),
            alias: a.alias,
            columns: a.columns,
            headers: a.headers.into_iter().map(|r| r.0).collect(),
        });
    }
    result
}
