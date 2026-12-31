//! Resolve cursor returns from a template which creates both a dialog and
//! its background. Recovery deliberately marks these getters as unproven.
//! Join the exact two publications, startup call, loop domain and anchor
//! before taking ownership. The original factory still runs only at startup.
use super::{declaration, destination, offset, rows, Index, Names, Value, Window};
use std::collections::{BTreeMap, BTreeSet};

impl Index<'_> {
    fn grid_limit(&self, expr: &str, initial: usize, imports: &Names) -> Option<usize> {
        if let Ok(n) = expr.parse() {
            return Some(n);
        }
        if imports.contains(expr) {
            return None;
        }
        let [eq] = self.writes.get(expr)?.as_slice() else {
            return None;
        };
        let j = *eq;
        if j < 3 || self.at(j + 2) != ";" || self.at(j - 1) != expr {
            return None;
        }
        if self.at(j - 3) != "const" || self.at(j - 2) != "int" {
            // The initializer writes one integer read only into the local
            // loop limit. A second consumer could be a writable reference.
            if self.containing(j)? != self.containing(initial)?
                || self.terms.iter().filter(|t| t.text == expr).count() != 3
                || !matches!(self.at(j - 2), ";" | "{" | "}")
                || (self.position(offset(&self.containing(j)?[0])?)?..j).fold(0_i32, |d, i| {
                    match self.at(i) {
                        "{" => d + 1,
                        "}" => d - 1,
                        _ => d,
                    }
                }) != 1
            {
                return None;
            }
        }
        self.at(j + 1).parse().ok()
    }

    fn initial_grid(&self, eq: usize, name: &str, sizes: &[usize], imports: &Names) -> Option<()> {
        self.sentinel(eq, imports)?;
        let mut start = eq.checked_sub(1 + 3 * sizes.len())?;
        if self.at(start) != name {
            return None;
        }
        let mut axes = BTreeSet::new();
        for (n, size) in sizes.iter().rev().enumerate() {
            let axis = self.at(eq - 2 - 3 * n);
            let head = (0..start).rev().find(|&j| self.at(j) == "for")?;
            let limit = self.at(head + 8);
            if !axes.insert(axis)
                || self.grid_limit(limit, eq, imports)?.checked_add(1)? != *size
                || self.span_text(head, start)?
                    != format!("for({axis}=0;{axis}<={limit};{axis}+=1){{")
                || self.at(eq + 3 + n) != "}"
            {
                return None;
            }
            start = head;
        }
        Some(())
    }

    fn grid_range(
        &self,
        begin: usize,
        head: usize,
        axis: &str,
        init: usize,
        imports: &Names,
    ) -> Option<(usize, usize, usize)> {
        let start = head.checked_sub(4)?;
        let low = self.at(start + 2).parse::<usize>().ok()?;
        let step = self.at(head + 5);
        let last = self.at(head + 11);
        let body = (head..self.terms.len()).find(|&j| self.at(j) == "{")? + 1;
        let header=format!("{axis}={low};for(;(({step}>=0&&{axis}<={last})||({step}<0&&{axis}>={last}));{axis}+={step}){{");
        if self.span_text(start, body)? != header || step == last || axis == last || axis == step {
            return None;
        }
        let unique = |name: &str| {
            let mut it = (begin..start).filter(|&j| self.at(j) == name && self.at(j + 1) == "=");
            let at = it.next()?;
            (it.next().is_none() && self.at(at + 3) == ";").then_some(at)
        };
        let stride = unique(step)?;
        let limit = unique(last)?;
        if self.span_text(stride.checked_sub(2)?, stride + 4)? != format!("constint{step}=1;")
            || (begin..start)
                .filter(|&j| self.at(j) == axis && self.at(j - 1) == "int" && self.at(j + 1) == ";")
                .count()
                != 1
            || !(self.at(limit - 2) == "const" && self.at(limit - 1) == "int"
                || limit + 4 == start
                    && (begin..limit).any(|j| {
                        self.at(j) == last && self.at(j - 1) == "int" && self.at(j + 1) == ";"
                    }))
        {
            return None;
        }
        let high = self.grid_limit(self.at(limit + 2), init, imports)?;
        (low <= high).then_some((low, high, body))
    }

    fn page_reads(&self, name: &str, path: &str, site: usize, selected: &Value) -> Option<()> {
        let mut aliases = BTreeSet::new();
        for (i, t) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == name)
        {
            if i >= 2 && self.at(i - 1) == "]" && self.at(i + 1) == ";" {
                continue;
            }
            if i < 2 || self.at(i + 1) != "[" {
                return None;
            }
            let mut end = i + 1;
            for _ in 0..path.matches('[').count() {
                if self.at(end) != "[" {
                    return None;
                }
                end = (end + 1..self.terms.len()).find(|&j| self.at(j) == "]")? + 1;
            }
            if self.at(end) == "=" {
                continue;
            }
            if self.at(i - 1) == "=" {
                let alias = destination(&self.terms, i - 1)?;
                let verified = selected.as_array()?.iter().any(|v| {
                    let Some(line) = v.as_str() else { return false };
                    let cols = line.split('\t').collect::<Vec<_>>();
                    matches!(cols.as_slice(), ["SelectionReadback50", "Dialog", a, p, _]
                        if *p == path && declaration(a) == alias)
                });
                if !verified || self.at(end) != ";" {
                    return None;
                }
                aliases.insert(alias);
            } else if self.at(i - 1) != "("
                || self.at(end) != ","
                || !(t.start == site
                    || matches!(
                        self.at(i - 2),
                        "DialogSetVisible"
                            | "DialogIsVisible"
                            | "libNtve_gf_CreateDialogItemImage"
                            | "libNtve_gf_CreateDialogItemLabel"
                            | "libNtve_gf_CreateDialogItemButton"
                    ))
            {
                return None;
            }
        }
        // A selected page can be read as an anchor. It must not be moved,
        // destroyed, or handed to an opaque consumer through the selection.
        for alias in aliases {
            let root = alias.strip_suffix("[]")?;
            if root.contains(['[', '.']) {
                return None;
            }
            for (i, _) in self
                .terms
                .iter()
                .enumerate()
                .filter(|(_, t)| t.text == root)
            {
                if i < 2 || self.at(i - 1) == "]" && self.at(i + 1) == ";" {
                    continue;
                }
                if self.at(i + 1) != "[" {
                    return None;
                }
                let close = (i + 2..self.terms.len()).find(|&j| self.at(j) == "]")?;
                if self.at(close + 1) == "=" {
                    continue;
                }
                if self.at(close + 1) != "," {
                    return None;
                }
                if self.at(i - 1) == "("
                    && matches!(self.at(i - 2), "DialogSetVisible" | "DialogIsVisible")
                {
                    continue;
                }
                // The selected page must be the third argument itself. A call
                // inside an offset expression can consume or destroy a page.
                if i >= 6
                    && self.at(i - 6) == "DialogSetPositionRelative"
                    && self.at(i - 5) == "("
                    && self.at(i - 3) == ","
                    && self.at(i - 1) == ","
                    && self.calls.get(&self.terms[i - 6].start)?[4] == 6
                {
                    continue;
                }
                return None;
            }
        }
        Some(())
    }

    pub(in super::super) fn anchored_grid(
        &self,
        path: &str,
        axes: &[(String, String)],
        fixed: &BTreeMap<String, Window>,
        imports: &Names,
        selected: &Value,
    ) -> Option<Window> {
        let name = path.split('[').next()?;
        let family = declaration(path);
        if !(1..=2).contains(&axes.len())
            || name.contains('.')
            || imports.contains(name)
            || imports.contains(&family)
            || rows(self.widgets, "widgetRetirements").any(|r| r[0] == family)
            || rows(self.widgets, "destroyed").any(|r| r == &family)
            || !rows(self.widgets, "unprovenGetters").any(|r| r[0] == family && r[1] == "Dialog")
        {
            return None;
        }
        trace!("{path}: testing template grid");
        let sizes = axes
            .iter()
            .enumerate()
            .map(|(i, (key, n))| {
                let size = n.parse::<usize>().ok()?;
                (key == &format!("i{i}") && (1..=128).contains(&size)).then_some(size)
            })
            .collect::<Option<Vec<_>>>()?;
        let [init, eq] = self.writes.get(&family)?.as_slice() else {
            return None;
        };
        let (init, eq) = (*init, *eq);
        if self.span_text(init + 1, init + 3)? != "c_invalidDialogId;"
            || self.span_text(eq + 1, eq + 5)? != "DialogLastCreated();"
        {
            return None;
        }
        self.initial_grid(init, name, &sizes, imports)?;
        let getter = self.terms[eq + 1].start;
        if !rows(self.widgets, "unprovenGetters")
            .any(|r| r[0] == family && r[1] == "Dialog" && offset(&r[2]) == Some(getter))
        {
            return None;
        }
        let at = eq.checked_sub(1 + 3 * sizes.len())?;
        let variables = (0..sizes.len())
            .map(|n| self.at(at + 2 + 3 * n))
            .collect::<Vec<_>>();
        let target = format!("{name}[{}]", variables.join("]["));
        if self.span_text(at, eq)? != target
            || variables.iter().collect::<BTreeSet<_>>().len() != sizes.len()
        {
            return None;
        }
        let owner = self.containing(eq)?;
        let method = owner[2].as_str()?;
        let begin = self.position(offset(&owner[0])?)?;
        let stop = self
            .terms
            .partition_point(|t| t.start < offset(&owner[1]).unwrap_or(0));
        if imports.contains(method)
            || self.suspended.contains(method)
            || self.span_text(begin + 1, begin + 4)? != "(){"
            || self.terms.iter().enumerate().any(|(i, t)| {
                t.text == method
                    && (i == 0
                        || self.at(i + 1) != "("
                        || !matches!(self.at(i - 1), "void" | ";" | "{" | "}"))
            })
        {
            return None;
        }
        let (root, site) = self.startup_point(getter)?;
        let caller = self.calls.get(&site)?;
        if caller[3] != method || caller[4] != 0 {
            return None;
        }
        self.init_prefix(&self.functions[root], site, offset(&caller[1])?, imports)?;
        trace!("{path}: unconditional startup");
        // The helper call, background publication and window publication
        // are one non-yielding sequence. No unrelated cursor may intervene.
        let (&start, ctor) = self
            .calls
            .range(offset(&owner[0])?..getter)
            .rev()
            .find(|(_, c)| c[3] != "DialogControlLastCreated")?;
        let factory = ctor[3].as_str()?;
        if factory == "DialogCreate" {
            return None;
        }
        self.direct_factory(factory, imports)?;
        let producer = self.functions.iter().find(|f| f[2] == factory)?;
        let mut created = false;
        let mut background = false;
        for (_, call) in self
            .calls
            .range(offset(&producer[0])?..offset(&producer[1])?)
        {
            let native = call[3].as_str()?;
            if self.functions.iter().any(|f| f[2] == native) {
                return None;
            }
            match native {
                "DialogCreate" => created = true,
                "libNtve_gf_CreateDialogItemImage" if created && !background => background = true,
                "DialogSetImageVisible"
                | "DialogLastCreated"
                | "Color"
                | "ColorWithAlpha"
                | "StringToText" => {}
                _ => return None,
            }
        }
        let call_at = self.position(start)?;
        let end = self
            .terms
            .partition_point(|t| t.start < offset(&ctor[1]).unwrap_or(0));
        if !background
            || end >= at
            || self.at(end) != ";"
            || at < 5
            || self.span_text(at - 5, at)? != "=DialogControlLastCreated();"
            || self.terms[end + 1..at - 5]
                .iter()
                .any(|t| matches!(t.text, ";" | "(" | "=" | "}" | "{" | "?"))
        {
            return None;
        }

        let mut boundary = call_at;
        let mut slots = vec![vec![]];
        for (axis, n) in variables.iter().zip(&sizes).rev() {
            let head = (begin..boundary).rev().find(|&j| self.at(j) == "for")?;
            let (lo, hi, body) = self.grid_range(begin, head, axis, init, imports)?;
            if hi >= *n || body != boundary || slots.len() * (hi - lo + 1) > 64 {
                return None;
            }
            slots = (lo..=hi)
                .flat_map(|i| {
                    slots
                        .iter()
                        .map(move |cell| std::iter::once(i).chain(cell.iter().copied()).collect())
                })
                .collect::<Vec<Vec<usize>>>();
            boundary = head.checked_sub(4)?;
        }
        trace!("{path}: computed {} cells", slots.len());
        let mut depth = 0_i32;
        let mut axis_end = None;
        for i in begin..stop {
            if i == boundary && depth != 1 {
                return None;
            }
            if i > call_at
                && depth > 1
                && variables.contains(&self.at(i))
                && (self.at(i - 1) != "[" || self.at(i + 1) != "]")
            {
                return None;
            }
            match self.at(i) {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if i > call_at && depth < 1 + axes.len() as i32 {
                        axis_end = Some(i);
                        break;
                    }
                }
                "if" | "switch" | "?" | "while" | "do" | "return" | "continue" | "break" => {
                    return None
                }
                _ => {}
            }
        }
        let last = axis_end?;
        // A trailing statement in an outer loop can skip the next row by
        // changing its counter, even when the inner loop is well formed.
        if (1..axes.len()).any(|n| self.at(last + n) != "}") {
            return None;
        }
        let mut anchor = None;
        for (&pos, call) in self.calls.range(offset(&owner[0])?..self.terms[last].start) {
            let action = call[3].as_str()?;
            if pos == start {
                continue;
            }
            if imports.contains(action) || self.functions.iter().any(|f| f[2] == action) {
                return None;
            }
            if action == "DialogSetPositionRelative" {
                let i = self.position(pos)?;
                let close = self
                    .terms
                    .partition_point(|t| t.start < offset(&call[1]).unwrap_or(0));
                if i <= eq
                    || call[4] != 6
                    || self.at(i - 1) != ";"
                    || self.at(close) != ";"
                    || close < i + 4
                {
                    return None;
                }
                let args = self.terms[i + 2..close - 1]
                    .split(|t| t.text == ",")
                    .map(|a| a.iter().map(|t| t.text).collect::<String>())
                    .collect::<Vec<_>>();
                if args.len() != 6
                    || args[0] != target
                    || anchor
                        .replace((args[2].clone(), self.terms[i + 2].start))
                        .is_some()
                {
                    return None;
                }
            } else if !matches!(
                action,
                "DialogControlLastCreated"
                    | "DialogLastCreated"
                    | "DialogControlSetPositionRelative"
                    | "DialogControlSetPosition"
                    | "DialogControlSetVisible"
                    | "Color"
                    | "ColorWithAlpha"
                    | "StringExternal"
                    | "StringToText"
                    | "IntToText"
                    | "PlayerGroupAll"
                    | "libNtve_gf_CreateDialogItemImage"
                    | "libNtve_gf_CreateDialogItemLabel"
                    | "libNtve_gf_CreateDialogItemButton"
                    | "libNtve_gf_SetDialogItemImage"
                    | "libNtve_gf_SetDialogItemImage2"
                    | "libNtve_gf_SetDialogItemImageType"
                    | "libNtve_gf_SetDialogItemDesaturated"
                    | "libNtve_gf_SetDialogItemDesaturationColor"
                    | "libNtve_gf_SetDialogItemTooltip"
                    | "libNtve_gf_SetDialogItemText"
            ) {
                return None;
            }
        }
        let (parent, receiver) = anchor?;
        if parent.contains('[') || fixed.get(&parent)?.anchored() {
            return None;
        }
        let (original, prior) = self.startup_point(self.publication(&parent)?)?;
        if original != root || prior >= site {
            return None;
        }
        trace!("{path}: anchor {parent}");
        self.page_reads(name, path, receiver, selected)?;
        Some(Window {
            slots: slots
                .into_iter()
                .map(|slot| (slot, self.terms[eq].line))
                .collect(),
            anchor: Some(parent),
        })
    }

    // A dialog built immediately after the page loop can follow the page
    // selected by any player. The saved anchor is a physical page key, not
    // whichever selection happens to be current at the next load.
    pub(in super::super) fn page_follower(
        &self,
        path: &str,
        fixed: &BTreeMap<String, Window>,
        imports: &Names,
        selected: &Value,
    ) -> Option<(Window, String)> {
        if path.contains(['[', '.'])
            || imports.contains(path)
            || rows(self.widgets, "widgetRetirements").any(|r| r[0] == path)
            || rows(self.widgets, "unprovenGetters").any(|r| r[0] == path)
            || rows(self.widgets, "invalidWrites").any(|r| r == path)
        {
            return None;
        }
        let [init, eq] = self.writes.get(path)?.as_slice() else {
            return None;
        };
        if self.span_text(*init + 1, *init + 3)? != "c_invalidDialogId;" {
            return None;
        }
        self.sentinel(*init, imports)?;
        let getter = self.publication(path)?;
        if self.terms.get(*eq + 1)?.start != getter
            || self.span_text(*eq + 1, *eq + 5)? != "DialogLastCreated();"
        {
            return None;
        }
        let start = rows(self.widgets, "widgetOwners")
            .find(|r| r[0] == path && r[1] == "Dialog")?[2]
            .as_str()?
            .strip_prefix('#')?
            .parse()
            .ok()?;
        let ctor = self.calls.get(&start)?;
        let at = self.position(start)?;
        let end = self
            .terms
            .partition_point(|t| t.start < offset(&ctor[1]).unwrap_or(0));
        if ctor[3] != "DialogCreate"
            || ctor[4] != 6
            || self.at(at.checked_sub(1)?) != "}"
            || self.span_text(end, *eq)?
                != format!(";DialogSetImageVisible(DialogLastCreated(),false);{path}")
        {
            return None;
        }
        let owner = self.containing(at)?;
        let method = owner[2].as_str()?;
        let mut pages = None;
        let mut links = 0;
        for (i, t) in self
            .terms
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == path)
        {
            if i == 0 {
                return None;
            }
            if i + 1 == *init || i + 1 == *eq || self.at(i - 1) == "int" && self.at(i + 1) == ";" {
                continue;
            }
            if i < 2 || self.at(i - 1) != "(" || self.at(i + 1) != "," {
                return None;
            }
            let name = self.at(i - 2);
            if imports.contains(name) || self.functions.iter().any(|f| f[2] == name) {
                return None;
            }
            match name {
                "DialogSetPositionRelative" => {
                    let alias = self.at(i + 4);
                    let pos = self.terms[i - 2].start;
                    let setter = self.calls.get(&pos)?;
                    if setter[4] != 6
                        || self.at(i + 3) != ","
                        || self.span_text(i + 5, i + 11)? != "[EventPlayer()],"
                    {
                        return None;
                    }
                    let row = selected.as_array()?.iter().find_map(|r| {
                        let cols = r.as_str()?.split('\t').collect::<Vec<_>>();
                        match cols.as_slice() {
                            ["SelectionReadback50", "Dialog", source, target, _]
                                if *source == format!("{alias}[i0]") =>
                            {
                                Some(*target)
                            }
                            _ => None,
                        }
                    })?;
                    if !fixed.get(row)?.anchored_cells()
                        || pages.replace(row).is_some_and(|p| p != row)
                    {
                        return None;
                    }
                    links += 1;
                }
                "DialogSetVisible" | "DialogIsVisible" => {}
                "libNtve_gf_CreateDialogItemImage"
                | "libNtve_gf_CreateDialogItemLabel"
                | "libNtve_gf_CreateDialogItemButton"
                    if t.start > getter && self.containing(i)? == owner => {}
                _ => return None,
            }
        }
        let pages = pages?;
        let slot = *self.writes.get(&declaration(pages))?.last()?;
        if links == 0
            || slot >= at
            || self.containing(slot)? != owner
            || self.suspended.contains(method)
        {
            return None;
        }
        // No conditional exit or separate factory may intervene between
        // the proven unconditional page loop and the follower constructor.
        let mut depth = 0_i32;
        for j in self.position(offset(&owner[0])?)?..at {
            match self.at(j) {
                "{" => depth += 1,
                "}" => depth -= 1,
                "if" | "switch" | "return" | "break" | "continue" | "do" | "while" | "?" => {
                    return None
                }
                _ => {}
            }
            if depth == 1 && j > slot && j + 1 != at {
                return None;
            }
        }
        if depth != 1
            || self
                .calls
                .range(self.terms[slot].start..getter)
                .any(|(&pos, call)| {
                    let action = call[3].as_str().unwrap_or("");
                    imports.contains(action)
                        || self.functions.iter().any(|f| f[2] == action)
                        || !(super::simple_setup(action)
                            || matches!(
                                action,
                                "DialogSetPositionRelative"
                                    | "libNtve_gf_SetDialogItemImage"
                                    | "libNtve_gf_SetDialogItemImageType"
                                    | "libNtve_gf_SetDialogItemImage2"
                            )
                            || pos == start)
                })
        {
            return None;
        }
        Some((
            Window {
                slots: BTreeMap::from([(vec![], self.terms[at].line)]),
                anchor: Some(pages.into()),
            },
            pages.into(),
        ))
    }
}
