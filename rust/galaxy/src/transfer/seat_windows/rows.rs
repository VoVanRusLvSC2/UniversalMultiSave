//! Synchronous menu factories can construct a fixed prefix, then populate
//! a row of parallel control arrays. Replaying all images before all labels
//! changes draw order. Keep the original inner constructor order per row.
use super::{binding_key, consume, ident, positions, tokens, BTreeSet, Words};
use crate::packed::paired_delimiters;

mod direct;
const TAG: &str = "MenuRows100\tDialog\t";
const DIRECT: &str = "Ordered stock roster. Indexed controls on a shared window.";
const VERDICT: &str = "Ordered stock roster. Fixed prefix and indexed rows.";

#[derive(Debug)]
pub struct Rows {
    pub parent: String,
    pub axis: String,
    pub width: usize,
    // Source order. Unindexed publications must precede all indexed ones.
    pub children: Vec<(String, String)>,
}

fn bare(s: &str) -> &str {
    s.strip_prefix("UMSX_").unwrap_or(s)
}
fn valid(path: &str) -> bool {
    let mut parts = path.split('.');
    parts.clone().all(ident) && parts.by_ref().count() <= 2
}

// An argument can observe sizes on the new dialog. User functions and
// mutations could move either LastCreated cursor before the assignment.
fn call(w: Words, pairs: &[usize], i: usize, arity: usize, cursor: &str) -> Option<usize> {
    if *w.get(i + 1)? != "(" {
        return None;
    }
    let end = pairs[i + 1];
    let mut at = i + 2;
    let mut count = 1;
    if !cursor.is_empty() {
        at = consume(w, at, &format!("{cursor}(),"))?;
        count += 1;
    }
    let from = at;
    while at < end {
        let v = w[at];
        if v == "," {
            if arity == 10 && count == 8 && w.get(at + 1..at + 3)? != ["false", ","] {
                return None;
            }
            count += 1;
        }
        at = pairs[at].max(at) + 1;
    }
    for j in from..end {
        if matches!(w[j], "=" | "++" | "--" | ";" | "{" | "}")
            || matches!(w[j], "+" | "-") && w[j + 1] == w[j]
        {
            return None;
        }
        if ident(w[j]) && w[j + 1] == "(" {
            match w[j] {
                "DialogGetWidth" | "DialogGetHeight" if cursor == "DialogLastCreated" => {
                    consume(w, j + 1, "(DialogLastCreated())")?;
                }
                "DialogLastCreated"
                    if j >= 2 && matches!(w[j - 2], "DialogGetWidth" | "DialogGetHeight") =>
                {
                    ()
                }
                "Color" | "ColorWithAlpha" | "StringToText" | "StringExternal"
                | "PlayerGroupAll" => (),
                _ => return None,
            }
        }
    }
    (count == arity && *w.get(end + 1)? == ";").then_some(end + 2)
}

fn setters(w: Words, pairs: &[usize], mut i: usize) -> Option<usize> {
    loop {
        let n = match bare(w.get(i)?) {
            "DialogControlFadeTransparency" | "Fade" => 4,
            "DialogControlSetVisible" | "libNtve_gf_SetDialogItemStyle" => 3,
            _ => return Some(i),
        };
        i = call(w, pairs, i, n, "DialogControlLastCreated")?;
    }
}

impl Rows {
    fn key(&self) -> String {
        binding_key(&self.parent, "Dialog")
    }

    pub fn guard(&self) -> String {
        let mut guard = format!(
            r#"if (DataTableGetBool(true,"UMS.unowned."+"{}")) {{ return false; }}"#,
            self.key()
        );
        if self.direct_rows() {
            guard += &format!(
                r#" if (umsOrderedPass==1 && !UMSF49_WindowRecord("{}")) {{ return false; }}"#,
                self.key()
            );
            for (path, _) in &self.children {
                let key = binding_key(path, "Control");
                let zero = path.replace("[i0]", "[0]");
                guard += &format!(
                    r#" if ({zero}>0 || (umsOrderedPass==1 && UMS_LoadInt("{key}_0Raw48")!=1)) {{ return false; }}"#
                );
            }
        }
        guard
    }

    fn direct_rows(&self) -> bool {
        self.children
            .first()
            .is_some_and(|(path, _)| path.ends_with("[i0]"))
    }
    pub fn verdict(&self) -> &'static str {
        if self.direct_rows() {
            DIRECT
        } else {
            VERDICT
        }
    }

    // The local counter is initialized again at the head of the original
    // loop. No new Galaxy locals or LastCreated calls are needed here.
    pub fn marker(&self) -> String {
        let p = &self.parent;
        let x = &self.axis;
        format!(
            r#"
    if ({p}>0) {{
        {x}=0;
        while ({x}<c_maxPlayers) {{
            if (DialogIsVisible({p},{x})) {{ DataTableSetBool(true,"UMS.unowned."+"{}",true); }}
            {x}+=1;
        }}
    }}
"#,
            self.key()
        )
    }

    pub fn receipt(&self) -> String {
        let cells = self
            .children
            .iter()
            .map(|(f, k)| format!("{k}:{f}"))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{TAG}{}\t{}\t{}\t{cells}",
            self.parent, self.axis, self.width
        )
    }

    // Inspect the exact same body before lowering, before instrumentation,
    // and after linking. A second owner write cannot qualify as a new site.
    pub fn publication(&self, w: Words, marked: bool) -> Option<usize> {
        if !valid(&self.parent) || !ident(&self.axis) || !(2..=64).contains(&self.width) {
            return None;
        }
        let x = &self.axis;
        let limit = self.width - 1;
        let mut names = BTreeSet::new();
        let fixed = self
            .children
            .iter()
            .take_while(|(path, _)| !path.ends_with("[i0]"))
            .count();
        let indexed = self.children.len() - fixed;
        if indexed == 0 || fixed + indexed * limit > 128 {
            return None;
        }
        let bind = format!("{}=DialogLastCreated();", self.parent);
        let lhs = tokens(&bind).ok()?;
        let mut sites = positions(w, &lhs);
        let mut at = sites.next()?;
        let mut helper = None;
        if let Some(second) = sites.next() {
            if fixed != 0 || !marked || sites.next().is_some() {
                return None;
            }
            let marker = self.marker();
            if w[..second].ends_with(&tokens(&marker).ok()?) {
                helper = Some(at);
                at = second;
            } else {
                helper = Some(second);
            }
        } else if fixed == 0 && marked {
            return None;
        }
        let end = if marked {
            let code = self.marker();
            let marker = tokens(&code).ok()?;
            if !w.get(..at)?.ends_with(&marker) {
                return None;
            }
            at - marker.len()
        } else {
            at
        };
        let pairs = paired_delimiters(w).ok()?;
        let create = pairs.get(end.checked_sub(2)?)?.checked_sub(1)?;
        if *w.get(create)? != "DialogCreate" || call(w, &pairs, create, 6, "")? != end {
            return None;
        }
        if fixed == 0 {
            let locals = self.direct(w, &pairs, create, at + lhs.len(), marked)?;
            if let Some(site) = helper {
                let signature = format!("void UMSX_UI{}(){{", self.key());
                let sig = tokens(&signature).ok()?;
                let head = positions(w, &sig).find(|&j| j < site && pairs[j + 4] > site)?;
                // A sliced factory can retain the original counter and
                // constant bound. Only accept the exact checked declarations.
                let mut body = head + sig.len();
                if w[body..].starts_with(&w[locals.clone()]) {
                    body += locals.len();
                }
                let ctor = consume(w, body, "if(")?;
                if w.get(ctor..=pairs[ctor + 1])? != &w[create..end - 1] {
                    return None;
                }
                let fail = consume(w, pairs[ctor + 1] + 1, "<=0){")?;
                if pairs[fail - 1] + 1 != site
                    || w[fail..site]
                        .iter()
                        .any(|t| t.contains("DialogControl") || t.contains("CreateDialogItem"))
                {
                    return None;
                }
                let mut j = site + lhs.len();
                let parent = &self.parent;
                if w.get(j) == Some(&"DialogSetImageVisible") {
                    j = consume(w, j, &format!("DialogSetImageVisible({parent},false);"))?;
                }
                if w.get(j) == Some(&"DialogSetVisible") {
                    j = consume(
                        w,
                        j,
                        &format!("DialogSetVisible({parent},PlayerGroupAll(),true);"),
                    )?;
                }
                if j != pairs[head + 4] {
                    return None;
                }
            }
            return Some(end - 1);
        }
        let start = create.checked_sub(15)?;
        let ["int", index, ";", "const", "int", upper, "=", bound, ";", "const", "int", step, "=", "1", ";"] =
            w.get(start..create)?
        else {
            return None;
        };
        if *index != x
            || !ident(upper)
            || !ident(step)
            || upper == step
            || upper == index
            || step == index
            || w.get(start.checked_sub(5)?..start)?.first() != Some(&"void")
            || w.get(start - 3..start)? != ["(", ")", "{"]
        {
            return None;
        }
        if bound.parse::<usize>().ok() != Some(limit) {
            if !ident(bound)
                || positions(w, &["const", "int", bound, "=", &limit.to_string(), ";"]).count() != 1
            {
                return None;
            }
        }
        let mut i = at + lhs.len();
        if *w.get(i)? == "DialogSetImageVisible" {
            i = call(w, &pairs, i, 2, "DialogLastCreated")?;
        }
        for (n, (path, kind)) in self.children.iter().enumerate() {
            if n == fixed {
                // The orphan check borrows this otherwise unused counter.
                // Its old value cannot be an input to a prefix constructor.
                if w[at..i].contains(&x.as_str()) {
                    return None;
                }
                let header=format!("{x}=1;for(;(({step}>=0&&{x}<={upper})||({step}<0&&{x}>={upper}));{x}+={step}){{");
                i = consume(w, i, &header)?;
            }
            let base = path.strip_suffix("[i0]").unwrap_or(path);
            if !valid(base)
                || !names.insert(base)
                || base == self.parent
                || (n >= fixed) != path.ends_with("[i0]")
            {
                return None;
            }
            let arity = match kind.as_str() {
                "Image" => 12,
                "Label" => 10,
                "Button" => 9,
                _ => return None,
            };
            if bare(w.get(i)?) != format!("libNtve_gf_CreateDialogItem{kind}") {
                return None;
            }
            i = call(w, &pairs, i, arity, "DialogLastCreated")?;
            i = setters(w, &pairs, i)?;
            let target = path.replace("[i0]", &format!("[{x}]"));
            i = consume(w, i, &format!("{target}=DialogControlLastCreated();"))?;
            i = setters(w, &pairs, i)?;
        }
        (w.get(i..i + 2)? == ["}", "}"]).then_some(end - 1)
    }
}

pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    let mut claims = BTreeSet::new();
    let mut approvals = BTreeSet::new();
    for row in rows {
        if let Some((path, message)) = row
            .strip_prefix("Supported\tDialog\t")
            .and_then(|s| s.split_once('\t'))
        {
            if (message.starts_with(VERDICT) || message.starts_with(DIRECT))
                && !approvals.insert(path)
            {
                return Err("Duplicate indexed row verdict".into());
            }
        }
        let Some(rest) = row.strip_prefix(TAG) else {
            continue;
        };
        let columns = rest.split('\t').collect::<Vec<_>>();
        let [parent, axis, width, fields] = columns.as_slice() else {
            return Err("Malformed indexed rows".into());
        };
        let family = Rows {
            parent: parent.to_string(),
            axis: axis.to_string(),
            width: width.parse().map_err(|_| "Invalid row width")?,
            children: fields
                .split(',')
                .map(|s| s.split_once(':').map(|(k, f)| (f.into(), k.into())))
                .collect::<Option<_>>()
                .ok_or("Malformed row field")?,
        };
        if !claims.insert(*parent)
            || family.receipt() != *row
            || !rows.iter().any(|line| {
                line.starts_with(&format!(
                    "Supported\tDialog\t{parent}\t{}",
                    family.verdict()
                ))
            })
            || family.publication(w, true).is_none()
        {
            return Err(format!("Changed indexed dialog factory {parent}"));
        }
        let key = family.key();
        let mut sequence = String::new();
        let mut count = 0;
        for i in 0..family.width {
            for (path, kind) in &family.children {
                if path.ends_with("[i0]") != (i > 0) {
                    continue;
                }
                let field = path.replace("[i0]", &format!("[{i}]"));
                let mut address = format!(r#""{}""#, binding_key(path, "Control"));
                if i > 0 {
                    address += &format!(r#"+"_"+IntToString({i})"#);
                }
                sequence += &format!(
                    r#"if(!UMSF50_OrderedChild(umsOrderedPass,{parent},umsOrderedLive,{address},{field},c_triggerControlType{kind},false)){{return false;}}if(umsOrderedPass==2){{{field}=DataTableGetInt(true,"UMS.ordered."+{address});}}"#
                );
                count += 1;
            }
        }
        super::verify_replay(
            w,
            &key,
            parent,
            &format!(r#""{key}""#),
            "1",
            &family.guard(),
            count,
            &sequence,
        )?;
    }
    if claims != approvals {
        return Err("Missing indexed dialog evidence".into());
    }
    Ok(())
}
