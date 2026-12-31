//! Independently locate constructor and listener sites in the packed script.
//! Workers may have changed line numbers or moved the callback action body.
use super::*;

fn parse(row: &str) -> Option<Grid> {
    let fields = row.split('\t').collect::<Vec<_>>();
    let [_, "Dialog", window, names, shapes, events, trace] = fields.as_slice() else {
        return None;
    };
    let mut cells = Cells::new();
    for spec in names.split(',') {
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
    let mut layouts = BTreeMap::new();
    for spec in shapes.split(',') {
        let (key, value) = spec.split_once(':')?;
        if value.len() != size || key.len() > 24 || !key.is_ascii() {
            return None;
        }
        if key != "-" && !key.bytes().all(|c| b"IBLM".contains(&c)) {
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
    for spec in events.split(',') {
        let cols = spec.split(':').collect::<Vec<_>>();
        let [t, c, i] = cols.as_slice() else {
            return None;
        };
        listeners.insert((t.to_string(), c.to_string(), i.parse().ok()?));
    }
    let g = Grid {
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
    if entries.is_empty() {
        if w.iter()
            .any(|t| t.starts_with("UMSW77_") || t.starts_with("UMSF77_"))
        {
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
        if i > 0 && w[i - 1] == ";" && matches!(w[i], "UMSW77_Open" | "UMSW77_Add" | "UMSW77_Close")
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
    for line in entries {
        let g = parse(line).ok_or("Invalid grid receipt")?;
        let e =
            shapes::analyze(&p, &g.window, &g.cells, false).ok_or("Changed grid constructor")?;
        if e.patterns != g.patterns || click(&p, &g).is_none() {
            return Err(format!("Changed grid paths or listener {}", g.window));
        }
        for (i, text) in e.edits {
            let target = at[i] + 1;
            if !marks.remove(&target) || !w[target..].starts_with(&tokens(&text)?) {
                return Err("Missing grid publication".into());
            }
        }
        check::once(w, &g.table())?;
        let key = crate::keys::binding_key(&g.window, "Dialog");
        for text in [g.capture(0), g.capture(1), g.capture(2), g.restore()] {
            check::once(w, &format!(r#"k="{key}"+"_"+IntToString(i0); {text}"#))?;
        }
    }
    if !marks.is_empty() {
        return Err("Unexpected grid publication".into());
    }
    Ok(1)
}
