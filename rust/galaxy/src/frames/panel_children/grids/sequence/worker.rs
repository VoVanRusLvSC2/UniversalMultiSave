use super::*;
use source::{assignment, span, stocks};

struct Changes<'a> {
    w: Words<'a>,
    packed: bool,
    edits: Vec<WorkerEdit>,
}
impl Changes<'_> {
    fn put(&mut self, i: usize, j: usize, text: String) -> Option<()> {
        if self.packed && !self.w.get(i..)?.starts_with(&tokens(&text).ok()?) {
            return None;
        }
        self.edits.push((
            i,
            j,
            if i == j {
                format!("\n        {text}\n        ")
            } else {
                text
            },
        ));
        Some(())
    }
}

fn id(w: Words, scope: usize) -> Option<usize> {
    w[scope + 1].strip_prefix("UMSW_Run")?.parse().ok()
}
fn parks(
    p: &Program<'_>,
    scope: (usize, usize),
    worker: usize,
    count: usize,
) -> Option<Vec<usize>> {
    let w = p.w;
    let mut list = vec![];
    for i in positions(&w[scope.0..scope.1], &["UMSW_Park", "("]).map(|j| j + scope.0) {
        if !w[i + 2..].starts_with(&[&worker.to_string(), ",", &(list.len() + 1).to_string(), ","])
            || !w[..i].ends_with(&["uwSlot", "="])
        {
            return None;
        }
        list.push(i);
    }
    (list.len() == count).then_some(list)
}

impl Sequence {
    fn end(&self, which: &str) -> String {
        let key = self.key();
        let owner = &self.owner;
        let mut clear = format!(
            "{owner}=c_invalidDialogId; {}=c_invalidDialogControlId;",
            self.tip
        );
        for i in 1..self.width {
            clear += &format!(" {}[{i}]=c_invalidDialogControlId;", self.prefix);
        }
        format!(r#"if (UMSW111_End("{key}",{owner},"{which}")) {{ {clear} }}"#)
    }
    pub(super) fn worker(&mut self, p: &Program<'_>, packed: bool) -> Option<Vec<WorkerEdit>> {
        let w = p.w;
        let mut c = Changes {
            w,
            packed,
            edits: vec![],
        };
        let owner = self.owner.as_str();
        let key = self.key();
        let at = factory::site(p, owner, packed)?;
        let main = span(p, at)?;
        let open = p.pairs[main.0 + 2] + 1;
        let body = &w[open..main.1];
        self.main = id(w, main.0)?;
        let launch = open
            + single(positions(
                body,
                &[
                    "TriggerExecute",
                    "(",
                    &self.trigger,
                    ",",
                    "true",
                    ",",
                    "false",
                    ")",
                    ";",
                ],
            ))?;
        let hide = open
            + single(positions(
                body,
                &["UMSL47_HideDialog", "(", owner, ")", ";"],
            ))?;
        let claim = open
            + single(positions(
                body,
                &[
                    "uwSlot",
                    "=",
                    "UMSW_Claim",
                    "(",
                    &self.main.to_string(),
                    ")",
                    ";",
                ],
            ))?;
        let waits = parks(p, main, self.main, self.limit)?;
        if launch <= at || launch >= waits[0] || hide < *waits.last()? {
            return None;
        }
        let prefix = stocks(p, at, launch)?;
        if prefix.len() + 1 != self.width {
            return None;
        }
        for (n, (a, b, kind)) in prefix.into_iter().enumerate() {
            if kind != 'I'
                || !w[a + 2..].starts_with(&["DialogLastCreated", "(", ")", ","])
                || !w[b..].starts_with(&[
                    &self.prefix,
                    "[",
                    &(n + 1).to_string(),
                    "]",
                    "=",
                    "DialogControlLastCreated",
                    "(",
                    ")",
                    ";",
                ])
            {
                return None;
            }
        }
        let late = stocks(p, launch, hide)?;
        if late.len() != self.locals.len() + 1
            || late[0].0 <= waits[0]
            || late.last()?.0 >= waits[1]
        {
            return None;
        }
        c.put(open + 1, open + 1, "int umsResume111;".into())?;
        c.put(claim + 7, claim + 7, "umsResume111=uwSlot;".into())?;
        c.put(at + 6, at + 6, format!(r#"UMSW111_Open("{key}",{owner});"#))?;
        for (n, (a, b, kind)) in late.into_iter().enumerate() {
            let role = if n == self.locals.len() {
                if kind != 'L' {
                    return None;
                }
                "L"
            } else {
                if kind != 'I' || assignment(w, b)? != self.locals[n] {
                    return None;
                }
                "G"
            };
            let arg = a + 2;
            if !packed && !w[arg..].starts_with(&["DialogLastCreated", "(", ")", ","]) {
                return None;
            }
            c.put(
                arg,
                arg + 3,
                format!("UMSW111_Last(umsResume111,{owner},DialogLastCreated())"),
            )?;
            let pos = if role == "G" { b + 6 } else { b };
            c.put(
                pos,
                pos,
                format!(r#"UMSW111_Add({owner},DialogControlLastCreated(),"{role}");"#),
            )?;
        }
        let mut reads = 0;
        for i in waits[1]..hide {
            if !matches!(
                bare(w[i]),
                "Fade" | "DialogControlFadeTransparency" | "libNtve_gf_SetDialogItemText"
            ) || w[i + 1] != "("
            {
                continue;
            }
            if w[i + 2]
                != if packed {
                    "UMSW111_Last"
                } else {
                    "DialogControlLastCreated"
                }
            {
                continue;
            }
            if !packed && !w[i + 2..].starts_with(&["DialogControlLastCreated", "(", ")", ","]) {
                return None;
            }
            c.put(i+2,i+5,format!(r#"UMSW111_Last(umsResume111,UMSW111_Cell({owner},"L",1),DialogControlLastCreated())"#))?;
            reads += 1;
        }
        if reads == 0 {
            return None;
        }
        for (n, name) in self.locals.iter().enumerate() {
            let column = format!("uwDataint{}", n + 1);
            let load = single(positions(
                &w[open..at],
                &[name, "=", if packed { "UMSW111_Cell" } else { &column }],
            ))? + open;
            if !packed && !w[load + 2..].starts_with(&[&column, "[", "uwSlot", "]", ";"]) {
                return None;
            }
            c.put(
                load + 2,
                load + 6,
                format!(r#"UMSW111_Cell({owner},"G",{column}[uwSlot])"#),
            )?;
            let stores = positions(body, &[&column, "[", "uwSlot", "]", "="])
                .map(|i| i + open + 5)
                .collect::<Vec<_>>();
            if stores.len() != waits.len() {
                return None;
            }
            for (step, i) in stores.into_iter().enumerate() {
                if i <= waits[step]
                    || i >= waits.get(step + 1).copied().unwrap_or(hide)
                    || !packed && !w[i..].starts_with(&[name, ";"])
                {
                    return None;
                }
                let pos = if step == 0 { 0 } else { n + 1 };
                c.put(i, i + 1, format!("UMSW111_Store({owner},{name},{pos})"))?;
            }
        }
        c.put(hide + 5, hide + 5, self.end("main"))?;
        let sites = positions(w, &["(", owner, ","])
            .filter(|&j| j > 0 && bare(w[j - 1]) == "libNtve_gf_CreateDialogItemImage")
            .map(|j| j - 1)
            .collect::<Vec<_>>();
        if sites.len() != self.flashes + 1 {
            return None;
        }
        let side = span(p, sites[0])?;
        self.side = id(w, side.0)?;
        if self.main == self.side {
            return None;
        }
        let sleeps = parks(p, side, self.side, self.flashes + 1)?;
        let draws = stocks(p, side.0, side.1)?;
        if draws.len() != sites.len()
            || !w[side.1 - 7..side.1]
                .ends_with(&["return", "true", ";", "}", "return", "true", ";"])
        {
            return None;
        }
        for (n, (a, b, k)) in draws.into_iter().enumerate() {
            let park = sleeps[n];
            if a != sites[n]
                || k != 'I'
                || b > park
                || n > 0 && a < sleeps[n - 1]
                || !w[park..=call_end(p, park)?].ends_with(&[",", &self.trigger, ")", ";"])
            {
                return None;
            }
            let (after, role) = if n == self.flashes {
                if assignment(w, b)? != self.tip {
                    return None;
                }
                (b + 6, "T")
            } else {
                (b, "A")
            };
            c.put(
                after,
                after,
                format!(r#"UMSW111_Add({owner},DialogControlLastCreated(),"{role}");"#),
            )?;
        }
        let ret = side.1 - 7;
        if packed {
            let code = self.end("side");
            let j = ret.checked_sub(tokens(&code).ok()?.len())?;
            c.put(j, j, code)?;
        } else {
            c.put(ret, ret, self.end("side"))?;
        }
        Some(c.edits)
    }
}
