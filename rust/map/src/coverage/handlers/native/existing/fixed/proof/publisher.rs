//! Resolve one direct call from a MapInit callback to a void factory which
//! publishes the window itself. The factory is never invoked by restoration.
use super::{offset, simple_setup, Index, Names, Value};

// These methods change child controls, never the active dialog cursor.
// The ordinary child transfer still owns their property coverage.
pub(super) fn decoration(name: &str) -> bool {
    simple_setup(name)
        || matches!(
            name,
            "DialogControlSetPositionRelative"
                | "DialogControlFadeTransparency"
                | "IntToText"
                | "libNtve_gf_SetDialogItemStyle"
                | "libNtve_gf_SetDialogItemDesaturationColor"
                | "libNtve_gf_SetDialogItemMinimumValue"
                | "libNtve_gf_SetDialogItemMaximumValue"
                | "libNtve_gf_SetDialogItemCurrentValue"
                | "libNtve_gf_SetDialogItemImage"
                | "libNtve_gf_SetDialogItemImageType2"
                | "libNtve_gf_SetDialogItemTooltip"
                | "libNtve_gf_SetDialogItemColor"
                | "libNtve_gf_SetDialogItemFillColor"
                | "libNtve_gf_SetDialogItemText"
        )
}

impl Index<'_> {
    // A window may be published before the constructor loops over its
    // controls. Require straight-line execution through publication. Then
    // validate the tail, including any direct child-only helper, separately.
    fn decorated(&self, factory: &Value, getter: usize, imports: &Names) -> Option<()> {
        let start = offset(&factory[0])?;
        let end = offset(&factory[1])?;
        let factory_name = factory[2].as_str()?;
        if imports.contains(factory_name)
            || self
                .functions
                .iter()
                .filter(|f| f[2] == factory_name)
                .count()
                != 1
            || !(start < getter && getter < end)
        {
            return None;
        }
        let prefix = self
            .terms
            .get(self.position(start)?..self.position(getter)?)?;
        if prefix.iter().any(|t| {
            matches!(
                t.text,
                "if" | "switch" | "while" | "for" | "do" | "return" | "?" | "&&" | "||"
            )
        }) {
            return None;
        }
        let mut count = 0;
        for (&pos, call) in self.calls.range(start..end) {
            let name = call[3].as_str()?;
            if self.anchor_site == Some(pos) || self.final_refresh(factory, pos, imports) {
                continue;
            }
            if imports.contains(name) || self.suspended.contains(name) {
                return None;
            }
            if pos < getter && name == "DialogCreate" && call[4] == 6 {
                count += 1;
                continue;
            }
            let mut defs = self.functions.iter().filter(|f| f[2] == name);
            let builtin = if pos < getter {
                simple_setup(name)
            } else {
                // This NativeLib setter only changes the control's hit test.
                // All argument calls, imports and local overrides still pass
                // the same scan. It grants no child reconstruction rights.
                decoration(name) || (name == "libNtve_gf_SetDialogItemAcceptMouse" && call[4] == 3)
            };
            if builtin {
                if defs.next().is_some() {
                    return None;
                }
                continue;
            }
            let helper = defs.next()?;
            let a = offset(&helper[0])?;
            let b = offset(&helper[1])?;
            if pos < getter
                || a >= b
                || defs.next().is_some()
                || self.at(self.position(a)?.checked_sub(1)?) != "void"
            {
                return None;
            }
            for (_, child) in self.calls.range(a..b) {
                let method = child[3].as_str()?;
                if !decoration(method)
                    || imports.contains(method)
                    || self.functions.iter().any(|f| f[2] == method)
                {
                    return None;
                }
            }
            self.cursor(a, b, &Default::default(), imports)?;
        }
        (count == 1).then_some(())
    }

    pub(super) fn publisher(&self, factory: &Value, getter: usize, imports: &Names) -> Option<()> {
        let start = offset(&factory[0])?;
        let name = factory[2].as_str()?;
        let declaration = self.position(start)?;
        if declaration == 0 || self.at(declaration - 1) != "void" || self.at(declaration) != name {
            return None;
        }
        // Reuse the same straight-line, one-DialogCreate proof as a preset
        // returning through the caller's LastCreated cursor.
        self.direct_factory(name, imports)
            .or_else(|| self.decorated(factory, getter, imports))?;
        let mut sites = self.calls.iter().filter(|(_, call)| call[3] == name);
        let (&invoke, call) = sites.next()?;
        // On the relative path decorated() has checked the complete call
        // graph including the sole allowed non-blocking final refresh.
        if sites.next().is_some() || (self.suspended.contains(name) && self.anchor_site.is_none()) {
            return None;
        }

        // An address taken as a funcref or a trigger callback name would
        // permit an additional invocation outside the visible call graph.
        let quoted = format!("\"{name}\"");
        for (i, t) in self.terms.iter().enumerate() {
            if t.text == quoted {
                return None;
            }
            if t.text != name || t.start == invoke {
                continue;
            }
            if i == 0 || self.at(i - 1) != "void" || self.at(i + 1) != "(" {
                return None;
            }
        }

        let caller = self.functions.get(offset(&call[2])?)?;
        let end = offset(&call[1])?;
        let tail = self.terms.partition_point(|t| t.start < end);
        if tail == 0
            || self.at(tail - 1) != ")"
            || self.at(tail) != ";"
            || self.at(self.position(invoke)?) != name
        {
            return None;
        }
        self.init_prefix(caller, invoke, self.terms.get(tail)?.start, imports)?;
        // The helper may have published its handle, but a caller can still
        // move it relative to another object or pass it to an opaque callee.
        self.cursor(end, offset(&caller[1])?, &Default::default(), imports)
    }
}
