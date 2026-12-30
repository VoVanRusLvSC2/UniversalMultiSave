//! Resolve one direct call from a MapInit callback to a void factory which
//! publishes the window itself. The factory is never invoked by restoration.
use super::{offset, Index, Names, Value};

impl Index<'_> {
    pub(super) fn publisher(&self, factory: &Value, imports: &Names) -> Option<()> {
        let start = offset(&factory[0])?;
        let name = factory[2].as_str()?;
        let declaration = self.position(start)?;
        if declaration == 0 || self.at(declaration - 1) != "void" || self.at(declaration) != name {
            return None;
        }
        // Reuse the same straight-line, one-DialogCreate proof as a preset
        // returning through the caller's LastCreated cursor.
        self.direct_factory(name, imports)?;
        let mut sites = self.calls.iter().filter(|(_, call)| call[3] == name);
        let (&invoke, call) = sites.next()?;
        if sites.next().is_some() || self.suspended.contains(name) {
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
