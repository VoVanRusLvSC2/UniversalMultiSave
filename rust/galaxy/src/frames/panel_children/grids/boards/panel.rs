//! Rows containing native panels and template children. Derive the
//! attachment graph from the actual constructor order, including fixed
//! secondary array indices. A relative anchor must precede its dependent.
use super::super::super::variants::call_end;
use super::*;
use source::{match_at, Markers};
mod emit;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Member {
    field: String,
    column: Option<usize>,
    kind: char,
    relative: Option<usize>,
}
impl Member {
    fn path(&self, seat: &str) -> String {
        let mut path = self.field.replace("[i0]", &format!("[{seat}]"));
        if let Some(n) = self.column {
            path = path.replace("[i1]", &format!("[{n}]"));
        }
        path
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Panel {
    prefix: usize,
    suffix: usize,
    items: Vec<Member>,
    pub(super) sizes: Slots,
    groups: BTreeSet<String>,
}

fn group(p: &Program<'_>, name: &str) -> Option<()> {
    let w = p.w;
    let i = single(
        positions(w, &["playergroup", name, "(", "playergroup"])
            .filter(|&j| w.get(j + 9) == Some(&"{")),
    )?;
    let a = w[i + 4];
    let b = w[i + 7];
    let c = *w.get(i + 11)?;
    match_at(w,i,&format!("playergroup {name}(playergroup {a},int {b}){{playergroup {c};{c}=PlayerGroupCopy({a});PlayerGroupRemove({c},{b});return {c};}}"))?;
    Some(())
}

fn artwork(
    p: &Program<'_>,
    mut i: usize,
    owner: &str,
    start: usize,
    edits: &mut Markers,
) -> Option<(usize, usize)> {
    let mut n = 0;
    let w = p.w;
    while bare(*w.get(i)?) == "libNtve_gf_CreateDialogItemImage" {
        let stop = call_end(p, i)?;
        sections::stock_args(p, i, 12)?;
        if w.get(i + 2..i + 4)? != [owner, ","] {
            return None;
        }
        source::expressions(&w[i + 4..stop])?;
        edits.push((
            stop + 1,
            format!(
                "UMSW101_Member({owner},0,{},DialogControlLastCreated());",
                start + n
            ),
        ));
        i = stop + 1;
        if matches!(bare(*w.get(i)?), "DialogControlFadeTransparency" | "Fade") {
            if w.get(i + 2..i + 6)? != ["DialogControlLastCreated", "(", ")", ","] {
                return None;
            }
            let end = call_end(p, i)?;
            source::expressions(&w[i + 6..end])?;
            i = end + 1;
        }
        n += 1;
    }
    Some((i, n))
}

impl Panel {
    fn member(
        &mut self,
        p: &Program<'_>,
        mut i: usize,
        owner: &str,
        axis: &str,
        edits: &mut Markers,
    ) -> Option<usize> {
        let w = p.w;
        let site = self.items.len();
        let kind = if site == 0 {
            i = match_at(
                w,
                i,
                &format!("{}({owner},c_triggerControlTypePanel);", w[i]),
            )?;
            'P'
        } else {
            let parent = self.items.first()?.path(axis);
            let stop = call_end(p, i)?;
            let target = if w.get(i + 2) == Some(&"DialogControlLastCreated") && site == 1 {
                "DialogControlLastCreated()"
            } else {
                &parent
            };
            let mut symbol = None;
            for (name, k) in [("Image", 'I'), ("Label", 'L')] {
                let pattern = format!(
                    r#"{}({target},c_triggerControlType{name},"TriggerDialogFrame/TriggerControl{name}Template");"#,
                    w[i]
                );
                if match_at(w, i, &pattern) == Some(stop + 1) {
                    symbol = Some(k);
                }
            }
            i = stop + 1;
            symbol?
        };
        let mut relative = None;
        let mut flags = 0;
        loop {
            let op = bare(*w.get(i)?);
            let bit = match op {
                "DialogControlSetSize" => 1,
                "DialogControlSetPosition" | "DialogControlSetPositionRelative" => 2,
                "libNtve_gf_SetDialogItemImage" if kind == 'I' => 4,
                "libNtve_gf_SetDialogItemText" if kind == 'L' => 4,
                "libNtve_gf_SetDialogItemImageType" if kind == 'I' => 8,
                "libNtve_gf_SetDialogItemStyle" if kind == 'L' => 8,
                "libNtve_gf_SetDialogItemColor"
                | "DialogControlSetVisible"
                | "DialogControlFadeTransparency"
                | "Fade" => 0,
                _ => break,
            };
            let stop = call_end(p, i)?;
            if flags & bit != 0
                || w.get(i + 2..i + 6)? != ["DialogControlLastCreated", "(", ")", ","]
            {
                return None;
            }
            if bit == 1 || bit == 2 {
                let pos = match_at(w, i + 6, "PlayerGroupAll(),")?;
                if !w.get(pos)?.starts_with("c_anchor") && bit == 2 {
                    return None;
                }
                if op == "DialogControlSetPositionRelative" {
                    let target = pos + 2;
                    relative = Some(single(self.items.iter().enumerate().skip(1).filter_map(
                        |(j, m)| match_at(w, target, &format!("{},", m.path(axis))).map(|_| j),
                    ))?);
                }
            }
            for pair in w.get(i + 6..stop)?.windows(2) {
                if pair[1] == "("
                    && identifier(pair[0])
                    && !matches!(
                        bare(pair[0]),
                        "PlayerGroupAll"
                            | "PlayerGroupSingle"
                            | "Color"
                            | "IntToText"
                            | "StringExternal"
                            | "StringToText"
                            | "TextWithColor"
                            | "PlayerName"
                            | "PlayerGetColorIndex"
                            | "libNtve_gf_ConvertPlayerColorToColor"
                    )
                {
                    if !pair[0].starts_with("gf_") {
                        return None;
                    }
                    self.groups.insert(pair[0].into());
                }
            }
            flags |= bit;
            i = stop + 1;
        }
        if flags != if site == 0 { 3 } else { 15 }
            || !identifier(*w.get(i)?)
            || w.get(i + 1..i + 4)? != ["[", axis, "]"]
        {
            return None;
        }
        let mut field = format!("{}[i0]", w[i]);
        i += 4;
        let column = if w.get(i) == Some(&"[") {
            if site == 0 || w.get(i + 2) != Some(&"]") {
                return None;
            }
            field.push_str("[i1]");
            i += 3;
            Some(w[i - 2].parse::<usize>().ok()?)
        } else {
            None
        };
        let next = match_at(w, i, "=DialogControlLastCreated();")?;
        if self
            .items
            .iter()
            .any(|m| m.field == field && m.column == column)
        {
            return None;
        }
        self.items.push(Member {
            field,
            column,
            kind,
            relative,
        });
        edits.push((
            next,
            format!("UMSW101_Member({owner},{axis},{site},DialogControlLastCreated());"),
        ));
        Some(next)
    }
}

pub(super) fn analyze(
    p: &Program<'_>,
    owner: &str,
    raw: bool,
    packed: bool,
    aliases: &Slots,
    controls: &Slots,
    sizes: &Slots,
    borrowed: &Callbacks,
) -> Option<(Board, Markers)> {
    let w = p.w;
    let at = single(positions(
        w,
        &[owner, "=", "DialogLastCreated", "(", ")", ";"],
    ))?;
    let create = p.pairs[at.checked_sub(2)?].checked_sub(1)?;
    if bare(w[create]) != "DialogCreate" || call_end(p, create)? + 1 != at {
        return None;
    }
    source::expressions(&w[create + 2..at - 2])?;
    let name = *w.get(at + 6)?;
    let slot = w.get(at + 8)?.parse::<usize>().ok()?;
    let alias = format!("{name}[i0]");
    if slot >= *aliases.get(&alias)? {
        return None;
    }
    let mut panel = Panel::default();
    let mut edits = vec![(at + 6, format!("UMSW101_Panel({owner},{name}[{slot}]);"))];
    let first = match_at(
        w,
        at + 6,
        &format!("{name}[{slot}]=DialogLastCreated(); DialogSetImageVisible({owner},false);"),
    )?;
    let (mut i, n) = artwork(p, first, owner, 0, &mut edits)?;
    panel.prefix = n;
    let copy = if w.get(i + 1) == Some(&"=") && w.get(i + 2) == Some(&"-") {
        let axis = w[i];
        if !identifier(axis) {
            return None;
        }
        i = match_at(w, i, &format!("{axis}=-1;"))?;
        Some(axis)
    } else {
        None
    };
    let group_name = *w.get(i)?;
    let index = *w.get(i + 6)?;
    if !identifier(group_name) || !identifier(index) || group_name == index {
        return None;
    }
    let top=match_at(w,i,&format!("{group_name}=PlayerGroupActive();{index}=-1;while(true){{{index}=PlayerGroupNextPlayer({group_name},{index});if({index}<0){{break;}}"))?;
    let close = p.pairs[i + 15];
    let (axis, mut j) = if let Some(axis) = copy {
        (axis, match_at(w, top, &format!("{axis}={index};"))?)
    } else {
        (index, top)
    };
    edits.push((j, format!("UMSW101_Row({owner},{axis});")));
    if bare(*w.get(j)?) != "DialogControlCreate" {
        return None;
    }
    j = panel.member(p, j, owner, axis, &mut edits)?;
    while bare(*w.get(j)?) == "DialogControlCreateInPanelFromTemplate" {
        j = panel.member(p, j, owner, axis, &mut edits)?;
    }
    if !(2..=32).contains(&panel.items.len()) || j > close {
        return None;
    }
    // Loop tail may update integer offsets, never create new children.
    if !source::sequence(p, j, close, owner, axis, &mut edits)?.is_empty() {
        return None;
    }
    let (stop, n) = artwork(p, close + 1, owner, panel.prefix, &mut edits)?;
    panel.suffix = n;
    if panel.prefix + n > 24
        || w.get(stop..stop + 4)? != ["return", "true", ";", "}"]
        || p.pairs[p.pairs[shapes::enter(p, at)? + 2] + 1] != stop + 3
    {
        return None;
    }
    if raw || packed {
        for g in &panel.groups {
            group(p, g)?;
        }
    }
    let width = *controls.get(&panel.items.first()?.field)?;
    if !(2..=17).contains(&width) {
        return None;
    }
    let mut columns = BTreeSet::new();
    for m in &panel.items {
        if controls.get(&m.field) != Some(&width) {
            return None;
        }
        if let Some(index) = m.column {
            let limit = *sizes.get(&m.field)?;
            if limit > 32 || index >= limit {
                return None;
            }
            panel.sizes.insert(m.field.clone(), limit);
        }
        columns.insert(m.field.clone());
    }
    let b = Board {
        owner: owner.into(),
        alias,
        slot,
        width,
        columns,
        layouts: BTreeMap::new(),
        panel: Some(panel),
    };
    if raw {
        source::access(p, &b, &[(at, stop)], 0, borrowed)?;
    }
    Some((b, edits))
}
