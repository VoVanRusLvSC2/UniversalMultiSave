//! A once-only outer dialog loop can delegate construction of its children
//! to a second, bounded loop. A row is atomic: publish every named child
//! and remember each anonymous sibling at its actual creation point.
use super::{at, declaration, kind, single, words, BTreeMap, Layout, Member, Names, Syntax, Value};

pub(super) struct Site<'a> {
    pub axis: String,
    pub begin: usize,
    pub start: usize,
    pub getter: usize,
    pub finish: usize,
    pub consumers: &'a [Value],
}

pub(in super::super) struct Helper {
    name: String,
    outer: String,
    body: Vec<String>,
    ends: Vec<usize>,
}

pub(super) fn recover(
    syntax: &Syntax<'_>,
    tree: &Value,
    path: &str,
    width: usize,
    mut expected: BTreeMap<String, (String, usize)>,
    imports: &Names,
    site: Site,
) -> Option<Layout> {
    let t = &syntax.items;
    let Site {
        axis,
        begin,
        start,
        getter,
        finish,
        consumers,
    } = site;
    let [consumer] = consumers else { return None };
    let name = consumer.as_str()?;
    let target = path.replace("[i0]", &format!("[{axis}]"));
    let call = getter + 4;
    let next = syntax.closing_token(call + 1)? + 2;
    if width < 2
        || imports.contains(name)
        || t.get(call)?.text != name
        || t.get(call + 1)?.text != "("
        || words(t.get(call..next)?) != format!("{name}({target},{axis});")
    {
        return None;
    }
    super::outer_loop(syntax, begin, start, &axis, width)?;
    if words(t.get(next..finish)?) != "}returntrue;}" {
        super::boundary::adjacent(syntax, tree, imports, next, &axis)?;
    }

    let funcs = tree["functions"].as_array()?;
    let mut defs = funcs.iter().enumerate().filter(|(_, r)| r[2] == name);
    let (id, def) = defs.next()?;
    let calls = tree["calls"].as_array()?;
    let mut uses = calls.iter().filter(|r| r[3] == name);
    if defs.next().is_some() || at(t, &uses.next()?[0])? != call || uses.next().is_some() {
        return None;
    }
    let first = at(t, &def[0])?;
    let end = t.partition_point(|v| v.start < def[1].as_u64().unwrap_or(0) as usize);
    let body = t.get(first..end)?;
    let host = body.get(3)?.text;
    let outer = body.get(6)?.text;
    let literal = format!("\"{name}\"");
    if words(body.get(..9)?) != format!("{name}(int{host},int{outer}){{")
        || t.iter().enumerate().any(|(i, v)| {
            (v.text == name && i != call && (i == 0 || t[i - 1].text != "void"))
                || v.text == literal
        })
    {
        return None;
    }
    let w = &tree["widgets"];
    let mut assignments = BTreeMap::new();
    let mut repeat = None;
    for (field, (_, count)) in &expected {
        let family = declaration(field);
        if !field.contains("[i0][i1].")
            || imports.contains(field.split(['.', '[']).next()?)
            || single(w, "widgetOwners", &family)?[2] != host
        {
            return None;
        }
        let dest = single(w, "assignmentAxes", &family)?;
        let [a, b] = dest[1].as_array()?.as_slice() else {
            return None;
        };
        let inner = b.as_str()?;
        let spec = (inner.to_string(), count.checked_sub(1)?);
        if a != outer || spec.1 == 0 || repeat.as_ref().is_some_and(|r| r != &spec) {
            return None;
        }
        repeat = Some(spec);
        let pos = at(t, &dest[2])?;
        let lhs = field
            .replace("[i0]", &format!("[{outer}]"))
            .replace("[i1]", &format!("[{inner}]"));
        let start = first
            + t.get(first..pos)?
                .iter()
                .rposition(|v| matches!(v.text, ";" | "{"))?
            + 1;
        if words(t.get(start..pos)?) != format!("{lhs}=")
            || assignments.insert(pos, field.clone()).is_some()
        {
            return None;
        }
    }
    let (inner, limit) = repeat?;
    let for_open = body
        .iter()
        .enumerate()
        .skip(9)
        .find(|(_, x)| x.text == "{")?
        .0;
    super::bound(t, &body[..=for_open], &inner, limit)?;
    let loop_body = body.get(for_open + 1..body.len().checked_sub(2)?)?;
    if words(&body[body.len() - 2..]) != "}}"
        || body.iter().filter(|v| v.text == "for").count() != 1
        || body.iter().any(|v| {
            matches!(
                v.text,
                "if" | "switch" | "break" | "continue" | "return" | "do" | "while" | "?"
            )
        })
        || loop_body
            .iter()
            .any(|v| matches!(v.text, "{" | "}" | "&&" | "||"))
        || super::writes_counter(&body[9..], outer)
        || super::writes_counter(&body[9..], host)
        || super::writes_counter(loop_body, &inner)
    {
        return None;
    }

    let mut children = Vec::<Member>::new();
    let mut ends = vec![];
    for c in calls.iter().filter(|r| r[2] == id) {
        let method = c[3].as_str()?;
        let i = at(t, &c[0])?;
        if imports.contains(method) || funcs.iter().any(|r| r[2] == method) {
            return None;
        }
        if let Some(ty) = kind(method) {
            let next = t.partition_point(|v| v.start < c[1].as_u64().unwrap_or(0) as usize);
            if i <= first + for_open
                || !matches!(t[i - 1].text, ";" | "{")
                || t.get(next)?.text != ";"
                || words(t.get(i + 1..i + 4)?) != format!("({host},")
            {
                return None;
            }
            // A delegated caption with writeout needs independent timing.
            if ty == "Label" && t.get(next.checked_sub(4)?)?.text != "false" {
                return None;
            }
            ends.push(next - first);
            children.push(Member {
                kind: ty,
                path: None,
                repeated: true,
                alternate: false,
            });
        } else if method == "DialogControlLastCreated" {
            let last = children.last_mut()?;
            if t[i - 1].text == "=" {
                let field = assignments.remove(&i)?;
                if last.path.is_some()
                    || expected.remove(&field)?.0 != format!("c_triggerControlType{}", last.kind)
                    || words(t.get(i..i + 4)?) != "DialogControlLastCreated();"
                {
                    return None;
                }
                last.path = Some(field);
            } else if t[i - 1].text != "(" || t[i - 2].text != "libNtve_gf_SetDialogItemStyle" {
                return None;
            }
        } else if method == "libNtve_gf_SetDialogItemStyle" {
            if words(t.get(i + 1..i + 6)?) != "(DialogControlLastCreated()," {
                return None;
            }
        } else if !matches!(
            method,
            "StringExternal"
                | "StringToText"
                | "IntToText"
                | "CatalogFieldValueGet"
                | "CatalogFieldValueGetAsInt"
                | "ModI"
                | "Color"
                | "ColorWithAlpha"
                | "PlayerGroupAll"
        ) {
            return None;
        }
    }
    if !assignments.is_empty()
        || !expected.is_empty()
        || children.len() * limit > 128
        || !children.iter().any(|m| m.path.is_none())
    {
        return None;
    }
    let helper = Helper {
        name: name.into(),
        outer: outer.into(),
        body: body.iter().map(|t| t.text.to_owned()).collect(),
        ends,
    };
    Some(Layout {
        owner: path.into(),
        width,
        axis: Some(axis),
        repeat: Some((inner, limit)),
        children,
        markers: vec![],
        helper: Some(helper),
        seats: None,
        rows: None,
        in_script: true,
    })
}

impl Helper {
    pub(in super::super) fn locate(
        &self,
        layout: &Layout,
        src: &Syntax,
        frames: &Syntax,
    ) -> Option<Vec<(usize, String)>> {
        let name = &self.name;
        let axis = layout.axis.as_deref()?;
        let target = layout.owner.replace("[i0]", &format!("[{axis}]"));
        let mut calls = frames.calls(name).filter(|c| c.name == name);
        let call = calls.next()?;
        let start = frames.items[..call.index]
            .iter()
            .rev()
            .skip(1)
            .position(|x| x.text == ";")?;
        if calls.next().is_some()
            || words(frames.items.get(call.index - start - 1..=call.after)?)
                != format!("{target}=DialogLastCreated();{name}({target},{axis});")
        {
            return None;
        }
        let mut defs = src
            .calls(name)
            .filter(|c| c.name == name && src.items.get(c.after).is_some_and(|t| t.text == "{"));
        let i = defs.next()?.index;
        if defs.next().is_some() {
            return None;
        }
        let lowered = src.items.get(i..i + self.body.len())?;
        if !lowered.iter().zip(&self.body).all(|(t, old)| {
            t.text == old
                || ((kind(old).is_some() || old == "libNtve_gf_SetDialogItemStyle")
                    && t.text.strip_prefix("UMSX_") == Some(old.as_str()))
        }) {
            return None;
        }
        let owner = super::super::address(&layout.owner, "Dialog", &self.outer);
        let inner = &layout.repeat.as_ref()?.0;
        let mut markers = vec![];
        for (index, (c, &pos)) in layout.children.iter().zip(&self.ends).enumerate() {
            if c.path.is_none() {
                let key = layout.private(&owner, index, c, inner);
                markers.push((
                    lowered[pos].end,
                    format!(
                        r#" DataTableSetInt(true,"UMS.ordered."+{key},DialogControlLastCreated());"#
                    ),
                ));
            }
        }
        Some(markers)
    }
    pub(in super::super) fn receipt(&self, layout: &Layout) -> String {
        let (inner, limit) = layout.repeat.as_ref().unwrap();
        let columns = layout
            .children
            .iter()
            .map(|m| format!("{}:{}", m.kind, m.path.as_deref().unwrap_or("-")))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "DelegatedRows65\tDialog\t{}\t{}\t{}\t{inner}\t{limit}\t{columns}",
            layout.owner, self.name, self.outer
        )
    }
}
