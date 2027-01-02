use super::{invalid, io, Value};
#[path = "projected.rs"]
mod projected;
pub(super) fn stream(code: &str) -> io::Result<Vec<&str>> {
    ums_galaxy::tokens(code)
        .map(|t| {
            t.map(|t| t.text)
                .map_err(|e| invalid(format!("Invalid Galaxy at {}", e.0)))
        })
        .collect()
}

fn stream_prefix_film<'a>(words: &'a [&'a str], key: &str) -> io::Result<&'a str> {
    let literal = format!("\"{key}\"");
    let mut published = words
        .windows(5)
        .filter(|w| w[..4] == ["UMSF61_Publish", "(", &literal, ","]);
    published
        .next()
        .filter(|_| published.next().is_none())
        .map(|w| w[4])
        .ok_or_else(|| invalid(format!("Unknown film key {key}")))
}

/// Link only calls made by the generated fragment. The packed reference
/// stays untouched, so a missing observer remains a verification failure.
pub(super) fn linked(source: &str) -> io::Result<String> {
    use ums_galaxy::{calls::Syntax, observers};
    if !observers::has_targets(source) {
        return Ok(source.into());
    }
    let syntax = Syntax::parse(source).map_err(invalid)?;
    let sites = syntax
        .calls("")
        .filter(|c| observers::targets().any(|name| name == c.name))
        .map(|c| (c.start, syntax.items[c.index].end, c.name.to_string()))
        .collect::<Vec<_>>();
    observers::route(source, &sites).map_err(invalid)
}

#[allow(dead_code)]
pub(super) fn verify_phases(
    plans: &[&Value],
    value_groups: &[&[Value]],
    prepare: Option<&Value>,
    inventory: Option<&Value>,
    reference: &str,
) -> io::Result<()> {
    verify_with_layouts(
        plans,
        value_groups,
        prepare,
        inventory,
        None,
        None,
        reference,
    )
}

pub(super) fn verify_with_layouts(
    plans: &[&Value],
    value_groups: &[&[Value]],
    prepare: Option<&Value>,
    inventory: Option<&Value>,
    layouts: Option<&Value>,
    builders: Option<(&Value, &[String])>,
    reference: &str,
) -> io::Result<()> {
    use std::collections::{HashMap, HashSet};
    let (children, receipts) = builders.map_or((None, &[][..]), |(v, rows)| (Some(v), rows));
    let names = [
        "UMS_AutoRefresh",
        "UMS_AutoSave",
        "UMS_AutoRestore",
        "UMS_AutoCheckFields",
        "UMS_BindScenario",
        "UMS_AutoCapture",
        "UMS_AutoPrepareFields",
        "UMSX_Prepare",
        "UMSF48_WidgetFades",
    ];
    let words = stream(reference)?;
    let mut phases = HashMap::new();
    let mut bodies = HashMap::new();
    for (i, w) in words.iter().enumerate() {
        if !names.contains(w) || words.get(i + 1) != Some(&"(") {
            continue;
        }
        let Some(close) = words[i + 2..]
            .iter()
            .position(|v| *v == ")")
            .map(|n| i + n + 2)
        else {
            continue;
        };
        if words.get(close + 1) != Some(&"{") {
            continue;
        }
        let mut depth = 1usize;
        let mut sites: HashMap<&str, Vec<usize>> = HashMap::new();
        for j in close + 2..words.len() {
            match words[j] {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        bodies.insert(*w, (close + 2, &words[close + 2..j]));
                        break;
                    }
                }
                "k" if words.get(j + 1) == Some(&"=") && j + 2 < words.len() => {
                    sites.entry(words[j + 2]).or_default().push(j)
                }
                _ => {}
            }
        }
        if depth != 0 || phases.insert(*w, sites).is_some() {
            return Err(invalid(format!("Duplicate or incomplete phase {w}")));
        }
    }
    // A field may be nested inside more than one loop. Locate its bank
    // key first, then compare the complete surrounding loop in this phase.
    let matches_once = |phase: &str, code: &[&str]| {
        let Some(&(start, body)) = bodies.get(phase) else {
            return false;
        };
        let Some(offset) = code.windows(3).position(|w| w[..2] == ["k", "="]) else {
            return !code.is_empty()
                && body
                    .windows(code.len())
                    .filter(|w| *w == code)
                    .take(2)
                    .count()
                    == 1;
        };
        phases[phase]
            .get(code[offset + 2])
            .into_iter()
            .flatten()
            .filter_map(|pos| pos.checked_sub(offset))
            .filter(|&pos| {
                pos >= start
                    && body
                        .get(pos - start..)
                        .is_some_and(|tail| tail.starts_with(code))
            })
            .take(2)
            .count()
            == 1
    };
    let mut visited = HashSet::new();
    let mut promotions = HashMap::new();
    if let Some(steps) = children
        .and_then(|c| c.get("live"))
        .and_then(|v| v.get("links"))
    {
        for row in steps
            .as_array()
            .ok_or_else(|| invalid("Invalid live links"))?
        {
            let path = row[0]
                .as_str()
                .ok_or_else(|| invalid("Missing live path"))?;
            if !visited.insert(path.to_owned()) {
                return Err(invalid(format!("Duplicate live control {path}")));
            }
            let mut guards: [String; 2] = serde_json::from_value(row[2].clone())?;
            let old = guards[1].clone();
            if projected::linked_image(
                path,
                row[1].as_str().unwrap_or_default(),
                row[3].as_str(),
                &mut guards,
                receipts,
            )? {
                promotions.insert(path, (old, guards[1].clone()));
            }
            for (phase, source) in [names[1], names[6]].into_iter().zip(guards) {
                if !matches_once(phase, &stream(&source)?) {
                    return Err(invalid(format!(
                        "Incorrect parent guard for {path} in {phase}"
                    )));
                }
            }
        }
    }
    if let Some(loops) = children.and_then(|c| c["live"].get("loops")) {
        let rows: Vec<[String; 3]> = serde_json::from_value(loops.clone())?;
        let mut pending = visited.clone();
        for [path, refresh, mut prepare] in rows {
            if let Some((before, after)) = promotions.remove(path.as_str()) {
                if prepare.matches(&before).count() != 1 {
                    return Err(invalid(format!("Missing or duplicate raw guard in {path}")));
                }
                prepare = prepare.replacen(&before, &after, 1);
            }
            if !pending.remove(&path) {
                return Err(invalid(format!("Unexpected live transfer for {path}")));
            }
            for (phase, code) in [(names[0], refresh), (names[6], prepare)] {
                if !matches_once(phase, &stream(&code)?) {
                    return Err(invalid(format!("Wrong control loop in {phase} for {path}")));
                }
            }
        }
        if !pending.is_empty() {
            return Err(invalid("Missing live transfer loops"));
        }
    }
    if !promotions.is_empty() {
        return Err(invalid("Missing promoted preparation loop"));
    }
    if let Some(plan) = children.and_then(|c| c["live"].get("selected")) {
        let rows: Vec<[String; 4]> = serde_json::from_value(plan["steps"].clone())?;
        for [path, save, prepare, check] in rows {
            if !visited.insert(path.clone()) {
                return Err(invalid(format!("Duplicate selection {path}")));
            }
            for (phase, source) in [(names[1], save), (names[6], prepare), (names[3], check)] {
                if !matches_once(phase, &stream(&linked(&source)?)?) {
                    return Err(invalid(format!("Incorrect selection {path} in {phase}")));
                }
            }
        }
        for key in ["helpers", "checks"] {
            for code in serde_json::from_value::<Vec<String>>(plan[key].clone())? {
                let body = linked(&code)?;
                let tokens = stream(&body)?;
                if tokens.is_empty()
                    || words
                        .windows(tokens.len())
                        .filter(|w| *w == tokens)
                        .take(2)
                        .count()
                        != 1
                {
                    return Err(invalid(format!(
                        "Missing or duplicate selection {key} {}",
                        body.lines().next().unwrap_or_default()
                    )));
                }
            }
        }
    }
    if let Some(properties) = children.and_then(|c| c["live"].get("properties")) {
        let rows: Vec<[String; 5]> = serde_json::from_value(properties["steps"].clone())?;
        let mut profiles: HashSet<String> = serde_json::from_value(properties["profiles"].clone())?;
        let report: Vec<String> = serde_json::from_value(properties["report"].clone())?;
        let mut siblings = HashSet::new();
        let mut verified = HashSet::new();
        for row in &report {
            if let Some(record) = row.strip_prefix("GraphControl49\tControl\t") {
                verified.insert(record.split('\t').next().unwrap().to_string());
            }
            if let Some(record) = row.strip_prefix("LayoutGroup50\tControl\t") {
                let (_, items) = record
                    .split_once('\t')
                    .ok_or_else(|| invalid("Invalid layout group"))?;
                siblings.extend(items.split(','));
            }
        }
        if profiles != verified {
            return Err(invalid("Missing or unexpected projected profile"));
        }
        for [path, save, check, readback, sibling] in rows {
            if save.is_empty()
                || check.is_empty()
                || readback.is_empty()
                || siblings.remove(path.as_str()) == sibling.is_empty()
            {
                return Err(invalid(format!(
                    "Missing or unexpected projected phase for {path}"
                )));
            }
            if !profiles.remove(&path) || !visited.contains(&path) {
                return Err(invalid(format!("Unexpected projected transfer {path}")));
            }
            for (phase, source) in [
                (names[1], save),
                (names[3], check),
                (names[7], readback),
                (names[3], sibling),
            ] {
                if !source.is_empty() && !matches_once(phase, &stream(&linked(&source)?)?) {
                    return Err(invalid(format!(
                        "Incorrect projected transfer {path} in {phase}"
                    )));
                }
            }
        }
        if !profiles.is_empty() || !siblings.is_empty() {
            return Err(invalid("Missing projected transfers"));
        }
    }
    if let Some(plan) = children.filter(|c| c["live"].get("constructed").is_some()) {
        let section = &plan["live"]["constructed"];
        let mut expected = HashSet::new();
        let tags: Vec<String> = serde_json::from_value(plan["report"].clone())?;
        let notes: Vec<String> = serde_json::from_value(section["report"].clone())?;
        let proof: Vec<String> = serde_json::from_value(plan["live"]["report"].clone())?;
        for entry in tags.iter().chain(&notes).chain(&proof) {
            let mut fields = entry.split('\t');
            let (Some(tag), Some("Control"), Some(path)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            if matches!(tag, "Decoration49" | "CheckedRoute49")
                || tag == "BuilderControl49" && fields.nth(2) == Some("Raw48")
            {
                expected.insert(path);
            }
        }
        let rows: Vec<[String; 4]> = serde_json::from_value(section["steps"].clone())?;
        for [path, save, check, readback] in rows {
            if !expected.remove(path.as_str()) || !visited.contains(&path) {
                return Err(invalid(format!("Unexpected builder transfer {path}")));
            }
            for (phase, source) in [(names[1], save), (names[3], check), (names[7], readback)] {
                if source.is_empty() || !matches_once(phase, &stream(&linked(&source)?)?) {
                    return Err(invalid(format!(
                        "Incorrect builder transfer {path} in {phase}"
                    )));
                }
            }
        }
        if !expected.is_empty() {
            return Err(invalid(format!("Missing builder transfers {expected:?}")));
        }
    }
    if let Some(family) = children.filter(|c| c["live"].get("startup").is_some()) {
        let startup = &family["live"]["startup"];
        let notes: Vec<String> = serde_json::from_value(startup["report"].clone())?;
        let mut expected = notes
            .iter()
            .filter_map(|s| {
                s.strip_prefix("WindowSlots50\tDialog\t")?
                    .split('\t')
                    .next()
            })
            .collect::<HashSet<_>>();
        let mut guards = serde_json::from_value::<Vec<String>>(startup["guards"].clone())?;
        // A truncated sequence can still match the suffix of the real
        // preflight. Reconstruct the required guards from roster evidence.
        let bindings: Vec<String> = serde_json::from_value(family["report"].clone())?;
        let mut required = vec![];
        let mut slots = vec![];
        let mut fixed = HashSet::new();
        for row in &notes {
            if row.starts_with("FixedBounded50\t") {
                required.extend(
                    ums_galaxy::transfer::startup_rosters::guards(row, &bindings)
                        .map_err(invalid)?,
                );
            }
            let mut cols = row.split('\t');
            let (Some(tag), Some("Dialog"), Some(path)) = (cols.next(), cols.next(), cols.next())
            else {
                continue;
            };
            match tag {
                "WindowSlots50" => {
                    let widths = cols.next().ok_or_else(|| invalid("Missing window width"))?;
                    let axes = widths
                        .split(',')
                        .filter(|w| *w != "-")
                        .enumerate()
                        .map(|(i, w)| (format!("i{i}"), w.to_owned()))
                        .collect();
                    slots.push((path.to_owned(), "Dialog".to_owned(), axes));
                }
                "FixedWindow49" | "AtomicWindow50" => {
                    fixed.insert(path);
                }
                _ => {}
            }
        }
        let (required_slots, _) = ums_galaxy::transfer::window_slots::emit(
            &slots,
            &expected.iter().map(|p| p.to_string()).collect(),
        );
        if guards != required
            || startup["slots"] != serde_json::json!(required_slots)
            || slots.len() != expected.len()
        {
            return Err(invalid("Incomplete window slot or bounded roster guards"));
        }
        guards.extend(serde_json::from_value::<Vec<String>>(
            startup["slots"].clone(),
        )?);
        if !expected.is_empty() && !matches_once(names[3], &stream(&linked(&guards.join("\n"))?)?) {
            return Err(invalid("Window slot checks differ in bank preflight"));
        }
        let rows: Vec<(String, [String; 3], Vec<String>)> =
            serde_json::from_value(startup["steps"].clone())?;
        let mut masks = projected::masks(receipts)?;
        for (path, mut steps, checks) in rows {
            if let Some(mask) = masks.remove(path.as_str()) {
                projected::linked_window(&mut steps, &path, mask, receipts)?;
            }
            if !expected.remove(path.as_str()) {
                return Err(invalid(format!("Unexpected window {path}")));
            }
            for (phase, source) in [names[1], names[6], names[2]].into_iter().zip(steps) {
                if !matches_once(phase, &stream(&linked(&source)?)?) {
                    return Err(invalid(format!("Window {path} differs in {phase}")));
                }
            }
            if fixed.contains(path.as_str()) == checks.is_empty() {
                return Err(invalid(format!(
                    "Missing or unexpected fixed window checks for {path}"
                )));
            }
            if !checks.is_empty() && !matches_once(names[3], &stream(&linked(&checks.join("\n"))?)?)
            {
                return Err(invalid(format!("Window {path} has different checks")));
            }
        }
        if !expected.is_empty() || !masks.is_empty() {
            return Err(invalid("Missing window transfers"));
        }
        for helper in serde_json::from_value::<Vec<String>>(startup["helpers"].clone())? {
            let code = linked(&helper)?;
            let tokens = stream(&code)?;
            if tokens.is_empty()
                || words
                    .windows(tokens.len())
                    .filter(|w| *w == tokens)
                    .take(2)
                    .count()
                    != 1
            {
                return Err(invalid(format!(
                    "Missing startup window helper {}",
                    helper.lines().next().unwrap_or_default()
                )));
            }
        }
    }
    for key in ["indexed", "scalar"] {
        let Some(plan) = children.and_then(|c| c.get(key)).filter(|v| !v.is_null()) else {
            continue;
        };
        let report: Vec<String> = serde_json::from_value(plan["report"].clone())?;
        let mut roles = HashMap::new();
        let mut windows = HashSet::new();
        let mut refreshes = HashSet::new();
        for row in &report {
            let mut columns = row.split('\t');
            let (Some(action), Some(kind), Some(path)) =
                (columns.next(), columns.next(), columns.next())
            else {
                continue;
            };
            match action {
                "WidgetPreflight" => {
                    if !matches!(kind, "Control" | "Dialog")
                        || roles.insert(path, kind == "Control").is_some()
                    {
                        return Err(invalid(format!(
                            "Invalid or duplicate registered field {path}"
                        )));
                    }
                }
                "RegisteredWindow49" => {
                    windows.insert(path);
                }
                "BorrowedSlot48" => {
                    refreshes.insert(path);
                }
                _ => {}
            }
        }
        let steps: Vec<[String; 8]> = serde_json::from_value(plan["steps"].clone())?;
        for [path, save, prepare, refresh, check, readback, links, fade] in steps {
            if !visited.insert(path.clone()) {
                return Err(invalid(format!("Duplicate registered field {path}")));
            }
            let control = roles
                .remove(path.as_str())
                .ok_or_else(|| invalid(format!("Missing preflight for {path}")))?;
            for (phase, body, required) in [
                (names[1], save, true),
                (names[6], prepare, true),
                (
                    names[0],
                    refresh,
                    control && (key == "indexed" || refreshes.contains(path.as_str())),
                ),
                (names[3], check, true),
                (
                    names[7],
                    readback,
                    control || windows.contains(path.as_str()),
                ),
                (names[1], links, control),
                (names[8], fade, control),
            ] {
                if required == body.is_empty() {
                    return Err(invalid(format!(
                        "Unexpected {key} phase payload in {phase} for {path}"
                    )));
                }
                if required && !matches_once(phase, &stream(&linked(&body)?)?) {
                    return Err(invalid(format!(
                        "Registered {key} UI differs in {phase} for {path}: {}",
                        body.lines().next().unwrap_or_default()
                    )));
                }
            }
        }
        if !roles.is_empty() {
            return Err(invalid("Missing registered transfers"));
        }
        if key == "scalar" {
            let guards: Vec<String> = serde_json::from_value(plan["guards"].clone())?;
            if guards.len()
                != report
                    .iter()
                    .filter(|r| r.starts_with("InheritedLabel\t"))
                    .count()
            {
                return Err(invalid("Missing inherited label checks"));
            }
            for code in guards {
                if !matches_once(names[3], &stream(&linked(&code)?)?) {
                    return Err(invalid("Mismatched label guard"));
                }
            }
        }
    }
    if let Some(plan) = children
        .map(|c| &c["scalar"]["retained"])
        .filter(|p| !p.is_null())
    {
        let report: Vec<String> = serde_json::from_value(plan["report"].clone())?;
        let mut paths = HashSet::new();
        let mut vacant = HashSet::new();
        let mut framed = HashSet::new();
        let mut fade_paths = HashSet::new();
        let mut refresh = HashSet::new();
        for row in &report {
            let mut columns = row.split('\t');
            let (Some(tag), Some(_), Some(path)) = (columns.next(), columns.next(), columns.next())
            else {
                continue;
            };
            match tag {
                "DirectClaim48" | "BranchClaim48" | "GuardedClaim48" | "BorrowedSlot48"
                | "VacantSlot48" => {
                    if !paths.insert(path) {
                        return Err(invalid(format!("Duplicate slot ownership {path}")));
                    }
                    if tag == "VacantSlot48" {
                        vacant.insert(path);
                    }
                    if tag == "BorrowedSlot48" {
                        refresh.insert(path);
                    }
                }
                "FrameField50" | "FrameCells55" => {
                    if !framed.insert(path) {
                        return Err(invalid(format!("Duplicate frame evidence {path}")));
                    }
                }
                "WidgetFadeHold" => {
                    fade_paths.insert(path);
                }
                _ => {}
            }
        }
        let isolated: HashMap<String, String> = serde_json::from_value(plan["isolated"].clone())?;
        paths.extend(isolated.keys().map(String::as_str));
        let steps: Vec<[String; 8]> = serde_json::from_value(plan["steps"].clone())?;
        verify_panel_order(&report, steps.iter().map(|s| s[0].as_str()))?;
        for [path, save, prepare, index, check, readback, links, fade] in steps {
            if !paths.remove(path.as_str()) || !visited.insert(path.clone()) {
                return Err(invalid(format!(
                    "Unowned or duplicate retained field {path}"
                )));
            }
            // A wait-owned control requires both preflight before mutation
            // and readback after rebinding, even if it is absent in this slot.
            let frame = framed.remove(path.as_str());
            if frame && vacant.contains(path.as_str()) {
                return Err(invalid(format!("Vacant slot also bound to frame {path}")));
            }
            for (phase, body, required) in [
                (names[1], save, true),
                (names[6], prepare, true),
                (names[0], index, refresh.contains(path.as_str())),
                (names[3], check, frame || vacant.contains(path.as_str())),
                (names[7], readback, frame),
                (names[1], links.clone(), frame),
                (names[6], links, frame),
                (names[8], fade, fade_paths.contains(path.as_str())),
            ] {
                if required == body.is_empty()
                    || required && !matches_once(phase, &stream(&linked(&body)?)?)
                {
                    return Err(invalid(format!(
                        "Retained transfer differs in {phase} for {path}"
                    )));
                }
            }
        }
        if !framed.is_empty() {
            return Err(invalid(format!("Unbound frame members {framed:?}")));
        }
        if !paths.is_empty() {
            return Err(invalid(format!("Missing retained transfers {paths:?}")));
        }
        for (key, phase) in [
            ("checks", names[3]),
            ("verification", names[7]),
            ("links", names[1]),
        ] {
            let lines: Vec<String> = serde_json::from_value(plan[key].clone())?;
            if !lines.is_empty() && !matches_once(phase, &stream(&linked(&lines.join("\n"))?)?) {
                return Err(invalid(format!("Panel {key} differ in {phase}")));
            }
        }
        for source in serde_json::from_value::<Vec<String>>(plan["surfaces"].clone())? {
            let body = linked(&source)?;
            let target = stream(&body)?;
            if target.is_empty()
                || words
                    .windows(target.len())
                    .filter(|w| *w == target)
                    .take(2)
                    .count()
                    != 1
            {
                return Err(invalid("Missing or repeated panel surface"));
            }
        }
    }
    if let Some(rows) = children.and_then(|c| c.get("sharedSteps")) {
        for row in rows
            .as_array()
            .ok_or_else(|| invalid("Invalid shared UI plan"))?
        {
            let path = row["path"]
                .as_str()
                .ok_or_else(|| invalid("Missing shared field"))?;
            if !visited.insert(path.to_owned()) {
                return Err(invalid(format!("Duplicate shared transfer {path}")));
            }
            for (key, phase) in [
                ("save", names[1]),
                ("check", names[3]),
                ("prepare", names[6]),
                ("restore", names[2]),
                ("readback", names[7]),
            ] {
                let body = row[key]
                    .as_str()
                    .ok_or_else(|| invalid(format!("Missing {key} for {path}")))?;
                if body.is_empty()
                    && ((key == "restore" && row["kind"] == "Control")
                        || (key == "readback" && row["kind"] == "Dialog"))
                {
                    continue;
                }
                if !matches_once(phase, &stream(&linked(body)?)?) {
                    return Err(invalid(format!(
                        "Shared {key} differs in {phase} for {path}"
                    )));
                }
            }
        }
    }
    if let Some(records) = children.and_then(|c| c.get("captionSteps")) {
        let rows: Vec<[String; 5]> = serde_json::from_value(records.clone())?;
        for [path, save, check, prepare, readback] in rows {
            if !visited.insert(path.clone()) {
                return Err(invalid(format!("Duplicate caption {path}")));
            }
            for (phase, body) in [
                (names[1], save),
                (names[3], check),
                (names[6], prepare),
                (names[7], readback),
            ] {
                if !matches_once(phase, &stream(&linked(&body)?)?) {
                    return Err(invalid(format!(
                        "Caption transfer differs in {phase} for {path}"
                    )));
                }
            }
        }
    }
    for (kind, layout) in [("XML", layouts), ("child", children)] {
        let Some(layout) = layout else {
            continue;
        };
        for (path, save, prepare) in
            serde_json::from_value::<Vec<(String, String, String)>>(layout["steps"].clone())?
        {
            if !visited.insert(path.clone()) {
                return Err(invalid(format!("Duplicate {kind} transfer {path}")));
            }
            for (phase, body) in [(names[1], save), (names[6], prepare)] {
                if !matches_once(phase, &stream(&linked(&body)?)?) {
                    return Err(invalid(format!(
                        "{kind} transfer differs in {phase} for {path}"
                    )));
                }
            }
        }
        for (key, phase) in [("checks", names[3]), ("readback", names[7])] {
            for code in serde_json::from_value::<Vec<String>>(layout[key].clone())? {
                if !matches_once(phase, &stream(&code)?) {
                    return Err(invalid(format!("{kind} {key} differs in {phase}: {code}")));
                }
            }
        }
    }
    if let Some(layout) = layouts {
        let notes: Vec<String> = serde_json::from_value(layout["notes"].clone())?;
        let mut routines = serde_json::from_value::<Vec<String>>(layout["helpers"].clone())?;
        let required = ums_galaxy::inventory::stock::layouts::runtime(&notes);
        if let Some(emitted) = layout.get("modules") {
            if *emitted != serde_json::json!(required) {
                return Err(invalid("XML runtime modules differ from binding evidence"));
            }
        }
        for source in required {
            // Generated helpers use the same DataTable journal as the map.
            let body =
                ums_galaxy::presentation::rewrite(source, ums_galaxy::presentation::Pass::Table)
                    .map_err(invalid)?;
            routines.push(body);
        }
        for code in routines {
            let tokens = stream(&code)?;
            if tokens.is_empty()
                || words
                    .windows(tokens.len())
                    .filter(|w| *w == tokens)
                    .take(2)
                    .count()
                    != 1
            {
                return Err(invalid("Missing, duplicate or changed XML slot helper"));
            }
        }
    }
    if let Some(data) = inventory {
        let plan = &data["tables"];
        for (phase, key) in [
            ("UMS_BindScenario", "install"),
            ("UMS_AutoCapture", "capture"),
        ] {
            let lines: Vec<String> = serde_json::from_value(plan[key].clone())?;
            if !lines.is_empty() && !matches_once(phase, &stream(&lines.join("\n"))?) {
                return Err(invalid(format!("Table commands differ in {phase}")));
            }
        }
        let helpers = ums_galaxy::transfer::modules::Helpers {
            families: serde_json::from_value(plan["families"].clone())?,
            ..Default::default()
        };
        let user = &data["userData"];
        let rows = serde_json::from_value::<Vec<ums_galaxy::transfer::user_fields::Field>>(
            user["fields"].clone(),
        )?;
        for (phase, key, mode) in [
            ("UMS_AutoSave", "save", 0),
            ("UMS_AutoCheckFields", "check", 1),
            ("UMS_AutoRestore", "restore", 2),
        ] {
            let code = ums_galaxy::transfer::user_fields::calls(&rows, mode);
            if user[key] != serde_json::json!(code)
                || (!code.is_empty() && !matches_once(phase, &stream(&code.join("\n"))?))
            {
                return Err(invalid(format!("UserData differs in {phase}")));
            }
        }
        let routines = ums_galaxy::transfer::modules::Helpers {
            user: rows,
            ..Default::default()
        }
        .emit()
        .lines;
        if user["helpers"] != serde_json::json!(routines) {
            return Err(invalid("UserData helpers differ from selected codecs"));
        }
        for module in helpers.emit().lines.into_iter().chain(routines) {
            let code = stream(&module)?;
            if words
                .windows(code.len())
                .filter(|w| *w == code)
                .take(2)
                .count()
                != 1
            {
                return Err(invalid(
                    "Missing, duplicate or reordered table or UserData helper",
                ));
            }
        }
    }
    let mut fields = HashSet::new();
    for row in value_groups.iter().flat_map(|group| group.iter()) {
        let path = row[0]
            .as_str()
            .ok_or_else(|| invalid("Invalid value path"))?;
        if !fields.insert(path) {
            return Err(invalid(format!("Duplicate value transfer {path}")));
        }
        let steps: [(String, String); 2] = serde_json::from_value(row[2].clone())?;
        // Handler inventories precede the ownership pass. Only replace the
        // exact scalar write after the packed verifier has checked its proof.
        let proof = |tag: &str| {
            receipts.iter().find_map(|r| {
                let (field, facts) = r.strip_prefix(tag)?.split_once('\t')?;
                (field == path).then_some(facts)
            })
        };
        let capture = if proof(ums_galaxy::transfer::voices::TAG).is_some() {
            Some((
                format!("UMS_SaveInt(k,UMSX_SoundSlot({path}));"),
                format!("UMSF57_SaveVoice(k,{path});"),
            ))
        } else if let Some(facts) = proof(ums_galaxy::transfer::cleanup::TAG) {
            let owned = match facts.split('\t').nth(1) {
                Some(kind @ ("1" | "2" | "4" | "5" | "25")) => {
                    format!("UMSV58_Capture(k,{path},{kind});")
                }
                Some("11") => format!("UMSV112_Capture(k,{path});"),
                Some("12") => format!("UMSV58_Capture(k,{path},1);"),
                Some("13") => format!("UMSV113_Capture(k,{path},1);"),
                Some("14") => format!("UMSV113_Capture(k,{path},5);"),
                Some("15") => format!("UMSV65_Capture(k,{path});"),
                _ => return Err(invalid(format!("Unknown actor factory for {path}"))),
            };
            Some((format!("UMSV47_Save(k,{path});"), owned))
        } else {
            None
        };
        for (phase, (mut statement, check)) in names[1..3].iter().zip(steps) {
            // The inventory has the original handle codec. Compare its
            // complete statement first, then resolve the literal from the
            // publication independently checked by films::verify.
            if proof(ums_galaxy::transfer::films::TAG).is_some() {
                let key = ums_galaxy::keys::binding_key(path, "Cutscene");
                let prefix = format!("k=\"{key}\";");
                let save = *phase == "UMS_AutoSave";
                let old = if save {
                    format!("{prefix}UMS_SaveInt(k,UMS_FilmSlot({path}));")
                } else {
                    format!(
                        r#"{prefix}if(UMS_LoadInt(k)!=0){{{path}=UMS_FilmHandle(UMS_LoadInt(k));}}"#
                    )
                };
                if !check.is_empty() || stream(&statement)? != stream(&old)? {
                    return Err(invalid(format!(
                        "Missing original film transfer for {path}"
                    )));
                }
                let publication = stream_prefix_film(&words, &key)?;
                statement = if save {
                    format!("{prefix}UMS_SaveInt(k,UMS_FilmSlot(UMSF61_Current(k,{path})));")
                } else {
                    format!(
                        r#"{prefix}{path}=UMSF61_Bind(k,UMS_FilmHandle(UMS_LoadInt(k)));
                    if(!UMSF61_Matches(k,{path},{publication})){{DataTableSetString(true,"UMS.VerifyError","Cutscene binding mismatch "+k);return;}}"#
                    )
                };
            }
            if let Some((original, owned)) = capture.as_ref().filter(|_| *phase == "UMS_AutoSave") {
                if statement.matches(original).count() != 1 {
                    return Err(invalid(format!(
                        "Missing original handle transfer for {path}"
                    )));
                }
                statement = statement.replace(original, owned);
            }
            if *phase != "UMS_AutoSave" {
                let load = match proof(ums_galaxy::transfer::cleanup::TAG)
                    .and_then(|s| s.split('\t').nth(1))
                {
                    Some("11") => Some("UMSV112_Load"),
                    Some("13" | "14") => Some("UMSV113_Load"),
                    Some("15") => Some("UMSV65_Load"),
                    _ => None,
                };
                if let Some(load) = load {
                    let original = format!("{path}=UMSV47_Load(k);");
                    if statement.matches(&original).count() != 1 {
                        return Err(invalid(format!("Missing original actor load {path}")));
                    }
                    statement = statement.replace(&original, &format!("{path}={load}(k);"));
                }
            }
            if !matches_once(phase, &stream(&linked(&statement)?)?) {
                return Err(invalid(format!(
                    "Value transfer differs in {phase} for {path}"
                )));
            }
            if !check.is_empty() && !matches_once(names[3], &stream(&check)?) {
                return Err(invalid(format!("Value preflight differs for {path}")));
            }
        }
    }
    if let Some(prepare) = prepare {
        for (path, code) in prepare
            .as_object()
            .ok_or_else(|| invalid("Invalid prepare table"))?
        {
            if !matches_once(
                "UMS_AutoPrepareFields",
                &stream(&linked(
                    code.as_str()
                        .ok_or_else(|| invalid("Invalid prepare code"))?,
                )?)?,
            ) {
                return Err(invalid(format!(
                    "Missing or changed preparation for {path}"
                )));
            }
        }
    }
    for plan in plans {
        let rows = plan["steps"]
            .as_array()
            .ok_or_else(|| invalid("Missing field steps"))?;
        if let Some(guards) = plan.get("callbackChecks") {
            for guard in serde_json::from_value::<Vec<String>>(guards.clone())? {
                let code = stream(&guard)?;
                if !matches_once(names[3], &code) {
                    return Err(invalid(format!(
                        "Missing or duplicate callback check {guard}"
                    )));
                }
            }
        }
        for row in rows {
            let field = row[0]
                .as_str()
                .ok_or_else(|| invalid("Invalid trigger path"))?;
            let steps = row[2]
                .as_array()
                .filter(|v| v.len() == 3)
                .ok_or_else(|| invalid(format!("Missing trigger phases for {field}")))?;
            if !fields.insert(field) {
                return Err(invalid(format!("Duplicate trigger {field}")));
            }
            for (phase, step) in names.iter().zip(steps) {
                let (key, body, checks): (String, String, Vec<String>) =
                    serde_json::from_value(step.clone())?;
                if *phase == names[0] && plan["staticRefs"].get(field).is_some() {
                    let key = stream(&key)?;
                    if !body.is_empty()
                        || !checks.is_empty()
                        || key.len() < 3
                        || phases.get(phase).is_some_and(|p| p.contains_key(key[2]))
                    {
                        return Err(invalid(format!(
                            "Unexpected refresh of callback alias {field}"
                        )));
                    }
                    continue;
                }
                let mut chunks = vec![(*phase, format!("{key}\n{body}"))];
                if !checks.is_empty() {
                    chunks.push((names[3], checks.join("\n")));
                }
                for (name, code) in chunks {
                    let target = stream(&code)?;
                    if target.len() < 5 || target[..2] != ["k", "="] {
                        return Err(invalid(format!("Invalid trigger transfer {name} {field}")));
                    }
                    if !matches_once(name, &target) {
                        return Err(invalid(format!(
                            "Expected one transfer in {name} for {field}"
                        )));
                    }
                }
            }
        }
    }
    Ok(())
}

// Individual snippets can all match while the new compiler emits siblings
// in the wrong order. Check the native sequence independently of the archive.
fn verify_panel_order<'a>(rows: &[String], paths: impl Iterator<Item = &'a str>) -> io::Result<()> {
    let order: std::collections::HashMap<_, _> = paths.enumerate().map(|(i, p)| (p, i)).collect();
    let rank = |path: &str| {
        order
            .get(path)
            .copied()
            .ok_or_else(|| invalid(format!("Missing panel transfer {path}")))
    };
    for row in rows {
        if let Some(item) = row.strip_prefix("PanelRepair49\tControl\t") {
            let mut columns = item.split('\t');
            let child = columns.next().unwrap_or_default();
            let parent = columns.next().unwrap_or_default();
            if rank(parent)? >= rank(child)? {
                return Err(invalid(format!("Late parent {parent} for {child}")));
            }
        } else if let Some(item) = row.strip_prefix("PanelOrder49\tControl\t") {
            let (parent, children) = item
                .split_once('\t')
                .ok_or_else(|| invalid("Invalid panel order"))?;
            let mut last = rank(parent)?;
            for child in children.split(',') {
                let current = rank(child)?;
                if current <= last {
                    return Err(invalid(format!("Misordered panel child {child}")));
                }
                last = current;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "phase_tests.rs"]
mod tests;
