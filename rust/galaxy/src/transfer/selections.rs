//! Non-owning array references. A selected handle may occur in multiple
//! cells. Preserve the full peer chain and independently check every slot.
use super::{binding_key, Axes, Names, Phase};
use crate::templates::render;

pub mod proof;

pub struct Selection {
    pub target: String,
    pub axes: Axes,
    pub parent: Option<String>,
    pub native: Option<String>,
    pub dialog: bool,
}

fn indexed(key: &str, axes: &Axes) -> String {
    let mut addr = format!("\"{key}\"");
    for (name, _) in axes {
        addr += &format!(r#"+"_"+IntToString({name})"#);
    }
    addr
}

fn volume(axes: &Axes) -> Option<usize> {
    axes.iter().try_fold(1usize, |size, (_, width)| {
        let width = width.parse::<usize>().ok()?;
        size.checked_mul(width)
            .filter(|&n| n > 0 && n < i32::MAX as usize)
    })
}

fn loops(axes: &Axes) -> (String, String) {
    let begin = axes
        .iter()
        .map(|(var, size)| format!("{var}=0; while ({var}<{size}) {{"))
        .collect::<Vec<_>>()
        .join(" ");
    let end = axes
        .iter()
        .rev()
        .map(|(var, _)| format!("{var}+=1; }}"))
        .collect::<Vec<_>>()
        .join(" ");
    (begin, end)
}

fn flatten(body: &str) -> String {
    body.lines().map(str::trim).collect::<Vec<_>>().join(" ")
}
fn locals(axes: &Axes) -> String {
    axes.iter()
        .map(|(name, _)| format!("int {name};"))
        .collect::<Vec<_>>()
        .join("\n    ")
}

impl Selection {
    fn role(&self) -> &'static str {
        if self.dialog {
            "Dialog"
        } else {
            "Control"
        }
    }
    fn key(&self) -> String {
        binding_key(&self.target, self.role())
    }
    fn slots(&self) -> Axes {
        self.axes
            .iter()
            .enumerate()
            .map(|(i, (_, size))| (format!("slot{i}"), size.clone()))
            .collect()
    }
    fn decode(&self) -> String {
        self.axes
            .iter()
            .enumerate()
            .rev()
            .map(|(i, (_, size))| format!("slot{i}=p%{size}; p=p/{size};"))
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn address(&self) -> String {
        indexed(&self.key(), &self.slots())
    }
    fn project(&self, path: &str) -> String {
        // Substitute a complete array selector only. Field names and the
        // destination's own loop indices are not part of this projection.
        let mut cell = path.to_string();
        for (i, (axis, _)) in self.axes.iter().enumerate() {
            cell = cell.replace(&format!("[{axis}]"), &format!("[slot{i}]"));
        }
        cell
    }
    fn size(&self) -> Result<String, String> {
        volume(&self.axes)
            .map(|size| size.to_string())
            .ok_or_else(|| format!("invalid selection dimensions for {}", self.target))
    }
    pub fn target_check(&self) -> Result<String, String> {
        let address = self.address();
        let condition = if self.dialog {
            format!(r#"!UMS_LoadBool({address}+"Live")"#)
        } else {
            let native = self
                .native
                .as_ref()
                .ok_or("selection target lacks a control type")?;
            format!(r#"UMS_LoadInt({address}+"Raw48")!={native}+2"#)
        };
        Ok(render(
            galaxy!("SelectionTarget48"),
            &[
                ("name", &self.key()),
                ("locals", &locals(&self.slots())),
                ("decode", &self.decode()),
                ("condition", &condition),
                ("size", &self.size()?),
            ],
        ))
    }
    pub fn transfer(
        &self,
        phase: Phase,
        field: &str,
        axes: &Axes,
        key_line: &str,
        conflicts: &Names,
    ) -> Result<(String, Vec<String>), String> {
        let mut checks = vec![];
        if !matches!(phase, Phase::Save | Phase::Prepare) {
            return Ok((String::new(), checks));
        }
        let project = |path: &str| {
            let cell = self.project(path);
            if conflicts.contains(path.split(['[', '.']).next().unwrap_or(path)) {
                format!("@global@{cell}")
            } else {
                cell
            }
        };
        let cell = project(&self.target);
        let size = self.size()?;
        if phase == Phase::Save {
            for (i, n) in axes {
                checks.push(format!("        {i}=0; while ({i}<{n}) {{"));
            }
            checks.push(key_line.into());
            checks.push(format!(r#"        if (!UMSF48_CheckSelection(k,UMS_LoadInt(k+"Alias"),{size})) {{ DataTableSetString(true,"UMS.Block","Invalid selection slot "+k); return false; }}"#));
            if self.dialog {
                checks.push(format!(
                    "        {}",
                    galaxy!("DialogVacancyCheck50").trim()
                ));
            }
            if self.dialog || self.native.is_some() {
                checks.push(format!(r#"        if (!UMSF48_Selected{}(k)) {{ DataTableSetString(true,"UMS.Block","Missing selection target "+k); return false; }}"#,self.key()));
            }
            for (i, _) in axes.iter().rev() {
                checks.push(format!("        {i}+=1; }}"));
            }
            let (begin, end) = loops(&self.slots());
            let vacant = if self.dialog {
                render(galaxy!("DialogVacancy50").trim(), &[("field", field)])
            } else {
                String::new()
            };
            let code = render(
                &flatten(galaxy!("SelectionCapture48")),
                &[
                    ("field", field),
                    ("cell", &cell),
                    ("begin", &begin),
                    ("end", &end),
                    ("vacant", &vacant),
                ],
            );
            return Ok((code, checks));
        }
        let owner = self
            .parent
            .as_deref()
            .map(|name| {
                format!(
                    " || !UMSF48_SelectionOwner({},{cell},{})",
                    self.address(),
                    project(name)
                )
            })
            .unwrap_or_default();
        let empty = if self.dialog {
            r#"UMS_LoadInt(k+"Empty50")"#
        } else {
            "c_invalidDialogControlId"
        };
        let code = render(
            &flatten(galaxy!("SelectionRestore48")),
            &[
                ("field", field),
                ("cell", &cell),
                ("owner", &owner),
                ("empty", empty),
                ("decode", &self.decode()),
                ("size", &size),
            ],
        );
        Ok((code, checks))
    }

    pub fn readback(&self, field: &str, axes: &Axes) -> Option<String> {
        if volume(&self.axes)?.checked_mul(volume(axes)?)? > 4096 {
            return None;
        }
        let mut local = axes.clone();
        local.extend(self.slots());
        let parent = self.parent.as_deref().unwrap_or("");
        for name in [field, &self.target, parent] {
            let root = name.split(['[', '.']).next()?;
            if ["savedKey", "selectedItem", "expectedSlot", "scanSlot", "p"].contains(&root)
                || local.iter().any(|(s, _)| s == root)
            {
                return None;
            }
        }
        let address = self.address();
        let (vacancy, invalid) = if self.dialog {
            (
                r#"selectedItem>0 || selectedItem!=UMS_LoadInt(savedKey+"Empty50")"#,
                format!(r#"!UMS_LoadBool({address}+"Live")"#),
            )
        } else {
            (
                "selectedItem!=c_invalidDialogControlId",
                format!(
                    "!UMSF48_SelectionOwner({address},selectedItem,{})",
                    self.project(self.parent.as_deref()?)
                ),
            )
        };
        let key = binding_key(field, self.role());
        let (begin, end) = loops(axes);
        Some(render(
            galaxy!("SelectionVerify50"),
            &[
                ("name", &key),
                ("locals", &locals(&local)),
                ("begin", &begin),
                ("end", &end),
                ("key", &indexed(&key, axes)),
                ("field", field),
                ("size", &self.size().ok()?),
                ("decode", &self.decode()),
                ("vacancy", vacancy),
                ("cell", &self.project(&self.target)),
                ("invalid", &invalid),
            ],
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Selection {
        Selection {
            target: "rows[i0].choice[i1]".into(),
            axes: vec![("i0".into(), "4".into()), ("i1".into(), "2".into())],
            parent: Some("hosts[i1][i0]".into()),
            native: Some("button".into()),
            dialog: false,
        }
    }
    #[test]
    fn project_both_roots_and_preserve_the_selectors_own_axes() {
        let conflicts = Names::from(["rows".into(), "hosts".into()]);
        let (code, _) = plan()
            .transfer(Phase::Prepare, "choice[i0]", &vec![], "", &conflicts)
            .unwrap();
        assert!(code.contains("@global@rows[slot0].choice[slot1],@global@hosts[slot1][slot0]"));
        assert!(code.contains("choice[i0]=@global@rows[slot0].choice[slot1]"));
        assert!(code.contains("slot1=p%2; p=p/2; slot0=p%4; p=p/4;"));
    }
    #[test]
    fn verification_never_silently_truncates_a_large_peer_set() {
        let axes = |n: &str| vec![("i0".into(), n.into())];
        assert!(plan().readback("selected[i0]", &axes("512")).is_some());
        assert!(plan().readback("selected[i0]", &axes("513")).is_none());
        assert!(plan().readback("savedKey", &vec![]).is_none());
    }
}
