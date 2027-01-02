//! Snapshot the bindings of a set of player banks as one transaction.
//! The bank itself is external. A saved match owns its typed game fields
//! and the alias relation between handles, never the contents of the file.
use super::super::{handles::once, lifecycle::Hooks};
use super::{BTreeMap, BTreeSet, Field, Profile, Words};
use crate::{
    keys::binding_key,
    packed::{paired_delimiters, positions, tokens},
};

const ROW: &str = "SessionBanks122";
const DETAIL:&str="Player profile reference. Slot, mapped owner, alias identity and independent gameplay values checked. External progress stays live.";
type Slot = (String, usize, usize);
type Value = (String, String, usize);

#[derive(Default)]
pub struct Session {
    slots: Vec<Slot>,
    providers: BTreeMap<String, (String, String)>,
    values: BTreeSet<Value>,
    names: usize,
}

fn extent(f: &Field) -> Option<usize> {
    let [(a, n)] = f.axes.as_slice() else {
        return None;
    };
    if a != "i0" || f.path.matches("[i0]").count() != 1 {
        return None;
    }
    n.parse().ok().filter(|n| (1..=64).contains(n))
}

// Recover the global destination even when a read is nested inside a
// conversion, or the bank itself is borrowed via a local/last-created cursor.
// Conversely a writer in a library bridge exposes the source match field.
fn projections(
    w: Words,
    fields: &BTreeMap<&str, Value>,
    out: &mut BTreeSet<Value>,
) -> Result<(), String> {
    let pair = paired_delimiters(w)?;
    let mut start = 0;
    for (i, &word) in w.iter().enumerate() {
        if matches!(word, ";" | "{" | "}") {
            start = i + 1;
            continue;
        }
        if !matches!(
            word,
            "BankValueGetAsInt"
                | "BankValueGetAsFixed"
                | "BankValueGetAsString"
                | "BankValueGetAsFlag"
                | "BankValueSetFromInt"
                | "BankValueSetFromFixed"
                | "BankValueSetFromString"
                | "BankValueSetFromFlag"
        ) || w.get(i + 1) != Some(&"(")
        {
            continue;
        }
        let (mut j, end) = if word.starts_with("BankValueGet") {
            let Some(pos) = w[start..i].iter().position(|&s| s == "=") else {
                continue;
            };
            (start, start + pos)
        } else {
            let end = pair[i + 1];
            let mut j = i + 2;
            let mut arg = 0;
            while j < end && arg < 3 {
                if w[j] == "," {
                    arg += 1;
                }
                j = pair[j].max(j) + 1;
            }
            if arg != 3 {
                continue;
            }
            (j, end)
        };
        while j < end {
            if w[j] == "[" && pair[j] < end {
                let mut a = j;
                if a == 0 {
                    break;
                }
                a -= 1;
                while a >= 2 && w[a - 1] == "." {
                    a -= 2;
                }
                let mut b = pair[j] + 1;
                while b + 1 < end && w[b] == "." {
                    b += 2;
                }
                let path = format!("{}[i0]{}", w[a..j].concat(), w[pair[j] + 1..b].concat());
                if let Some(value) = fields.get(path.as_str()) {
                    out.insert(value.clone());
                }
                j = b;
            } else {
                j += 1;
            }
        }
    }
    Ok(())
}

fn safe_suffix(s: &str) -> bool {
    s.bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

// Follow a string parameter back to a single provider setting, including
// a literal backup suffix. A second handle assignment cannot move the cursor.
fn provider(w: Words, root: &str) -> Option<(String, String)> {
    let pairs = paired_delimiters(w).ok()?;
    let variable = [root, "["];
    let mut sites = positions(w, &variable)
        .filter(|&i| w[pairs[i + 1] + 1..].starts_with(&["=", "BankLastCreated", "(", ")", ";"]));
    let i = sites.next()?;
    if sites.next().is_some() || pairs[i + 1] != i + 3 {
        return None;
    }
    let player = w[i + 2];
    if !super::super::handles::ident(player) {
        return None;
    }
    let mut end = i;
    if w[..end].ends_with(&["=", "BankLastCreated", "(", ")", ";"]) {
        end = end.checked_sub(6)?;
        if !super::super::handles::ident(w[end]) {
            return None;
        }
    }
    if !w[..end].ends_with(&[",", player, ")", ";"]) {
        return None;
    }
    let open = pairs[end - 2];
    if open == 0 || w[open - 1] != "BankLoad" {
        return None;
    }
    let (param, suffix) = match w.get(open + 1..end - 4)? {
        [arg] => (*arg, ""),
        ["(", arg, "+", tail, ")"] => (*arg, tail.strip_prefix('"')?.strip_suffix('"')?),
        _ => return None,
    };
    if !safe_suffix(suffix) {
        return None;
    }
    let at = (0..open).rev().find(|&j| {
        w[j] == "void"
            && w.get(j + 2..j + 7) == Some(&["(", "string", param, ")", "{"][..])
            && pairs[j + 6] > i
    })?;
    let proc = [w[at + 1], "("];
    let mut calls = positions(w, &proc).filter(|&j| w.get(j + 3..j + 5) == Some(&[")", ";"][..]));
    let setting = w[calls.next()? + 2];
    if calls.next().is_some()
        || !super::super::handles::ident(setting)
        || positions(w, &["string", setting, ";"]).count() != 1
    {
        return None;
    }
    Some((setting.into(), suffix.into()))
}

impl Session {
    pub fn collect<'a>(
        profiles: &BTreeMap<String, Profile>,
        fields: &[Field],
        names: usize,
        sources: impl Iterator<Item = &'a str>,
        libraries: &[String],
    ) -> Result<Self, String> {
        let mut group = Self {
            names,
            ..Self::default()
        };
        if names == 0 || profiles.is_empty() {
            return Ok(group);
        }
        let mut candidates = BTreeMap::new();
        for f in fields {
            let Some(n) = extent(f) else { continue };
            let path = &f.path;
            if matches!(f.kind.as_str(), "int" | "fixed" | "string" | "bool") {
                candidates.insert(path.as_str(), (path.clone(), f.kind.clone(), n));
            }
            if f.kind != "bank" {
                continue;
            }
            let Some(p) = profiles.get(path) else {
                continue;
            };
            // Preserve the more precise direct-sibling transfer where possible.
            if p.ordinal().is_some()
                && !p.uncaptured
                && !p.snapshots.is_empty()
                && p.effects.dynamic_reads == 0
            {
                continue;
            }
            // Ambiguous names cannot be chosen from the manifest by guesswork.
            // A provider field must match an already initialized live reference.
            let ordinal = if let Some(id) = p.ordinal() {
                id
            } else if names == 1
                && p.declarations == 1
                && (p.indirect || !p.origins.is_empty() || p.effects.reads || p.effects.writes)
            {
                1
            } else if p.declarations == 0 && p.indirect && path.ends_with("[i0]") {
                let root = path.trim_end_matches("[i0]");
                let mut selected = libraries.iter().filter(|s| s.contains(root));
                let Some(script) = selected.next() else {
                    continue;
                };
                if selected.next().is_some() {
                    continue;
                }
                let w = tokens(script)?;
                let Some(binding) = provider(&w, root) else {
                    continue;
                };
                projections(&w, &candidates, &mut group.values)?;
                group.providers.insert(path.clone(), binding);
                0
            } else {
                continue;
            };
            group.slots.push((path.clone(), n, ordinal));
        }
        if !group.slots.is_empty() {
            for src in sources {
                projections(&tokens(src)?, &candidates, &mut group.values)?;
            }
        }
        if group.values.is_empty() {
            group.slots.clear();
        }
        Ok(group)
    }
    pub fn signature(&self) -> Option<String> {
        if self.slots.is_empty() || self.values.is_empty() {
            return None;
        }
        let mut result = format!("{ROW}\tbank\t{}", self.names);
        for (f, n, id) in &self.slots {
            result += &format!("\tbank:{n}:{id}:{f}");
            if let Some((setting, suffix)) = self.providers.get(f) {
                result += &format!(":{setting}:{suffix}");
            }
        }
        for (f, t, n) in &self.values {
            result += &format!("\t{t}:{n}:{f}");
        }
        Some(result)
    }

    fn emit(&self) -> String {
        let mut code=String::from("bool UMSB122_Session(int phase) {\n    int i0;\n    int state;\n    int ordinal;\n    string k;\n    string other;\n");
        for (ix, (f, n, id)) in self.slots.iter().enumerate() {
            let key = binding_key(f, "bank");
            code += &format!(
                r#"
    i0=0;
    while (i0<{n}) {{
        k="{key}"+"_"+IntToString(i0);
        if (phase==0) {{
            ordinal=UMS47_bankKey({f});
            if (ordinal<0 || ({f}!=null && BankPlayer({f})!=i0)) {{ return false; }}
            UMS_SaveInt(k+"Session122",ordinal+1);
        }}
        else {{
            ordinal=UMS_LoadInt(k+"Session122")-1;
            if (ordinal<0 || UMS_LoadInt(k)!=ordinal+1 || (ordinal>0 && UMS_LoadInt(k+"Owner")!=i0)) {{ return false; }}
            if (phase==1 && !UMS47_bankValid(k,{f})) {{ return false; }}
            if (phase==2 && !UMS47_bankMatches(k,{f})) {{ return false; }}
        }}
"#
            );
            if *id == 0 {
                let (setting, suffix) = &self.providers[f];
                code += &format!(
                    r#"        if (ordinal>0 && (phase!=1 || !libA55E0401_gv_ums_reverting) &&
            ({f}==null || {setting}=="" || (BankName({f})!="" && BankName({f})!=({setting}+"{suffix}")))) {{ return false; }}
"#
                );
                code+=&format!("        if (phase==1 && ordinal>0 && !libA55E0401_gv_ums_reverting && !UMS47_bankMatches(k,{f})) {{ return false; }}\n");
            } else {
                let removed = if self.names == 1 {
                    " && ordinal!=2"
                } else {
                    ""
                };
                code += &format!(
                    "        if (ordinal!=0 && ordinal!={id}{removed}) {{ return false; }}\n"
                );
            }
            for (prev, (g, m, _)) in self.slots[..ix].iter().enumerate() {
                let target = binding_key(g, "bank");
                code += &format!(
                    r#"        if (i0<{m}) {{
            other="{target}"+"_"+IntToString(i0);
            if (phase==0) {{
                state=1;
                if ({f}!=null && {f}=={g}) {{ state=2; }}
                UMS_SaveInt(k+"Alias122_{prev}",state);
            }}
            else {{
                state=UMS_LoadInt(k+"Alias122_{prev}");
                if (state!=1 && state!=2) {{ return false; }}
                if (state==2 && (ordinal==0 || UMS_LoadInt(other)!=ordinal+1 || UMS_LoadInt(other+"Owner")!=i0)) {{ return false; }}
                if (phase==2) {{
                    if (state==2 && !libA55E0401_gv_ums_reverting) {{ {f}={g}; }}
                    if (({f}!=null && {f}=={g})!=(state==2) || !UMS47_bankMatches(k,{f})) {{ return false; }}
                }}
            }}
        }}
"#
                );
            }
            code += "        i0+=1;\n    }\n";
        }
        code += "    if (phase==0) { return true; }\n";
        for (field, ty, n) in &self.values {
            let (op, prefix) = codec(ty);
            let key = binding_key(field, ty);
            code += &format!(
                r#"    i0=0;
    while (i0<{n}) {{
        k="{key}"+"_"+IntToString(i0);
        if (!UMSX_BankKeyExists(libA55E0401_gv_ums_src,libA55E0401_gv_ums_sec,"{prefix}"+k)) {{ return false; }}
        if (phase==2 && {field}!=UMS_Load{op}(k)) {{ return false; }}
        i0+=1;
    }}
"#
            );
        }
        code += "    return true;\n}";
        code
    }

    pub fn link(
        mut self,
        profiles: &BTreeMap<String, Profile>,
        rows: &mut Vec<String>,
        lines: &mut Vec<String>,
        hooks: &mut Hooks,
        checks: &mut Vec<String>,
    ) {
        self.values.retain(|(f, t, _)| {
            rows.contains(&format!("Supported\t{t}\t{f}\tNative field transfer"))
        });
        let Some(note) = self.signature() else { return };
        if self
            .slots
            .iter()
            .any(|(f, _, _)| !rows.contains(&profiles[f].verdict(f)))
        {
            return;
        }
        lines.push(self.emit());
        hooks.entry("capture".into()).or_default().push(guard(0));
        checks.push(guard(1));
        hooks.entry("restore".into()).or_default().push(guard(2));
        for (f, _, _) in &self.slots {
            let previous = profiles[f].verdict(f);
            let line = rows.iter_mut().find(|r| **r == previous).unwrap();
            *line = format!("Supported\tbank\t{f}\t{DETAIL}");
        }
        rows.push(note);
    }
}

fn guard(phase: usize) -> String {
    let flag = if phase == 2 {
        "UMS.VerifyError"
    } else {
        "UMS.Block"
    };
    let test = if phase == 1 { "runActions && " } else { "" };
    format!(
        r#"if ({test}!UMSB122_Session({phase})) {{ DataTableSetString(true,"{flag}","Invalid player bank binding or gameplay value"); return false; }}"#
    )
}

fn codec(ty: &str) -> (&'static str, &'static str) {
    match ty {
        "int" => ("Int", "I"),
        "fixed" => ("Real", "F"),
        "string" => ("String", "S"),
        "bool" => ("Bool", "B"),
        _ => unreachable!(),
    }
}

pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    let mut count = 0;
    for row in rows
        .iter()
        .filter(|s| s.starts_with("SessionBanks122\tbank\t"))
    {
        let mut parts = row.split('\t').skip(2);
        let mut group = Session::default();
        group.names = parts
            .next()
            .and_then(|s| s.parse().ok())
            .filter(|n| *n > 0)
            .ok_or("Missing bank manifest")?;
        let mut paths = BTreeSet::new();
        for part in parts {
            let mut p = part.split(':');
            let ty = p.next().ok_or("Missing bank value type")?;
            let n = p
                .next()
                .and_then(|s| s.parse().ok())
                .filter(|n| (1..=64).contains(n))
                .ok_or("Bad bank extent")?;
            if ty == "bank" {
                let id = p
                    .next()
                    .and_then(|s| s.parse().ok())
                    .filter(|i| *i <= group.names)
                    .ok_or("Bad bank ordinal")?;
                let f = p.next().ok_or("Missing bank name")?;
                if !paths.insert(f) || !rows.contains(&format!("Supported\tbank\t{f}\t{DETAIL}")) {
                    return Err("Bank slot verdict mismatch".into());
                }
                once(w, &format!("UMS47_bankSave(k,{f});"))?;
                let restore = galaxy!("ReferenceRestore50")
                    .replace("@type", "bank")
                    .replace("@field", f);
                once(w, &restore)?;
                if id == 0 {
                    let setting = p
                        .next()
                        .filter(|v| super::super::handles::ident(v))
                        .ok_or("Missing provider setting")?;
                    let suffix = p
                        .next()
                        .filter(|v| safe_suffix(v))
                        .ok_or("Missing provider suffix")?;
                    group
                        .providers
                        .insert(f.into(), (setting.into(), suffix.into()));
                }
                group.slots.push((f.into(), n, id));
            } else {
                let f = p.next().ok_or("Missing bank game value")?;
                if !matches!(ty, "int" | "fixed" | "string" | "bool")
                    || !paths.insert(f)
                    || !rows.contains(&format!("Supported\t{ty}\t{f}\tNative field transfer"))
                {
                    return Err("Unverified gameplay transfer".into());
                }
                let (op, _) = codec(ty);
                once(w, &format!("UMS_Save{op}(k,{f});"))?;
                once(w, &format!("{f}=UMS_Load{op}(k);"))?;
                group.values.insert((f.into(), ty.into(), n));
            }
        }
        if group.signature().as_ref() != Some(row) {
            return Err("Invalid bank group".into());
        }
        once(w, &group.emit())?;
        for phase in 0..=2 {
            once(w, &guard(phase))?;
        }
        count += 1;
    }
    if count > 1 || w.iter().filter(|&&s| s == "UMSB122_Session").count() != count * 4 {
        return Err("Unexpected bank session guard".into());
    }
    Ok(())
}
