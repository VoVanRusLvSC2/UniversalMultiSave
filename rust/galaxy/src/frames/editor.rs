//! Plan a handler edit against its original source. GUI order assigns owners,
//! even to handlers without a wait. Only the matching action range is replaced.
use super::{
    accounting::{self, Inventory, Worker},
    action_section, entry,
    gui::Edit,
    handlers,
    recursive::HelpersIndex,
    timers, visual,
};
use crate::{
    effects::{Effects, Range},
    inline::Sites,
    source::ScalarText,
    tokens, Kind,
};
use std::collections::{HashMap, HashSet};

pub type Preamble = (String, usize, usize, usize, usize);
pub type Libraries = Vec<(String, usize)>;

pub struct Candidates<'a> {
    source: &'a str,
    items: Vec<(handlers::Handler, Option<usize>)>,
    pub libraries: Libraries,
}

pub struct Job {
    pub owner: usize,
    pub name: String,
    pub body: String,
    pub nested: bool,
    initializes: bool,
    film: bool,
    span: Range,
    section: Option<usize>,
    sites: usize,
}

pub struct Prepared {
    pub actions: String,
    expected: Inventory,
    converted: usize,
}

pub struct Accepted {
    pub uid: String,
    pub worker: String,
    pub invoke: String,
    pub edit: Edit,
}

impl<'a> Candidates<'a> {
    pub fn scan(
        effects: &Effects,
        source: &'a str,
        names: &[String],
        identifiers: HashSet<String>,
        helpers: &HelpersIndex,
    ) -> Result<Self, String> {
        let (handlers, libraries) =
            handlers::handlers(effects, source, names, identifiers, helpers)?;
        let view = ScalarText::new(source);
        let items = handlers
            .into_iter()
            .map(|handler| {
                let (a, b) = handler.1;
                let position = action_section::position(view.slice(a, b));
                (handler, position)
            })
            .collect();
        Ok(Self {
            source,
            items,
            libraries,
        })
    }

    pub fn needs_tree(&self) -> bool {
        self.items.iter().any(|(_, position)| position.is_none())
    }

    pub fn jobs(
        self,
        film: bool,
        preambles: Vec<Preamble>,
    ) -> Result<(Vec<Job>, Libraries), String> {
        let source = self.source;
        let mut guards = HashMap::new();
        for (name, start, cond, guard, end) in preambles {
            if let Some(name) = name.strip_suffix("_Func") {
                if guards
                    .insert(name.to_owned(), (start, cond, guard, end))
                    .is_some()
                {
                    return Err(format!("Ambiguous action boundary for {name}"));
                }
            }
        }
        let view = ScalarText::new(source);
        let mut jobs = vec![];
        for (index, (handler, mut section)) in self.items.into_iter().enumerate() {
            let (name, (a, b), waits, movies, nested, suspends, initializes) = handler;
            let original = view.slice(a, b);
            let sites = waits + if film { movies } else { 0 };
            if sites == 0 && !nested && !suspends && visual::lower_fades(original)? == original {
                continue;
            }
            let mut body = original.to_owned();
            if section.is_none() {
                if let Some(&(start, cond, guard, end)) = guards.get(&name) {
                    if start.checked_add(1) != Some(a)
                        || !(a <= cond && cond <= guard && guard < end && end <= b)
                    {
                        return Err(format!("Invalid editor action boundary for {name}"));
                    }
                    // Recovery proved this action guard. Bare locals may be
                    // declared in the worker too, but never replay initializers
                    // or discard a value written by a condition block.
                    if safe_prefix(view.slice(a, cond), cond == guard)? {
                        section = Some(guard - a);
                        body.insert_str(view.byte(guard) - view.byte(a), "// Actions\n");
                    }
                }
            }
            jobs.push(Job {
                owner: index + 1,
                name,
                body,
                nested,
                initializes,
                film,
                span: (a, b),
                section,
                sites,
            });
        }
        Ok((jobs, self.libraries))
    }
}

fn safe_prefix(prefix: &str, no_conditions: bool) -> Result<bool, String> {
    let mut stream = tokens(prefix);
    while let Some(token) = stream.next() {
        let ty = token.map_err(|e| e.to_string())?;
        if !no_conditions
            || ty.kind != Kind::Name
            || !matches!(stream.next(),Some(Ok(t)) if t.kind==Kind::Name)
            || !matches!(stream.next(),Some(Ok(t)) if t.text==";")
        {
            return Ok(false);
        }
    }
    Ok(true)
}

impl Job {
    pub fn check(&self, effects: &Effects, helpers: &HelpersIndex) -> Result<(), String> {
        if self.initializes {
            return Err("initialization trigger".into());
        }
        let prefix = match self.section {
            Some(pos) => &self.body[..ScalarText::new(&self.body).byte(pos)],
            None => &self.body,
        };
        if !effects.wait_calls(prefix)?.is_empty() || handlers::nested_call(prefix, helpers)? {
            return Err("suspension before trigger actions".into());
        }
        Ok(())
    }

    pub fn prepare(
        &mut self,
        effects: &Effects,
        code: &str,
        expanded: &str,
    ) -> Result<Prepared, String> {
        let body = visual::lower_fades(expanded)?;
        let mut expected = accounting::inventory(effects, &body, self.film)?;
        self.sites = expected.waits + expected.films;
        let (actions, converted) = timers::lower(&body, code)?;
        expected.waits += converted;
        self.sites += converted;
        Ok(Prepared {
            actions,
            expected,
            converted,
        })
    }

    pub fn audit(
        &self,
        code: &str,
        prepared: Prepared,
        worker: &str,
        sites: usize,
        actors: usize,
        chain: &Sites,
    ) -> Result<Vec<String>, String> {
        let input = Worker {
            name: &self.name,
            owner: self.owner,
            sites,
            actors,
            converted: prepared.converted,
            inlined: !chain.is_empty(),
        };
        let result = accounting::audit(code, worker, input, prepared.expected)?;
        let mut notes = result.before_calls;
        for (target, depth) in chain {
            notes.push(format!("InlinedCall\t{depth}\t{} -> {target}", self.name));
        }
        notes.extend(result.after_calls);
        Ok(notes)
    }

    pub fn accept(&self, worker: &str) -> Result<Accepted, String> {
        let pos = self
            .section
            .ok_or_else(|| format!("Missing editor action boundary for {}", self.name))?;
        let owner = self.owner as u32;
        let (worker, invoke) = entry::bridge(worker, owner)?;
        let uid = super::gui::Dispatch::Trigger.id(owner);
        let edit = (self.span.0 + pos, self.span.1, entry::action(&invoke));
        Ok(Accepted {
            uid,
            worker,
            invoke,
            edit,
        })
    }

    pub fn reject(
        &self,
        reason: &str,
        body: String,
        guarded: usize,
    ) -> (usize, Option<Edit>, Vec<String>) {
        let name = &self.name;
        let count = self.sites;
        let mut notes = vec![format!("Blocked\t{count}\t{name} while active ({reason})")];
        let edit = (guarded > 0).then(|| {
            notes.push(format!("GuardedWait\t{guarded}\t{name} (cancel only)"));
            (self.span.0, self.span.1, body)
        });
        if count > guarded || self.nested {
            notes.push(format!(
                "NativeWait\t{}\t{name} ({reason})",
                count.saturating_sub(guarded)
            ));
        }
        (count, edit, notes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        frames::registrations::patch,
        inline::{Helpers, Names},
    };
    fn helpers() -> HelpersIndex {
        HelpersIndex::new(Helpers::new(), Names::new(), Helpers::new())
    }

    fn scan(code: &str) -> Candidates<'_> {
        Candidates::scan(
            &Effects::catalog(),
            code,
            &handlers::names(code).unwrap(),
            HashSet::new(),
            &helpers(),
        )
        .unwrap()
    }

    const SOURCE: &str = r#"trigger gt_Idle;
trigger gt_Work;
bool gt_Idle_Func(bool testConds,bool runActions){return true;}
bool gt_Work_Func(bool testConds,bool runActions){/* 🌐 */
if (testConds) { if(!Ready()) {return false;} }
if (!runActions) {return true;}
Wait(1,c_timeGame);
return true;}
"#;

    fn preamble() -> Preamble {
        let at = |s: &str| SOURCE[..SOURCE.find(s).unwrap()].chars().count();
        (
            "gt_Work_Func".into(),
            at("{/*"),
            at("if (test"),
            at("if (!run"),
            at("Wait("),
        )
    }

    #[test]
    fn unlabeled_locals_require_a_plain_declaration_and_no_condition_writes() {
        assert!(safe_prefix("/* init */ doodad prop; int n;", true).unwrap());
        assert!(safe_prefix(
            "// ignore
",
            false
        )
        .unwrap());
        for text in [
            "int id=Next();",
            "id=1;",
            "Next();",
            "int[Next()] ids;",
            "unit u; u=EventUnit();",
        ] {
            assert!(!safe_prefix(text, true).unwrap());
        }
        assert!(!safe_prefix("int n;", false).unwrap());
    }

    #[test]
    fn fallback_guard_retains_unicode_prefix_and_original_owner() {
        let (jobs, _) = scan(SOURCE).jobs(false, vec![preamble()]).unwrap();
        assert_eq!(jobs.len(), 1);
        let job = &jobs[0];
        assert_eq!(job.owner, 2);
        job.check(&Effects::catalog(), &helpers()).unwrap();
        assert!(job.body.contains("// Actions\nif (!runActions)"));
        let accepted = job.accept("worker").unwrap();
        assert_eq!(accepted.uid, "AB180002");
        let text = patch(SOURCE, vec![accepted.edit]).unwrap();
        assert!(text.starts_with(SOURCE.split("if (!run").next().unwrap()));
        assert!(text.contains("UMSW_Run2();"));
        assert!(!text.contains("Wait("));
    }
    #[test]
    fn reject_invalid_guards_and_never_let_a_prologue_wait_escape() {
        let mut bad = preamble();
        bad.3 = bad.4 + 1;
        assert!(scan(SOURCE).jobs(false, vec![bad]).is_err());
        assert!(scan(SOURCE)
            .jobs(false, vec![preamble(), preamble()])
            .is_err());
        let src = SOURCE.replace(
            "if (!runActions)",
            "Wait(2,0);\n// Actions\nif (!runActions)",
        );
        let (jobs, _) = scan(&src).jobs(false, vec![]).unwrap();
        let err = jobs[0].check(&Effects::catalog(), &helpers()).unwrap_err();
        assert_eq!(err, "suspension before trigger actions");
        let (count, change, notes) = jobs[0].reject(&err, "guarded".into(), 1);
        assert_eq!(count, 2);
        assert!(change.is_some());
        assert!(notes.last().unwrap().starts_with("NativeWait\t1\t"));
    }

    #[test]
    fn only_audited_actions_contribute_continuation_notes() {
        let (mut jobs, _) = scan(SOURCE).jobs(false, vec![preamble()]).unwrap();
        let mut job = jobs.pop().unwrap();
        let prepare = |job: &mut Job| {
            job.prepare(&Effects::catalog(), SOURCE, "Wait(1,0);")
                .unwrap()
        };
        let plan = prepare(&mut job);
        assert!(job.audit(SOURCE, plan, "worker", 0, 0, &vec![]).is_err());
        let plan = prepare(&mut job);
        let notes = job
            .audit(SOURCE, plan, "worker", 1, 0, &vec![("Child".into(), 1)])
            .unwrap();
        assert_eq!(
            notes,
            [
                "InlinedCall\t1\tgt_Work -> Child",
                "ResumableWait\t1\tgt_Work"
            ]
        );
    }
}
