//! A replaced scalar dialog is also published into a menu array. Every
//! constructor creates a fixed prefix, then iterates active players. The
//! labels may belong to teams in one branch and to players in another.
use super::*;
use crate::keys::binding_key;

mod panel;
mod source;
const OBSERVE: &str = galaxy!("RosterPublish101");
pub const RUNTIME: &str = galaxy!("RosterSurface101");
const PUBLISH_PANEL: &str = galaxy!("RosterPublish103");
pub const PANEL: &str = galaxy!("RosterSurface103");
const TAG: &str = "Roster101";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Layout {
    prefix: String,
    row: String,
    // Source field and literal index -> site, or field -> offset in row.
    fixed: BTreeMap<(String, usize), usize>,
    indexed: BTreeMap<String, usize>,
}

impl Layout {
    fn mode(&self) -> String {
        format!("{}_{}", self.prefix, self.row)
    }
    fn fields(&self) -> impl Iterator<Item = &str> {
        self.fixed
            .keys()
            .map(|(f, _)| f.as_str())
            .chain(self.indexed.keys().map(String::as_str))
    }
    fn site(&self, field: &str) -> String {
        if let Some(offset) = self.indexed.get(field) {
            return format!(
                "if (umsRow101>=0) {{ umsSite101={}+umsRow101*{}; }}",
                self.prefix.len() + offset,
                self.row.len()
            );
        }
        let mut lines = String::new();
        for ((path, i), site) in &self.fixed {
            if path == field {
                lines += &format!("if (umsIndex101=={i}) {{ umsSite101={site}; }} ");
            }
        }
        lines
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    pub owner: String,
    pub alias: String,
    pub slot: usize,
    width: usize,
    layouts: BTreeMap<String, Layout>,
    columns: BTreeSet<String>,
    panel: Option<panel::Panel>,
}

impl Board {
    pub fn nested(&self) -> bool {
        self.panel.is_some()
    }
    pub fn fields(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.owner.as_str()).chain(self.columns.iter().map(String::as_str))
    }
    fn key(&self) -> String {
        binding_key(&self.owner, "Dialog")
    }
    fn mirror(&self) -> String {
        self.alias.replace("[i0]", &format!("[{}]", self.slot))
    }
    pub fn note(&self) -> String {
        format!(
            "{TAG}\tDialog\t{}\t{}\t{}\t{}\t{}",
            self.owner,
            self.alias,
            self.slot,
            self.width,
            self.columns
                .iter()
                .map(|f| match self.panel.as_ref().and_then(|p| p.sizes.get(f)) {
                    Some(n) => format!("{f}:{n}"),
                    None => f.clone(),
                })
                .collect::<Vec<_>>()
                .join(",")
        )
    }
    pub fn call(&self, phase: u8) -> String {
        let abort = if phase == 1 || phase == 2 {
            "return false;"
        } else {
            "return;"
        };
        format!("if (!UMSF101_Board{}(k,{phase})) {{ {abort} }}", self.key())
    }
    pub fn helper(&self) -> String {
        if let Some(panel) = &self.panel {
            return panel.helper(self);
        }
        let key = self.key();
        let owner = &self.owner;
        let mirror = self.mirror();
        let width = self.width;
        let mut select = String::new();
        for (mode, layout) in &self.layouts {
            select += &format!(
                r#"
    else if (umsMode101=="{mode}") {{ umsPrefix101="{}"; umsPattern101="{}"; }}"#,
                layout.prefix, layout.row
            );
        }
        let mut columns = String::new();
        for field in &self.columns {
            let actual = field.replace("[i0]", "[umsIndex101]");
            columns += "\n        umsSite101=-1;";
            for (mode, layout) in &self.layouts {
                let set = layout.site(field);
                if !set.is_empty() {
                    columns += &format!("\n        if (umsMode101==\"{mode}\") {{ {set} }}");
                }
            }
            // No symbolic lookup for a retired control. Discard its stale
            // integer only when every use outside the constructor is a
            // receiver of a write-only setter, as checked by source::access.
            columns += &format!(
                r#"
        umsValue101=UMSF101_Cell({owner},umsSite101);
        if (umsPhase101==3) {{ {actual}=umsValue101; }}
        else if ({actual}!=umsValue101 && (umsSite101>=0 || umsPhase101!=0 || !UMSF101_Retired({actual},{owner}))) {{
            return UMSF75_Error(umsKey101,umsPhase101,"roster binding");
        }}"#
            );
        }
        format!(
            r#"bool UMSF101_Board{key}(string umsKey101,int umsPhase101) {{
    string umsMode101=UMSF101_Mode(umsKey101,{owner},umsPhase101);
    string umsSeats101=UMSF101_Rows(umsKey101,{owner},umsPhase101);
    string umsPrefix101;
    string umsPattern101;
    int umsIndex101=0;
    int umsRow101;
    int umsSite101;
    int umsValue101;
    if (umsMode101=="-") {{ umsPrefix101=""; umsPattern101=""; }}{select}
    else {{ return UMSF75_Error(umsKey101,umsPhase101,"unknown roster"); }}
    if (umsPhase101==3) {{
        {owner}=UMSF101_Replace(umsKey101,{owner},umsMode101,umsSeats101);
        if (DataTableGetString(true,"UMS.VerifyError")!="") {{ return false; }}
        {mirror}={owner};
    }}
    else if (!UMSF101_Layout(umsKey101,{owner},{mirror},umsPhase101,umsMode101,umsSeats101,umsPrefix101,umsPattern101,{width})) {{ return false; }}
    if (umsPhase101==1) {{ return true; }}
    while (umsIndex101<{width}) {{
        umsRow101=UMSF101_Row(umsSeats101,umsIndex101);{columns}
        umsIndex101+=1;
    }}
    return true;
}}"#
        )
    }
}

fn special(s: &str) -> bool {
    s.starts_with("UMSW101_") || s.starts_with("UMSF101_") || s.starts_with("UMSF103_")
}

pub type Slots = BTreeMap<String, usize>;
pub type Callbacks = BTreeSet<(String, String)>;
pub fn install(
    frames: &mut String,
    source: &str,
    owners: &BTreeSet<String>,
    aliases: &Slots,
    controls: &Slots,
    sizes: &Slots,
    borrowed: &Callbacks,
    shared: bool,
    grid: bool,
) -> Result<Vec<Board>, String> {
    if owners.is_empty()
        || aliases.is_empty()
        || controls.is_empty()
        || !frames.contains("PlayerGroupNextPlayer")
    {
        return Ok(vec![]);
    }
    let words = tokens(source.trim_start_matches('\u{feff}'))?;
    if words
        .iter()
        .any(|t| special(t) || matches!(*t, "DialogDestroyAll" | "DialogControlDestroyAll"))
    {
        return Ok(vec![]);
    }
    let raw = Program::parse(&words)?;
    let names = positions(&words, &["=", "DialogLastCreated", "(", ")", ";"])
        .filter_map(|i| {
            let owner = *words.get(i.checked_sub(1)?)?;
            (owners.contains(owner) && words.get(i + 6) == Some(&"[")).then_some(owner)
        })
        .collect::<BTreeSet<_>>();
    let mut candidates = vec![];
    for owner in names {
        if let Some((board, _)) =
            source::analyze(&raw, owner, true, aliases, controls).or_else(|| {
                panel::analyze(&raw, owner, true, false, aliases, controls, sizes, borrowed)
            })
        {
            candidates.push(board);
        }
    }
    if candidates.is_empty() {
        return Ok(vec![]);
    }
    let syntax = Syntax::parse(frames)?;
    let w = syntax.items.iter().map(|t| t.text).collect::<Vec<_>>();
    let p = Program::parse(&w)?;
    let mut boards = vec![];
    let mut used = BTreeSet::new();
    let mut changes = vec![];
    for board in candidates {
        let proof = if board.nested() {
            panel::analyze(
                &p,
                &board.owner,
                false,
                false,
                aliases,
                controls,
                sizes,
                borrowed,
            )
        } else {
            source::analyze(&p, &board.owner, false, aliases, controls)
        };
        let Some((matched, markers)) = proof else {
            continue;
        };
        if board != matched
            || board.fields().any(|f| used.contains(f))
            || used.contains(&board.mirror())
        {
            continue;
        }
        used.extend(board.fields().map(str::to_string));
        used.insert(board.mirror());
        changes.extend(
            markers
                .into_iter()
                .map(|(i, line)| (i, i, format!("\n    {line}\n    "))),
        );
        boards.push(board);
    }
    if !boards.is_empty() {
        let mut observe = OBSERVE.to_string();
        if boards.iter().any(Board::nested) {
            observe.push('\n');
            observe.push_str(PUBLISH_PANEL);
        }
        *frames = extend_workers(frames, &syntax, changes, &observe, shared, grid)?;
    }
    Ok(boards)
}

// Strip only the observer calls. Re-derive each constructor, its two
// branch layouts and every marker offset from the linked script.
pub(super) fn verify(w: Words, rows: &[String]) -> Result<bool, String> {
    let entries = rows
        .iter()
        .filter(|l| l.split('\t').next() == Some(TAG))
        .collect::<Vec<_>>();
    if entries.is_empty() {
        if w.iter().any(|s| special(s)) {
            return Err("Missing roster evidence".into());
        }
        return Ok(false);
    }
    for body in [OBSERVE, RUNTIME] {
        check::once(w, body)?;
    }
    let pairs = delimiters(w)?;
    let mut marks = BTreeMap::new();
    let mut clean = vec![];
    let mut i = 0;
    while i < w.len() {
        if i > 0 && w[i].starts_with("UMSW101_") && w[i - 1] != "void" {
            let end = pairs.get(i + 1).copied().unwrap_or_default() + 2;
            if end <= i + 3
                || w.get(end - 1) != Some(&";")
                || marks.insert(clean.len(), &w[i..end]).is_some()
            {
                return Err("Malformed roster marker".into());
            }
            i = end;
        } else {
            clean.push(w[i]);
            i += 1;
        }
    }
    let p = Program::parse(&clean)?;
    let mut aliases = BTreeMap::<String, BTreeSet<usize>>::new();
    let mut expected = 0;
    let runtime = |s: &&str| s.starts_with("UMSF101_") || s.starts_with("UMSF103_");
    let count = |src: &str| tokens(src).map(|v| v.into_iter().filter(runtime).count());
    let mut nested = false;
    let mut retired = false;
    expected += count(RUNTIME)?;
    for line in entries {
        let cols = line.split('\t').collect::<Vec<_>>();
        let [_, "Dialog", owner, alias, slot, width, fields] = cols.as_slice() else {
            return Err("Malformed roster receipt".into());
        };
        let slot = slot.parse::<usize>().map_err(|_| "Invalid alias slot")?;
        let width = width.parse().map_err(|_| "Invalid roster width")?;
        let mut columns = Slots::new();
        let mut sizes = Slots::new();
        for field in fields.split(',') {
            let path = if let Some((f, n)) = field.split_once(':') {
                sizes.insert(f.to_owned(), n.parse().map_err(|_| "Invalid panel extent")?);
                f
            } else {
                field
            };
            columns.insert(path.into(), width);
        }
        let allowed = BTreeMap::from([(
            alias.to_string(),
            slot.checked_add(1).ok_or("Alias slot overflow")?,
        )]);
        let (b, edits) = source::analyze(&p, owner, false, &allowed, &columns)
            .or_else(|| {
                panel::analyze(
                    &p,
                    owner,
                    false,
                    true,
                    &allowed,
                    &columns,
                    &sizes,
                    &BTreeSet::new(),
                )
            })
            .ok_or_else(|| format!("Changed roster {owner}"))?;
        nested |= b.nested();
        retired |= !b.nested();
        if b.note() != *line || !aliases.entry(b.alias.clone()).or_default().insert(slot) {
            return Err("Conflicting roster evidence".into());
        }
        for (i, marker) in edits {
            if marks.remove(&i) != Some(tokens(&marker)?.as_slice()) {
                return Err(format!("Missing roster marker {marker}"));
            }
        }
        let body = b.helper();
        check::once(w, &body)?;
        expected += count(&body)?;
        for phase in 0..=3 {
            check::once(w, &format!("k=\"{}\"; {}", b.key(), b.call(phase)))?;
            expected += 1;
        }
    }
    if retired {
        check::once(w, galaxy!("RetainDialog"))?;
    }
    if nested {
        check::once(w, PUBLISH_PANEL)?;
        check::once(w, PANEL)?;
        expected += count(PANEL)?;
    }
    for (alias, slots) in aliases {
        let prefix = format!(
            r#"{}k="{}"+"_"+IntToString(i0);"#,
            crate::transfer::window_slots::skip_mirrors(&slots),
            binding_key(&alias, "Dialog")
        );
        let permanent = rows.contains(&format!("StartupRoot50\tDialog\t{alias}"));
        if permanent {
            let tag = format!("StartupPresence50\tDialog\t{alias}\t");
            let cells = rows
                .iter()
                .find_map(|r| r.strip_prefix(&tag))
                .and_then(|mask| crate::transfer::window_slots::grid_slots(&alias, mask))
                .ok_or_else(|| format!("Missing menu occupancy {alias}"))?;
            let base = alias.strip_suffix("[i0]").ok_or("Malformed menu alias")?;
            let mut required: BTreeSet<_> = cells.iter().map(|c| c[0]).collect();
            for i in positions(p.w, &[base, "["]) {
                if p.w.get(i + 3..i + 9) != Some(&["]", "=", "DialogLastCreated", "(", ")", ";"]) {
                    continue;
                }
                let slot = p.w[i + 2]
                    .parse::<usize>()
                    .map_err(|_| "Variable menu destination")?;
                if slots.contains(&slot) {
                    continue;
                }
                if !required.remove(&slot)
                    || i < 2
                    || !p.w[..i].ends_with(&[")", ";"])
                    || p.pairs[i - 2].checked_sub(1).and_then(|pos| p.w.get(pos))
                        != Some(&"DialogCreate")
                {
                    return Err(format!("Unexpected menu publication {base}[{slot}]"));
                }
            }
            if !required.is_empty() {
                return Err(format!("Incomplete menu publication {alias}"));
            }
        }
        if positions(w, &tokens(&prefix)?).count() != 5 + usize::from(permanent) {
            return Err(format!("Unprotected menu alias {alias}"));
        }
    }
    if !marks.is_empty() || w.iter().copied().filter(runtime).count() != expected {
        return Err("Unexpected roster operations".into());
    }
    Ok(true)
}
