//! A project manifest is the upper bound for external references. A field
//! populated by a single loader must not accept another profile in that list.
//! The evidence covers handles only. External files always stay live.
use super::{pipeline::Field, Plan, Row};
use crate::packed::{delimiters, tokens, Words};
use std::collections::{BTreeMap, BTreeSet};
pub mod session;

#[derive(Default)]
pub struct Profile {
    declarations: usize,
    origins: BTreeSet<usize>,
    effects: Effects,
    removed: bool,
    alias_removal: bool,
    indirect: bool,
    ambiguous: bool,
    snapshots: BTreeSet<(String, String)>,
    uncaptured: bool,
}

// Count only direct uses of this exact field. Dynamic selectors, repeated sites
// and aliases make this a measure of code, never a list of profile contents.
#[derive(Default)]
struct Effects {
    reads: bool,
    writes: bool,
    literal_reads: usize,
    literal_writes: usize,
    dynamic_reads: usize,
    dynamic_writes: usize,
    saves: usize,
    section_removals: usize,
    key_removals: usize,
}

enum Access {
    Read,
    Set,
    Remove,
}

impl Effects {
    fn keyed(&mut self, tail: Words<'_>, access: Access) {
        // The delimiter table already bounded the outer call. A comma inside
        // a nested expression cannot turn either selector into a literal.
        let literal = match tail {
            [",", section, ",", key, rest @ ..] => {
                let quoted = |s: &str| s.starts_with('"') && s.ends_with('"');
                quoted(section)
                    && quoted(key)
                    && if matches!(access, Access::Set) {
                        matches!(rest, [",", _, ..])
                    } else {
                        rest.is_empty()
                    }
            }
            _ => false,
        };
        let write = !matches!(access, Access::Read);
        self.writes |= write;
        self.reads |= !write;
        self.key_removals += usize::from(matches!(access, Access::Remove));
        let count = match (write, literal) {
            (false, true) => &mut self.literal_reads,
            (false, false) => &mut self.dynamic_reads,
            (true, true) => &mut self.literal_writes,
            (true, false) => &mut self.dynamic_writes,
        };
        *count += 1;
    }

    fn summary(&self) -> String {
        if self.literal_reads
            + self.literal_writes
            + self.dynamic_reads
            + self.dynamic_writes
            + self.saves
            + self.section_removals
            == 0
        {
            return String::new();
        }
        format!(
            " Direct key access sites with literal section and key (reads {}, writes {}), other selectors (reads {}, writes {}). Direct calls to BankKeyRemove ({}), BankSectionRemove ({}) and BankSave ({}).",
            self.literal_reads, self.literal_writes, self.dynamic_reads, self.dynamic_writes,
            self.key_removals, self.section_removals, self.saves
        )
    }
}

impl Profile {
    pub fn ordinal(&self) -> Option<usize> {
        if self.declarations != 1
            || self.ambiguous
            || self.indirect
            || self.removed
            || self.alias_removal
            || self.origins.len() != 1
        {
            return None;
        }
        self.origins.first().copied()
    }

    pub fn verdict(&self, path: &str) -> String {
        let mut detail = vec![];
        if self.ordinal().is_some() {
            detail.push("Literal BankLoad constrained to this field");
        } else {
            detail.push("Project manifest only");
        }
        if self.effects.reads {
            detail.push("profile reads");
        }
        if self.effects.writes {
            detail.push("profile writes");
        }
        if self.removed {
            detail.push("BankRemove can leave an unnamed handle");
        } else if self.alias_removal {
            detail.push("BankRemove on a possible alias");
        }
        if self.indirect {
            detail.push("indirect handle use");
        }
        if self.declarations == 0 {
            detail.push("declaration outside the observed scripts");
        }
        if self.ambiguous || self.origins.len() > 1 {
            detail.push("unresolved or multiple origins");
        }
        format!(
            "Partial\tbank\t{path}\t{}.{} External profile contents remain live.",
            detail.join(", "),
            self.effects.summary()
        )
    }

    fn observe(&mut self, w: Words<'_>, pairs: &[usize], path: Words<'_>, names: &[String]) {
        let Some(&root) = path.first() else {
            self.ambiguous = true;
            return;
        };
        for (i, &word) in w.iter().enumerate() {
            if word != root {
                continue;
            }
            // The array may be a member of a scalar record.
            let record = path.get(1) == Some(&".")
                && i > 0
                && w[i - 1] != "return"
                && w[i - 1].starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
                && (i == 1 || matches!(w[i - 2], ";" | "}" | "{"));
            if (record || (i > 0 && w[i - 1] == "]")) && w.get(i + 1) == Some(&";") {
                self.declarations += 1;
                continue;
            }
            if i > 0 && w[i - 1] == "." {
                self.ambiguous = true;
                continue;
            }
            let mut j = i + 1;
            let mut k = 1;
            let mut index = None;
            while k < path.len() {
                match path[k] {
                    "." if w.get(j) == Some(&".") => {
                        if w.get(j + 1) != path.get(k + 1) {
                            break;
                        }
                        j += 2;
                        k += 2;
                    }
                    "[" if w.get(j) == Some(&"[") && path.get(k + 2) == Some(&"]") => {
                        index = Some(&w[j + 1..pairs[j]]);
                        j = pairs[j] + 1;
                        k += 3;
                    }
                    _ => {
                        self.ambiguous = true;
                        break;
                    }
                }
            }
            if k != path.len() {
                continue;
            }
            let tail = &w[j..];
            if tail.starts_with(&["=", "null", ";"]) {
                continue;
            }
            if tail.starts_with(&["="]) {
                let Some(id) = origin(&w[..i], tail, index, names)
                    .or_else(|| seat_loader(w, i, tail, index, names))
                else {
                    self.ambiguous = true;
                    continue;
                };
                self.origins.insert(id);
                continue;
            }
            if matches!(tail, ["==" | "!=", "null", ..]) {
                continue;
            }
            if i < 2 || w[i - 1] != "(" || !matches!(tail, ["," | ")", ..]) {
                self.indirect = true;
                continue;
            }
            let effects = &mut self.effects;
            let args = &w[j..pairs[i - 1]];
            let op = w[i - 2];
            if matches!(
                op,
                "BankValueGetAsInt"
                    | "BankValueGetAsFixed"
                    | "BankValueGetAsFlag"
                    | "BankValueGetAsText"
                    | "BankValueGetAsString"
                    | "BankSectionExists"
                    | "BankKeyExists"
                    | "BankData"
            ) {
                if let Some(output) = snapshot(w, i, pairs[i - 1], path, index, op) {
                    self.snapshots.insert(output);
                } else {
                    self.uncaptured = true;
                }
            }
            match w[i - 2] {
                "BankRemove" => self.removed = true,
                "BankSave" => {
                    effects.saves += 1;
                    effects.writes = true;
                }
                "BankSectionRemove" => {
                    effects.section_removals += 1;
                    effects.writes = true;
                }
                "BankOptionSet" => effects.writes = true,
                "BankKeyRemove" => effects.keyed(args, Access::Remove),
                "BankValueSetFromFlag"
                | "BankValueSetFromInt"
                | "BankValueSetFromFixed"
                | "BankValueSetFromString"
                | "BankValueSetFromText" => effects.keyed(args, Access::Set),
                "BankKeyCount" => {
                    effects.reads = true;
                    self.uncaptured = true;
                }
                "BankVerify" | "BankSectionExists" | "BankData" => effects.reads = true,
                "BankKeyExists"
                | "BankValueGetAsFlag"
                | "BankValueGetAsInt"
                | "BankValueGetAsFixed"
                | "BankValueGetAsString"
                | "BankValueGetAsText" => effects.keyed(args, Access::Read),
                "BankWait" | "BankPlayer" | "BankName" => (),
                _ => self.indirect = true,
            }
        }
    }
}

// A direct read into a sibling field has a separate, typed in-game
// snapshot. Reject expressions, local caches and changing selectors.
fn snapshot(
    w: Words,
    i: usize,
    close: usize,
    path: Words,
    index: Option<Words>,
    op: &str,
) -> Option<(String, String)> {
    let [root, "[", "i0", "]", ".", _] = path else {
        return None;
    };
    let sub = index?;
    if !matches!(sub,[v] if super::handles::ident(v)) && sub != ["EventPlayer", "(", ")"] {
        return None;
    }
    let start = i.checked_sub(8 + sub.len())?;
    let [base, "[", tail @ .., "]", ".", member, "="] = w.get(start..i - 2)? else {
        return None;
    };
    if base != root
        || tail != sub
        || !super::handles::ident(member)
        || start == 0
        || !matches!(w[start - 1], "{" | "}" | ";")
        || w.get(close + 1) != Some(&";")
    {
        return None;
    }
    let kind = match op {
        "BankValueGetAsInt" => "int",
        "BankValueGetAsFixed" => "fixed",
        _ => return None,
    };
    Some((kind.into(), format!("{root}[i0].{member}")))
}

// Only adjacent statements with an inert subscript can borrow the last bank.
// A call in the subscript or an intervening statement could change the cursor.
fn origin(
    prefix: Words<'_>,
    tail: Words<'_>,
    index: Option<Words<'_>>,
    names: &[String],
) -> Option<usize> {
    let (literal, player) = match tail {
        ["=", "BankLoad", "(", literal, ",", player, ")", ";", ..] => (literal, player),
        ["=", "BankLastCreated", "(", ")", ";", ..] => {
            let [before @ .., "BankLoad", "(", literal, ",", player, ")", ";"] = prefix else {
                return None;
            };
            if !matches!(before.last(), None | Some(&("{" | "}" | ";"))) {
                return None;
            }
            (literal, player)
        }
        _ => return None,
    };
    if index != Some(&[*player][..]) {
        return None;
    }
    let name = literal.strip_prefix('"')?.strip_suffix('"')?;
    names.iter().position(|key| key == name).map(|id| id + 1)
}

// Editor-generated switch on the player parameter. All nonempty cases
// must open the same manifest name for exactly that player. The session
// guard additionally rejects a stale cursor from an unmatched branch.
fn seat_loader(
    w: Words<'_>,
    at: usize,
    tail: Words<'_>,
    index: Option<Words<'_>>,
    names: &[String],
) -> Option<usize> {
    if !tail.starts_with(&["=", "BankLastCreated", "(", ")", ";"]) {
        return None;
    }
    let [.., ";" | "{" | "}", helper, "(", seat, ")", ";"] = &w[..at] else {
        return None;
    };
    if index != Some(&[*seat][..]) {
        return None;
    }
    let mut defs = w.windows(7).enumerate().filter(|(_, r)| {
        r[0] == "void"
            && &r[1] == helper
            && r[2] == "("
            && r[3] == "int"
            && r[5] == ")"
            && r[6] == "{"
    });
    let (begin, head) = defs.next()?;
    if defs.next().is_some() {
        return None;
    }
    let ["int", local, ";", copy, "=", arg, ";", body @ ..] = &w[begin + 7..] else {
        return None;
    };
    let mut rest = body;
    if copy != local || *arg != head[4] {
        return None;
    }
    let mut ids = BTreeSet::new();
    let mut expected = None;
    loop {
        let ["if", "(", test, "==", n, ")", "{", "BankLoad", "(", bank, ",", player, ")", ";", "}", more @ ..] =
            rest
        else {
            return None;
        };
        if test != local || n != player || !ids.insert(n.parse::<u32>().ok()?) {
            return None;
        }
        let name = bank.strip_prefix('"')?.strip_suffix('"')?;
        let id = names.iter().position(|v| v == name)? + 1;
        if expected.replace(id).is_some_and(|prior| prior != id) {
            return None;
        }
        match more {
            ["else", "{", "}", "}", ..] | ["}", ..] => break,
            ["else", next @ ..] => rest = next,
            _ => return None,
        }
    }
    expected
}

pub fn inspect<'a>(
    fields: &[Field],
    names: &[String],
    sources: impl Iterator<Item = &'a str>,
) -> Result<BTreeMap<String, Profile>, String> {
    let mut profiles = BTreeMap::new();
    for field in fields.iter().filter(|field| field.kind == "bank") {
        profiles.insert(
            field.path.clone(),
            Profile {
                ambiguous: field.axes.len() != 1,
                ..Default::default()
            },
        );
    }
    if profiles.is_empty() {
        return Ok(profiles);
    }
    for source in sources {
        let w = tokens(source)?;
        let pairs = delimiters(&w)?;
        let removal = w.windows(2).any(|p| p == ["BankRemove", "("]);
        for (path, profile) in &mut profiles {
            profile.observe(&w, &pairs, &tokens(path)?, names);
            // Removal through another alias can also invalidate this field.
            profile.alias_removal |= removal;
        }
    }
    Ok(profiles)
}

const NOTE: &str = "ProfileSnapshot119\tbank\t";
const BOUND:&str="Checked profile identity and owner. Direct gameplay reads restored through independent numeric fields. External progress remains live.";

fn reader(path: &str, width: usize, fields: &BTreeSet<(String, String)>) -> (String, String) {
    let id = crate::keys::binding_key(path, "bank");
    let mut code=format!("bool UMSB119_{id}(){{int i0=0;string suffix;string k;while(i0<{width}){{suffix=\"_\"+IntToString(i0);");
    for (ty, field) in fields {
        let key = crate::keys::binding_key(field, ty);
        let (kind, prefix) = if ty == "int" {
            ("Int", "I")
        } else {
            ("Real", "F")
        };
        code += &format!(
            r#"k="{key}"+suffix;if(libA55E0401_gf_GuiGet("{prefix}"+k)=="" || {field}!=UMS_Load{kind}(k)){{return false;}}"#
        );
    }
    code += "i0+=1;}return true;}";
    let guard = format!(
        r#"if(!UMSB119_{id}()){{DataTableSetString(true,"UMS.VerifyError","Profile gameplay value mismatch {id}");return false;}}"#
    );
    (code, guard)
}

pub fn link(
    profiles: &BTreeMap<String, Profile>,
    fields: &[Field],
    rows: &mut Vec<String>,
    lines: &mut Vec<String>,
    hooks: &mut super::lifecycle::Hooks,
) {
    let width = |k: &str, p: &str| -> Option<usize> {
        let f = fields.iter().find(|f| f.kind == k && f.path == p)?;
        let [(a, n)] = f.axes.as_slice() else {
            return None;
        };
        (a == "i0").then(|| n.parse().ok()).flatten()
    };
    for (path, profile) in profiles {
        let Some(id) = profile.ordinal() else {
            continue;
        };
        if profile.uncaptured || profile.snapshots.is_empty() || profile.effects.dynamic_reads != 0
        {
            continue;
        }
        let Some(n) = width("bank", path).filter(|n| *n > 0) else {
            continue;
        };
        if !profile.snapshots.iter().all(|(k, f)| {
            width(k, f) == Some(n)
                && rows.contains(&format!("Supported\t{k}\t{f}\tNative field transfer"))
        }) {
            continue;
        }
        let Some(slot) = rows.iter().position(|v| v == &profile.verdict(path)) else {
            continue;
        };
        let (code, guard) = reader(path, n, &profile.snapshots);
        lines.push(code);
        hooks.entry("restore".into()).or_default().push(guard);
        rows[slot] = format!("Supported\tbank\t{path}\t{BOUND}");
        let mut receipt = format!("{NOTE}{path}\t{n}\t{id}");
        for (ty, field) in &profile.snapshots {
            receipt += &format!("\t{ty}:{field}")
        }
        rows.push(receipt);
    }
}

pub fn verify(words: Words, rows: &[String]) -> Result<(), String> {
    use super::handles::once;
    session::verify(words, rows)?;
    let mut seen = BTreeSet::new();
    for record in rows.iter().filter_map(|s| s.strip_prefix(NOTE)) {
        let mut cols = record.split('\t');
        let path = cols.next().ok_or("Missing profile path")?;
        let width = cols
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|n| *n > 0)
            .ok_or("Invalid profile extent")?;
        let id = cols
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|n| *n > 0)
            .ok_or("Invalid profile ordinal")?;
        if !seen.insert(path) || !rows.contains(&format!("Supported\tbank\t{path}\t{BOUND}")) {
            return Err("Invalid profile verdict".into());
        }
        let mut fields = BTreeSet::new();
        for pair in cols {
            let (kind, f) = pair.split_once(':').ok_or("Missing profile cache")?;
            if !matches!(kind, "int" | "fixed")
                || !fields.insert((kind.into(), f.into()))
                || !rows.contains(&format!("Supported\t{kind}\t{f}\tNative field transfer"))
            {
                return Err("Invalid profile field".into());
            }
            let op = if kind == "int" { "Int" } else { "Real" };
            once(words, &format!("UMS_Save{op}(k,{f});"))?;
            once(words, &format!("{f}=UMS_Load{op}(k);"))?;
        }
        if fields.is_empty() {
            return Err("Unbound profile read".into());
        }
        let (code, guard) = reader(path, width, &fields);
        for s in [
            code,
            guard,
            format!("UMS47_bankKey({path})!={id}"),
            format!("UMS47_bankSave(k,{path});"),
            format!("{path}=UMS47_bankLoad(k,{path});"),
            format!("UMS47_bankMatches(k,{path})"),
        ] {
            once(words, &s)?;
        }
    }
    if words.iter().filter(|s| s.starts_with("UMSB119_")).count() != 2 * seen.len() {
        return Err("Unreported profile snapshot".into());
    }
    Ok(())
}

impl Plan {
    pub(super) fn bank_valid(&self, row: &Row) -> String {
        let current = &row.field;
        let generic = format!("UMS47_bankValid(k,{current})");
        match self.bank_ordinals.get(&row.path) {
            Some(id) => format!(
                "({generic} && (UMS_LoadInt(k)==1 || UMS_LoadInt(k)=={}))",
                id + 1
            ),
            None => generic,
        }
    }
    pub(super) fn bound_bank(&self, row: &Row) -> String {
        let v = &row.field;
        let id = self.bank_ordinals[&row.path];
        if row.save() {
            format!(
                r#"if ({v}!=null && UMS47_bankKey({v})!={id}) {{ DataTableSetString(true,"UMS.Block","Unexpected bank identity "+k); return; }}
UMS47_bankSave(k,{v});"#
            )
        } else {
            let valid = self.bank_valid(row);
            let restore = galaxy!("ReferenceRestore50")
                .trim()
                .replace("@type", "bank")
                .replace("@field", v);
            format!(
                r#"if (!{valid}) {{ DataTableSetString(true,"UMS.VerifyError","Invalid bank identity "+k); return; }}
{restore}"#
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::Phase;

    fn profile(code: &str, worker: &str, external: &str) -> Profile {
        let field = Field {
            path: "players[i0].stats".into(),
            kind: "bank".into(),
            axes: vec![("i0".into(), "17".into())],
        };
        inspect(
            &[field],
            &["Other".into(), "Expected".into()],
            [code, worker, external].into_iter(),
        )
        .unwrap()
        .remove("players[i0].stats")
        .unwrap()
    }
    const DECL: &str = "Player[17] players;";
    const LOAD: &str =
        r#"void Run(){ BankLoad("Expected", i); players[i].stats = BankLastCreated(); }"#;

    #[test]
    fn player_switch_checks_every_branch_and_the_cursor_destination() {
        let src = r#"void Open(int p){int v;v=p;if(v==1){BankLoad("Expected",1);}else if(v==2){BankLoad("Expected",2);}else{}}
            void Load(int seat){Open(seat);players[seat].stats=BankLastCreated();}"#;
        assert_eq!(profile(DECL, src, "").ordinal(), Some(2));
        for bad in [
            src.replace("v==1", "v==2"),
            src.replace("players[seat]", "players[other]"),
            src.replacen("Expected", "Other", 1),
        ] {
            assert!(profile(DECL, &bad, "").ordinal().is_none());
        }
    }

    #[test]
    fn exact_origin_survives_sibling_and_null_writes() {
        let source = format!("{DECL} players[i].other = Other(); players[i].stats = null;");
        let p = profile(
            &source,
            LOAD,
            "BankValueGetAsInt(players[f()].stats,s,k); BankSave(players[z].stats);",
        );
        assert_eq!(p.ordinal(), Some(2));
        let note = p.verdict("players[i0].stats");
        assert!(note.starts_with("Partial\tbank\t"));
        assert!(note.contains("profile reads") && note.contains("profile writes"));
        assert!(!note.contains("Expected"));
    }
    #[test]
    fn missing_origin_escaped_parent_or_removal_revokes_guard() {
        for extra in [
            "Read(players[i]);",
            "Take(players[i].stats);",
            "BankRemove(players[i].stats);",
            "BankRemove(alias);",
            "players[i].stats=other;",
            "(players[i].stats)=other;",
            r#"BankLoad("Other",i); players[i].stats=BankLastCreated();"#,
            r#"BankLoad("Expected",i); Use(); players[i].stats=BankLastCreated();"#,
            r#"BankLoad("Expected",i); players[Run()].stats=BankLastCreated();"#,
            "BankLoad(dynamic,i); players[i].stats=BankLastCreated();",
            "Player[17] players;",
        ] {
            assert_eq!(profile(DECL, LOAD, extra).ordinal(), None, "{extra}");
        }
        assert!(profile(DECL, "", "BankRemove(players[i].stats);")
            .verdict("p")
            .contains("BankRemove"));
        assert!(profile(DECL, LOAD, "Use(i,players[i].stats);")
            .verdict("p")
            .contains("indirect"));
        assert_eq!(profile("", LOAD, "").ordinal(), None);
        assert_eq!(
            profile(
                DECL,
                "// BankLoad(\"Expected\",i); players[i].stats=BankLastCreated();",
                ""
            )
            .ordinal(),
            None
        );
    }
    #[test]
    fn array_in_record_still_requires_an_adjacent_load() {
        let field = Field {
            path: "inventory.profiles[i0]".into(),
            kind: "bank".into(),
            axes: vec![("i0".into(), "9".into())],
        };
        for (extra, expected) in [("", Some(1)), ("Refresh();", None)] {
            let code = format!(
                r#"Inventory inventory; BankLoad("Expected", i); {extra} inventory.profiles[i]=BankLastCreated();"#
            );
            let result = inspect(
                std::slice::from_ref(&field),
                &["Expected".into()],
                std::iter::once(code.as_str()),
            )
            .unwrap();
            assert_eq!(result[&field.path].ordinal(), expected);
        }
    }
    #[test]
    fn ordinal_checked_at_capture_preflight_and_before_reopening() {
        let mut p = Plan::default();
        p.bindings.insert("bank".into());
        p.bank_ordinals.insert("profile[i0]".into(), 2);
        let row = |phase| {
            p.row(
                "profile[i0]",
                "bank",
                vec![("i0".into(), "4".into())],
                phase,
            )
            .unwrap()
        };
        let save = row(Phase::Save);
        let guard = p.preflight(&save).unwrap().join("\n");
        assert!(guard.contains(
            "UMS47_bankValid(k,profile[i0]) && (UMS_LoadInt(k)==1 || UMS_LoadInt(k)==3)"
        ));
        let capture = p.statement(&save).unwrap().code;
        assert!(capture.contains("UMS47_bankKey(profile[i0])!=2"));
        let restore = p.statement(&row(Phase::Restore)).unwrap().code;
        assert!(
            restore.find("UMS_LoadInt(k)==3").unwrap() < restore.find("UMS47_bankLoad").unwrap()
        );
        assert!(restore.contains("UMS47_bankMatches(k,profile[i0])"));
    }
    #[test]
    fn direct_return_requires_a_single_manifest_name_and_the_same_inert_player() {
        let direct = r#"players[i].stats = BankLoad("Expected", i);"#;
        assert_eq!(profile(DECL, direct, LOAD).ordinal(), Some(2));
        for other in [
            r#"players[i].stats = BankLoad("Missing", i);"#,
            r#"players[i].stats = BankLoad("Other", i);"#,
            r#"players[i].stats = BankLoad("Expected", j);"#,
            r#"players[Next()].stats = BankLoad("Expected", Next());"#,
            r#"players[i].stats = BankLoad(name, i);"#,
            r#"players[i].stats = Wrap(BankLoad("Expected", i));"#,
            "BankRemove(alias);",
            "Take(players[i]);",
        ] {
            assert_eq!(profile(DECL, direct, other).ordinal(), None, "{other}");
        }
    }

    #[test]
    fn direct_sites_distinguish_dynamic_selectors_without_reporting_names_or_values() {
        let source = r#"
            BankValueGetAsString(players[a(1,2)].stats, "Sec,tion", "Private");
            BankKeyExists(players[i].stats, "Sec,tion", keyFor(i, j));
            BankValueGetAsInt(players[i].stats, section, "Private");
            BankValueSetFromInt(players[i].stats, "Sec,tion", "Private", add(1, 2));
            BankValueSetFromText(players[i].stats, "Sec,tion", "Prefix" + suffix, value);
            BankKeyRemove(players[i].stats, "Sec,tion", "Private");
            BankSectionRemove(players[i].stats, section);
            BankSave(players[i].stats);
            BankSave(players[i].other);
            // BankSave(players[i].stats);
        "#;
        let p = profile(DECL, LOAD, source);
        assert_eq!(p.ordinal(), Some(2));
        let note = p.verdict("p");
        assert!(note.starts_with("Partial\tbank\tp\t"));
        assert!(note.contains("literal section and key (reads 1, writes 2)"));
        assert!(note.contains("other selectors (reads 2, writes 1)"));
        assert!(note.contains("BankKeyRemove (1), BankSectionRemove (1) and BankSave (1)"));
        for private in [
            "Expected", "Private", "Sec,tion", "Prefix", "keyFor", "suffix",
        ] {
            assert!(!note.contains(private));
        }
    }

    #[test]
    fn typed_fallback_cannot_serialize_a_provider_credential() {
        for phase in [Phase::Save, Phase::Restore] {
            assert!(Plan::default()
                .row("libA_gv_password", "string", vec![], phase)
                .is_err());
            assert!(Plan::default()
                .row("libA_gv_passwordHint", "string", vec![], phase)
                .is_ok());
        }
    }
}
