//! Independently locate constructor and listener sites in the packed script.
//! Workers may have changed line numbers or moved the callback action body.
use super::*;

fn parse(row: &str) -> Option<Grid> {
    let fields = row.split('\t').collect::<Vec<_>>();
    let [_, "Dialog", window, names, shapes, events, trace] = fields.as_slice() else {
        return None;
    };
    let mut cells = Cells::new();
    for spec in names.split(',').filter(|s| !s.is_empty()) {
        let cols = spec.split(':').collect::<Vec<_>>();
        let [path, kind, n] = cols.as_slice() else {
            return None;
        };
        let count = n.parse().ok()?;
        if !(1..=48).contains(&count)
            || cells
                .insert(path.to_string(), (kind.chars().next()?, count))
                .is_some()
        {
            return None;
        }
    }
    let size = cells.values().map(|(_, n)| *n).sum::<usize>();
    let choice = if let Some(spec) = shapes.strip_prefix("rows:") {
        let mut parts = spec.split(':');
        Some(Choice {
            pairs: parts.next()?.parse().ok()?,
            first: parts.next()?.parse().ok()?,
            end: parts.next()?.parse().ok()?,
        })
    } else {
        None
    };
    let mut layouts = BTreeMap::new();
    for spec in shapes.split(',').filter(|_| choice.is_none()) {
        let (key, value) = spec.split_once(':')?;
        if trace.starts_with("menu:") {
            if !matches!(key, "B" | "L" | "I" | "G")
                || value.is_empty()
                || size > menus::TAGS.len()
                || layouts.insert(key.to_owned(), value.to_owned()).is_some()
            {
                return None;
            }
            continue;
        }
        let valid = if size == 0 && !window.contains('[') {
            key == "L" && value == "A" && trace.starts_with("cursor:")
        } else if size == 0 {
            value == if key == "-" { "-" } else { "+" }
        } else {
            value.len() == size
        };
        if !valid || key.len() > if size == 0 { 96 } else { 24 } || !key.is_ascii() {
            return None;
        }
        if key != "-"
            && !key
                .bytes()
                .all(|c| b"IBLM".contains(&c) || c == b'E' && !window.contains('['))
        {
            return None;
        }
        let mut used = BTreeSet::new();
        for (c, &expected) in value
            .bytes()
            .zip(cells.values().flat_map(|(k, n)| std::iter::repeat_n(k, *n)))
        {
            if c == b'-' {
                continue;
            }
            if !used.insert(c)
                || *key.as_bytes().get(c.checked_sub(b'A')? as usize)? != expected as u8
            {
                return None;
            }
        }
        layouts.insert(key.to_owned(), value.to_owned());
    }
    let mut listeners = BTreeSet::new();
    for spec in events.split(',').filter(|s| !s.is_empty()) {
        let cols = spec.split(':').collect::<Vec<_>>();
        let [t, c, i] = cols.as_slice() else {
            return None;
        };
        listeners.insert((t.to_string(), c.to_string(), i.parse().ok()?));
    }
    let g = Grid {
        choice,
        window: window.to_string(),
        cells,
        shapes: layouts,
        listeners,
        patterns: trace.split(';').map(String::from).collect(),
    };
    (g.note() == row).then_some(g)
}

fn click(p: &Program<'_>, g: &Grid) -> Option<()> {
    let (b, (_, width)) = g.cells.iter().find(|(_, (k, _))| *k == 'B')?;
    for (t, c, i) in &g.listeners {
        if i >= width {
            return None;
        }
        p.listener(t, c)?;
        let (_, start) = p.body(c)?;
        let callback = &p.w[start + 1..p.pairs[start]];
        let mut actions = callback
            .windows(4)
            .filter(|s| s[0].starts_with("UMSX_Action") && s[1..] == ["(", ")", ";"]);
        let body = if let Some(action) = actions.next() {
            if actions.next().is_some() {
                return None;
            }
            let (_, a) = p.body(action[0])?;
            &p.w[a + 1..p.pairs[a]]
        } else {
            callback
        };
        let target = b
            .replace("[i0]", "[EventPlayer()]")
            .replace("[i1]", &format!("[{i}]"));
        check::once(body, &format!("EventDialogControl()=={target}")).ok()?;
    }
    Some(())
}

pub(in super::super) fn verify(w: Words, rows: &[String]) -> Result<usize, String> {
    let entries = rows
        .iter()
        .filter(|s| s.split('\t').next() == Some(TAG))
        .collect::<Vec<_>>();
    delayed::verify(w, rows)?;
    sequence::verify(w, rows)?;
    let suspended = suspended::verify(w, rows)?;
    let portraits = portrait::verify(w, rows)?;
    let boards = boards::verify(w, rows)?;
    if entries.is_empty() && !suspended && !portraits && !boards {
        if w.iter().any(|t| {
            cursor::reserved(t)
                || t.starts_with("UMSW77_")
                || t.starts_with("UMSF77_")
                || t.starts_with("UMSW90_")
                || t.starts_with("UMSW95_")
                || t.starts_with("UMSF95_")
        }) {
            return Err("Missing grid receipt".into());
        }
        return Ok(0);
    }
    for text in [FORWARD, OBSERVE, GRID] {
        check::once(w, text)?;
    }
    let full = Program::parse(w)?;
    let mut at = vec![];
    let mut clean = vec![];
    let mut marks = BTreeSet::new();
    let mut i = 0;
    while i < w.len() {
        if i > 0
            && w[i - 1] == ";"
            && matches!(
                w[i],
                "UMSW77_Open"
                    | "UMSW77_Add"
                    | "UMSW77_Close"
                    | "UMSW90_End"
                    | "UMSW90_Bind"
                    | "UMSW90_Empty"
                    | "UMSW95_Push"
                    | "UMSW95_Item"
                    | "UMSW95_Add"
            )
        {
            let end =
                super::super::variants::call_end(&full, i).ok_or("Malformed grid publication")?;
            marks.insert(i);
            i = end + 1;
        } else {
            at.push(i);
            clean.push(w[i]);
            i += 1;
        }
    }
    let p = Program::parse(&clean)?;
    let mut observer_calls = BTreeMap::<&str, usize>::new();
    let mut layered = BTreeMap::new();
    let mut cursors = cursor::Frames::default();
    for line in entries {
        let g = parse(line).ok_or("Invalid grid receipt")?;
        let e = if g.layered() && g.cells.is_empty() {
            let proof = cursor::analyze(&p, &g.window, false, true).ok_or("Changed wait cursor")?;
            if proof.shapes != g.shapes
                || !g.listeners.is_empty()
                || g.choice.is_some()
                || !cursors.record(&p, &proof, &g.window)
            {
                return Err("Invalid wait cursor shape or worker".into());
            }
            proof
        } else if g.layered() {
            let analyze = if g.menu() {
                menus::analyze
            } else {
                layers::analyze
            };
            let (cells, proof) =
                analyze(&p, &g.window, false, true).ok_or("Changed layered constructors")?;
            if cells != g.cells
                || proof.shapes != g.shapes
                || !g.listeners.is_empty()
                || g.choice.is_some()
            {
                return Err("Changed layered layout or bindings".into());
            }
            proof
        } else if g.indexed() {
            let proof = indexed::analyze(&p, &g.window, &g.cells, false, true)
                .ok_or("Changed indexed section")?;
            if proof.choice != g.choice || proof.listeners != g.listeners {
                return Err("Changed column bounds or listener".into());
            }
            proof
        } else if g.cells.is_empty() {
            let mut proof =
                sections::analyze(&p, &g.window, false, true).ok_or("Changed anonymous panel")?;
            proof.shapes.insert("-".into(), "-".into());
            if proof.shapes != g.shapes || !g.listeners.is_empty() {
                return Err("Changed anonymous layouts".into());
            }
            proof
        } else {
            click(&p, &g).ok_or("Changed grid listener")?;
            shapes::analyze(&p, &g.window, &g.cells, false).ok_or("Changed grid constructor")?
        };
        if e.patterns != g.patterns {
            return Err(format!("Changed grid paths or listener {}", g.window));
        }
        for (_, f) in &e.renames {
            *observer_calls.entry(*f).or_default() += 1;
        }
        for (i, text) in e.edits {
            let target = at[i] + 1;
            if !marks.remove(&target) || !w[target..].starts_with(&tokens(&text)?) {
                return Err("Missing grid publication".into());
            }
            if w[target].starts_with("UMSW90_") || w[target].starts_with("UMSW95_") {
                *observer_calls.entry(w[target]).or_default() += 1;
            }
        }
        check::once(w, &g.table())?;
        if g.layered() {
            if layered.insert(g.window.clone(), g).is_some() {
                return Err("Duplicate layer owner".into());
            }
            continue;
        }
        let key = crate::keys::binding_key(&g.window, "Dialog");
        for text in [g.capture(0), g.capture(1), g.capture(2), g.restore()] {
            let second = if g.indexed() {
                r#"+"_"+IntToString(i1)"#
            } else {
                ""
            };
            check::once(
                w,
                &format!(r#"k="{key}"+"_"+IntToString(i0){second}; {text}"#),
            )?;
        }
    }
    let mut templates = vec![];
    cursors.verify(&p)?;
    if !cursors.helper().is_empty() {
        templates.push(cursors.helper());
    }
    let history = layers::history(&layered);
    if let Some((_, first)) = layered.first_key_value() {
        templates.extend([
            layers::FORWARD,
            layers::OBSERVE,
            history.as_deref().ok_or("Missing layer history")?,
        ]);
        let key = crate::keys::binding_key(&first.window, "Dialog");
        for text in [
            first.capture(0),
            first.capture(1),
            first.capture(2),
            first.restore(),
        ] {
            check::once(w, &format!(r#"k="{key}"; {text}"#))?;
        }
        if w.iter().filter(|&&s| s == "UMSF95_Layers").count() != 5 {
            return Err("Unexpected layer transaction".into());
        }
    } else if w
        .iter()
        .any(|t| t.starts_with("UMSW95_") || t.starts_with("UMSF95_"))
    {
        return Err("Missing layered grid receipt".into());
    }
    if observer_calls.keys().any(|s| s.starts_with("UMSW90_")) {
        templates.extend([sections::FORWARD, sections::OBSERVE]);
        if observer_calls.contains_key("UMSW90_Button") {
            templates.extend([indexed::FORWARD, indexed::OBSERVE]);
        }
    }
    let observer = |s: &&str| s.starts_with("UMSW90_") || s.starts_with("UMSW95_");
    for text in templates {
        check::once(w, text)?;
        for f in tokens(text)?.into_iter().filter(observer) {
            *observer_calls.entry(f).or_default() += 1;
        }
    }
    for f in w.iter().copied().filter(observer) {
        let count = observer_calls
            .get_mut(f)
            .ok_or("Unexpected section observer")?;
        *count = count.checked_sub(1).ok_or("Duplicate section observer")?;
    }
    if observer_calls.values().any(|&count| count != 0) {
        return Err("Missing section observer".into());
    }
    if !marks.is_empty() {
        return Err("Unexpected grid publication".into());
    }
    Ok(1)
}
