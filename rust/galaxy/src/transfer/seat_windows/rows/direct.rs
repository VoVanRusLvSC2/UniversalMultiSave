//! A trigger may publish a window before a one-based row loop.
//! Permit only literal asset assignments between the two. The loop
//! counter also serves as the scratch variable for the orphan check.
use super::*;

impl Rows {
    pub(super) fn direct(
        &self,
        w: Words,
        pairs: &[usize],
        create: usize,
        mut i: usize,
        packed: bool,
    ) -> Option<std::ops::Range<usize>> {
        let parent = &self.parent;
        let x = &self.axis;
        let limit = self.width - 1;
        let (start, lowered) = match w.get(create.checked_sub(10)?..create)? {
            ["if", "(", "!", flag, ")", "{", "return", "true", ";", "}"] => {
                let sig = create.checked_sub(29)?;
                let ["bool", _, "(", "bool", _, ",", "bool", run, ")", "{"] =
                    w.get(sig..sig + 10)?
                else {
                    return None;
                };
                if flag != run {
                    return None;
                }
                (sig + 10, false)
            }
            _ => {
                let sig = create.checked_sub(14)?;
                let ["bool", action, "(", ")", "{"] = w.get(sig..sig + 5)? else {
                    return None;
                };
                action.strip_prefix("UMSX_Action")?.parse::<usize>().ok()?;
                (sig + 5, true)
            }
        };
        let ["const", "int", upper, "=", bound, ";", "int", index, ";"] =
            w.get(start..start + 9)?
        else {
            return None;
        };
        if index != x || !ident(upper) || upper == index || parent == x {
            return None;
        }
        if bound.parse::<usize>().ok() != Some(limit)
            && (!ident(bound)
                || (packed || !lowered)
                    && positions(w, &["const", "int", bound, "=", &limit.to_string(), ";"]).count()
                        != 1)
        {
            return None;
        }
        let finish = pairs[start - 1];
        if w.get(i) == Some(&"DialogSetImageVisible") {
            i = consume(w, i, &format!("DialogSetImageVisible({parent},false);"))?;
        }
        if w.get(i) == Some(&"DialogSetVisible") {
            i = consume(
                w,
                i,
                &format!("DialogSetVisible({parent},PlayerGroupAll(),true);"),
            )?;
        }
        while w.get(i) != Some(&x.as_str()) {
            let [asset, "[", slot, "]", "=", literal, ";"] = w.get(i..i + 7)? else {
                return None;
            };
            if !ident(asset)
                || asset == parent
                || slot.parse::<usize>().is_err()
                || !literal.starts_with('"')
                || self
                    .children
                    .iter()
                    .any(|(path, _)| path.strip_suffix("[i0]") == Some(*asset))
            {
                return None;
            }
            i += 7;
        }
        i = consume(w, i, &format!("{x}=1;for(;{x}<={upper};{x}+=1){{"))?;
        let mut fields = BTreeSet::new();
        for (path, kind) in &self.children {
            let root = path.strip_suffix("[i0]")?;
            if !ident(root) || root == x || root == parent || !fields.insert(root) {
                return None;
            }
            let n = match kind.as_str() {
                "Button" => 9,
                "Image" => 12,
                "Label" => 10,
                _ => return None,
            };
            if bare(w.get(i)?) != format!("libNtve_gf_CreateDialogItem{kind}")
                || w.get(i + 2..i + 4)? != [parent.as_str(), ","]
            {
                return None;
            }
            i = call(w, pairs, i, n, "")?;
            let target = format!("{root}[{x}]");
            i = consume(w, i, &format!("{target}=DialogControlLastCreated();"))?;
            while matches!(
                bare(w.get(i)?),
                "libNtve_gf_SetDialogItemImage"
                    | "libNtve_gf_SetDialogItemImageType"
                    | "libNtve_gf_SetDialogItemStyle"
            ) {
                consume(w, i + 1, &format!("({target},"))?;
                i = call(w, pairs, i, 3, "")?;
            }
        }
        if *w.get(i)? != "}" {
            return None;
        }
        i += 1;
        while i < finish && w[i] != "return" {
            if !matches!(
                bare(w[i]),
                "libNtve_gf_SetDialogItemTooltip"
                    | "DialogControlSetEnabled"
                    | "DialogControlSetVisible"
            ) {
                return None;
            }
            let [root, "[", slot, "]", ","] = w.get(i + 2..i + 7)? else {
                return None;
            };
            if !fields.contains(root) || !(1..=limit).contains(&slot.parse().ok()?) {
                return None;
            }
            i = call(w, pairs, i, 3, "")?;
        }
        (consume(w, i, "return true;")? == finish).then_some(start..start + 9)
    }
}
