//! Coordinate boundary between Recovery (UTF-16), Galaxy source views
//! (Unicode scalar positions) and Rust slices (byte positions).
use serde_json::Value;

use crate::source::ScalarText;

pub(crate) struct Coordinates<'a> {
    scalars: ScalarText<'a>,
    offsets: Positions,
    length: usize,
}

impl<'a> Coordinates<'a> {
    pub(crate) fn new(source: &'a str, parsed: &str) -> Self {
        Self {
            scalars: ScalarText::new(source),
            offsets: Positions::new(parsed),
            length: source.chars().count(),
        }
    }
    pub(crate) fn byte(&self, utf16: usize, prefix: usize) -> Option<usize> {
        let pos = self.offsets.scalar(utf16);
        if self.offsets.scalar(utf16.saturating_add(1)) == pos {
            return None;
        }
        let local = pos.checked_sub(prefix)?;
        (local <= self.length).then(|| self.scalars.byte(local))
    }
}

#[derive(Default, Debug)]
pub struct Positions {
    // Store only low surrogates. Most scripts need no allocation.
    low: Vec<usize>,
}

impl Positions {
    pub fn new(source: &str) -> Self {
        let mut low = Vec::new();
        // Continuation bytes and the leading bytes of BMP characters are < 0xf0.
        if source.as_bytes().iter().any(|b| *b >= 0xf0) {
            for (index, ch) in source.chars().enumerate() {
                if ch.len_utf16() == 2 {
                    low.push(index + low.len() + 1);
                }
            }
        }
        Self { low }
    }

    pub fn identity(&self) -> bool {
        self.low.is_empty()
    }

    pub fn scalar(&self, offset: usize) -> usize {
        offset - self.low.partition_point(|&unit| unit < offset)
    }

    fn adjust(&self, value: &mut Value) -> Result<(), String> {
        let offset = value
            .as_i64()
            .ok_or("expected an integer source position")?;
        // Negative positions mark missing or synthetic nodes.
        if let Ok(index) = usize::try_from(offset) {
            *value = self.scalar(index).into();
        }
        Ok(())
    }

    fn columns(&self, row: &mut Value, cols: &[usize]) -> Result<(), String> {
        for &column in cols {
            self.adjust(
                row.get_mut(column)
                    .ok_or_else(|| format!("missing column {column}"))?,
            )?;
        }
        Ok(())
    }

    fn vector(&self, values: &mut Value) -> Result<(), String> {
        for offset in array(values)? {
            self.adjust(offset)?;
        }
        Ok(())
    }

    pub fn tree(&self, tree: &mut Value) -> Result<(), String> {
        if let Some(widgets) = tree.get_mut("widgets").filter(|v| !v.is_null()) {
            self.widgets(widgets)?;
        }
        for (key, cols) in [
            ("functions", &[0, 1][..]),
            ("calls", &[0, 1]),
            ("nodes", &[0, 1]),
            ("preambles", &[0, 1, 2, 3]),
        ] {
            for row in rows(tree, key)? {
                self.columns(row, cols).map_err(|e| format!("{key}: {e}"))?;
            }
        }
        Ok(())
    }

    /// Convert only source coordinates. IDs, dimensions, player slots and
    /// strings inside the same records must retain their literal values.
    pub fn widgets(&self, facts: &mut Value) -> Result<(), String> {
        const FIELDS: &[(&str, &[usize])] = &[
            ("constructors", &[0]),
            ("placements", &[1]),
            ("factorySites", &[1]),
            ("delayedChildren", &[2]),
            ("claimSlots", &[2]),
            ("assignmentAxes", &[2]),
            // Host and template claims are joined against registration
            // offsets. Keep the block identity in the same coordinate system.
            ("panelRoots", &[2, 3]),
            ("panelSites", &[4, 5, 6]),
            ("dialogPublications", &[1]),
            ("buttonTransfers", &[2]),
            ("recipes", &[4]),
            ("unboundChildren", &[2]),
            ("anonymousPlans", &[2]),
            ("delayedParents", &[1, 2, 3]),
            ("helperControls", &[4, 5]),
            ("widgetRetirements", &[2]),
            ("literalSlots", &[2]),
            ("projectedSlots", &[2]),
            ("pendingControlSlots", &[2]),
            ("unprovenGetters", &[2]),
            ("directWidgets", &[2]),
            ("registrations", &[2]),
            ("overwrittenClaims", &[1, 2]),
            ("startupAnchors", &[2]),
            ("loopPublications", &[2]),
            ("literalCells", &[2]),
        ];
        for &(key, cols) in FIELDS {
            for row in rows(facts, key)? {
                self.columns(row, cols).map_err(|e| format!("{key}: {e}"))?;
            }
        }
        // Anonymous owner identities encode the constructor's text position.
        for (key, col) in [
            ("widgetOwners", 2),
            ("helperControls", 3),
            ("dialogAliases", 1),
            ("localRetirements", 1),
            ("cursorCandidates", 1),
        ] {
            for row in rows(facts, key)? {
                let owner = row
                    .get_mut(col)
                    .ok_or_else(|| format!("{key}: missing owner"))?;
                if let Some(index) = owner
                    .as_str()
                    .and_then(|s| s.strip_prefix('#'))
                    .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    *owner = format!("#{}", self.scalar(index)).into();
                }
            }
        }
        for plan in rows(facts, "anonymousPlans")? {
            for site in array(plan.get_mut(4).ok_or("missing anonymous sites")?)? {
                self.columns(site, &[2, 3, 4])?;
            }
        }
        for key in ["startupCaptions", "layoutGroups", "broadcasts"] {
            for item in rows(facts, key)? {
                for name in ["decl", "stop"].into_iter().chain(
                    ["capture", "start"]
                        .into_iter()
                        .filter(|_| key == "broadcasts"),
                ) {
                    self.adjust(
                        item.get_mut(name)
                            .ok_or_else(|| format!("{key}: missing {name}"))?,
                    )?;
                }
                if key == "layoutGroups" {
                    for part in rows(item, "parts")? {
                        self.columns(part, &[2, 3, 4])?;
                    }
                }
            }
        }
        for row in rows(facts, "atomicWindows")? {
            let group = array(row)?;
            if group.len() == 4 {
                self.vector(&mut group[3])?;
            }
        }
        for key in ["startupAnchors", "loopPublications", "literalCells"] {
            for item in rows(facts, key)? {
                let row = array(item)?;
                let sites = row
                    .get_mut(3)
                    .ok_or_else(|| format!("{key}: missing sites"))?;
                if key == "literalCells" {
                    for pair in array(sites)? {
                        self.vector(pair)?;
                    }
                } else {
                    self.vector(sites)?;
                }
                if key == "startupAnchors" {
                    if row.len() == 5 {
                        self.columns(&mut row[4], &[0])?;
                    }
                } else {
                    for reset in array(row.get_mut(4).ok_or("missing resets")?)? {
                        self.columns(reset, &[0])?;
                    }
                }
            }
        }
        if let Some(late) = facts.get_mut("late") {
            self.vector(late)?;
        }
        Ok(())
    }
}

fn array(value: &mut Value) -> Result<&mut [Value], String> {
    value
        .as_array_mut()
        .map(Vec::as_mut_slice)
        .ok_or_else(|| "expected source records".to_string())
}

fn rows<'a>(facts: &'a mut Value, key: &str) -> Result<&'a mut [Value], String> {
    let object = facts.as_object_mut().ok_or("expected a Recovery object")?;
    match object.get_mut(key) {
        Some(value) => array(value).map_err(|e| format!("{key}: {e}")),
        None => Ok(&mut []),
    }
}

/// Recovery may include trailing comments in the function range. Only
/// a matched lexical closing brace is a valid insertion point.
pub fn entry_span(
    source: &str,
    positions: &Positions,
    offsets: [usize; 3],
) -> Option<(usize, usize, usize)> {
    let [start, open, limit] = offsets.map(|i| positions.scalar(i));
    if !(start < open && open < limit) {
        return None;
    }
    let byte = source.char_indices().nth(open)?.0;
    let tail = source.get(byte..)?;
    if !tail.starts_with('{') {
        return None;
    }
    let end = tail
        .char_indices()
        .chain(std::iter::once((tail.len(), '\0')))
        .nth(limit - open)?
        .0;
    let mut depth = 0usize;
    for token in crate::tokens(&tail[..end]) {
        let token = token.ok()?;
        match token.text {
            "{" => depth += 1,
            "}" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some((start, open + 1, open + token.start));
                }
            }
            _ => (),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn scalar_boundaries() {
        let input = "Ж中😀🦀\n𐐷!";
        let map = Positions::new(input);
        for (i, (byte, _)) in input
            .char_indices()
            .chain(std::iter::once((input.len(), '\0')))
            .enumerate()
        {
            assert_eq!(map.scalar(input[..byte].encode_utf16().count()), i);
        }
        assert!(Positions::new("Résumé 俄語").identity());
    }
    #[test]
    fn references_and_literals_use_different_units() {
        let mut data = json!({"functions":[[4,10,10]], "preambles":[[0,2,4,10,4]],"widgets":{
            "helperControls":[[4,4,4,"#10",4,10]],"widgetOwners":[[4,4,"field#10"]],
            "literalCells":[[10,4,4,[[4,10]],[[10,4]]]],
            "panelRoots":[["p","w",10,4,"i"]],
            "panelSites":[["x","p","Image","layout",10,7,4,["i","4"]]],
            "layoutGroups":[{"decl":4,"stop":10,"parts":[[4,4,4,10,10]]}],
            "anonymousPlans":[[4,4,4,null,[[4,4,4,10,10]]]],"late":[4,10]
        }});
        Positions::new("😀🦀abcdef").tree(&mut data).unwrap();
        assert_eq!(data["functions"], json!([[2, 8, 10]]));
        assert_eq!(data["preambles"], json!([[0, 1, 2, 8, 4]]));
        let w = &data["widgets"];
        assert_eq!(w["helperControls"][0], json!([4, 4, 4, "#8", 2, 8]));
        assert_eq!(w["widgetOwners"][0][2], "field#10");
        assert_eq!(w["literalCells"][0], json!([10, 4, 2, [[2, 8]], [[8, 4]]]));
        assert_eq!(w["layoutGroups"][0]["parts"][0], json!([4, 4, 2, 8, 8]));
        assert_eq!(w["anonymousPlans"][0][4][0], json!([4, 4, 2, 8, 8]));
        assert_eq!(w["panelRoots"][0], json!(["p", "w", 8, 2, "i"]));
        assert_eq!(
            w["panelSites"][0],
            json!(["x", "p", "Image", "layout", 8, 5, 2, ["i", "4"]])
        );
        assert_eq!(w["late"], json!([2, 8]));
    }
    #[test]
    fn malformed_records_do_not_panic() {
        let pos = Positions::new("😀");
        for mut record in [
            json!({"loopPublications":[[]]}),
            json!({"late":[null]}),
            json!({"constructors":[["x"]]}),
        ] {
            assert!(pos.widgets(&mut record).is_err());
        }
    }
    #[test]
    fn lexical_body_excludes_trailing_trivia() {
        let code = "//😀\nvoid Init(){if(true) {f(\"}\");}} // }";
        let input = Positions::new(code);
        let opening = code.find('{').unwrap();
        let limit = code.encode_utf16().count();
        let offsets = [5, code[..opening].encode_utf16().count(), limit];
        let (start, open, stop) = entry_span(code, &input, offsets).unwrap();
        assert_eq!(start, 4);
        assert_eq!(
            code.chars()
                .skip(open)
                .take(stop - open)
                .collect::<String>(),
            "if(true) {f(\"}\");}"
        );
        assert!(entry_span(code, &input, [5, offsets[1], limit - 6]).is_none());
    }
}
