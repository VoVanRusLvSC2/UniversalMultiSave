//! Link a compiled scenario into the two exports consumed by the editor and game.
//! Resolve all insertion sites in the untouched script first. Searching the
//! combined output would let an injected helper impersonate an author trigger.
use crate::{
    calls::{self, Syntax},
    frames::cinema,
    source::ScalarText,
    Kind,
};

mod helpers;
pub use helpers::verify_helpers;

const LOAD: &str = "libA55E0401_gf_LoadUMS";
pub const BIND: &str = "UMS_BindScenario();";
const INIT: &str = "libA55E0401_InitLib";

pub struct Scenario<'a> {
    pub id: &'a str,
    pub adapter: &'a str,
    pub workers: &'a str,
    pub events: &'a str,
    /// None for a map without cinema, otherwise whether it uses campaign playback.
    pub cinema: Option<bool>,
}
#[derive(Debug)]
pub struct Linked {
    pub game: String,
    pub editor: String,
}

struct Locations {
    load_end: usize,
    owner: usize,
    helpers: usize,
    workers: Option<usize>,
}
pub struct LoadSite<'s> {
    pub start: usize,
    pub end: usize,
    pub id: &'s str,
}

fn validated_load<'s>(syntax: &Syntax<'s>, expected: Option<&str>) -> Result<LoadSite<'s>, String> {
    let markers = calls::direct(syntax, LOAD);
    let [load] = markers.as_slice() else {
        return Err(
            "Expected one direct GUI load_UMS action in a map trigger. Save and export again."
                .into(),
        );
    };
    if load.literal.is_none_or(|s| {
        s.is_empty() || s.len() > 48 || !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    }) {
        return Err(
            "Set a literal map ID in load_UMS so the editor can preload both files.".into(),
        );
    }
    let id = load.literal.unwrap();
    if expected.is_some_and(|value| value != id) {
        return Err("The map ID changed while preparing the script.".into());
    }
    Ok(LoadSite {
        start: load.start,
        end: load.end,
        id,
    })
}

pub fn load_site<'s>(script: &'s str, expected: Option<&str>) -> Result<LoadSite<'s>, String> {
    validated_load(&Syntax::parse(script)?, expected)
}

fn locate(script: &str, id: &str) -> Result<Locations, String> {
    let syntax = Syntax::parse(script)?;
    let load = validated_load(&syntax, Some(id))?;
    let ts = &syntax.items;
    let (mut owner, mut workers, mut helpers) = (None, None, None);
    let mut i = 0;
    while i < ts.len() {
        let start = ts[i].start;
        if ts[i].text == "{" {
            i = syntax.closes[i] + 1;
            continue;
        }
        if i + 2 >= ts.len()
            || ts[i].kind != Kind::Name
            || ts[i + 1].kind != Kind::Name
            || ts[i + 2].text != "("
        {
            i += 1;
            continue;
        }
        let brace = syntax.closes[i + 2] + 1;
        if ts.get(brace).is_none_or(|t| t.text != "{") {
            i = brace;
            continue;
        }
        let end = syntax.closes[brace];
        let name = ts[i + 1].text;
        if name == INIT {
            helpers = None;
        } else if start < load.start {
            helpers.get_or_insert(start);
        }
        if ts[i].text == "bool" && name.starts_with("gt_") && name.ends_with("_Func") {
            workers.get_or_insert(start);
        }
        if ts[brace].end <= load.start && load.end <= ts[end].start {
            owner = Some(start);
        }
        i = end + 1;
    }
    let owner = owner.ok_or("Cannot find the initialization function.")?;
    Ok(Locations {
        load_end: load.end,
        owner,
        helpers: helpers.unwrap_or(owner),
        workers,
    })
}

impl Scenario<'_> {
    pub fn link(&self, script: &str) -> Result<Linked, String> {
        let marks = locate(script, self.id)?;
        let film = self.cinema.map(cinema::module).unwrap_or_default();
        let adapter = if film.is_empty() {
            self.adapter.to_owned()
        } else {
            self.adapter.replace(&film, "")
        };
        let mut edits = Vec::new();
        // Keep the loader's controls outside the observer rewrite. The editor
        // puts helpers, event definitions and worker code in one Custom Script.
        let running = !self.events.is_empty() || !self.workers.is_empty();
        let editor = if running {
            let at = marks
                .workers
                .ok_or("Cannot find the first map trigger for scenario workers.")?;
            if at > marks.owner {
                return Err(
                    "Scenario workers would be declared after their first consumer.".into(),
                );
            }
            edits.push((at, format!("{}{}\n", self.events, self.workers)));
            format!("{film}\n{}{}\n{adapter}", self.events, self.workers)
        } else {
            self.adapter.to_string()
        };
        if film.is_empty() {
            edits.push((marks.owner, format!("{adapter}\n")));
        } else {
            // Helpers precede workers on equal anchors. A cinematic adapter
            // can reference the runtime, so it follows workers on ties.
            edits.insert(0, (marks.helpers, format!("{film}\n")));
            edits.push((marks.owner, adapter));
        }
        edits.push((marks.load_end, format!("\n    {BIND}")));
        edits.sort_by_key(|e| e.0);
        let source = ScalarText::new(script);
        let mut game = String::with_capacity(script.len() + editor.len() + BIND.len() + 8);
        let mut last = 0;
        for (at, fragment) in edits {
            game.push_str(source.slice(last, at));
            game.push_str(&fragment);
            last = at;
        }
        game.push_str(source.slice(last, script.chars().count()));
        Ok(Linked { game, editor })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Scenario<'static> {
        Scenario {
            id: "World_7",
            adapter: "void UMS_BindScenario() {}\n",
            workers: "void Worker() {}",
            events: "void Event() {}\n",
            cinema: None,
        }
    }
    const CALL: &str = r#"libA55E0401_gf_LoadUMS("World_7", loc("x;y"), 1);"#;
    #[test]
    fn uses_actual_function_spans_and_keeps_author_text() {
        let prefix = "/* bool gt_Decoy_Func() { }\n 🗺 */\nbool gt_Game_Func(bool a);\n";
        let trigger = "bool  gt_Game_Func\n(bool a) { return a; }\n";
        let script = format!("{prefix}{trigger}void Start () {{ {CALL} }}");
        let p = plan();
        let out = p.link(&script).unwrap();
        assert_eq!(
            out.game,
            format!(
                "{prefix}{}{}\n{trigger}{}\nvoid Start () {{ {CALL}\n    {BIND} }}",
                p.events, p.workers, p.adapter
            )
        );
        assert_eq!(
            out.editor,
            format!("\n{}{}\n{}", p.events, p.workers, p.adapter)
        );
    }
    #[test]
    fn cinema_follows_library_and_precedes_consumers_once() {
        let film = cinema::module(false);
        let adapter = format!("{film}void UMS_BindScenario() {{}}\n");
        let p = Scenario {
            cinema: Some(false),
            adapter: &adapter,
            ..plan()
        };
        let script=format!("void Earlier() {{}}\nvoid {INIT} () {{}}\nbool gt_Start_Func() {{ {CALL} return true; }}");
        let out = p.link(&script).unwrap();
        for code in [&out.editor, &out.game] {
            assert_eq!(code.matches(&film).count(), 1);
            assert!(code.find(&film) < code.find(p.events));
            assert!(code.find(p.events) < code.find(p.workers));
            assert!(code.find(p.workers) < code.find("void UMS_BindScenario"));
        }
        assert!(out.game.find(INIT) < out.game.find(&film));
    }
    #[test]
    fn never_guess_a_missing_or_moved_startup() {
        let p = plan();
        for bad in [
            format!("void Boot(){{ {CALL} }}"),
            format!("bool gt_Start_Func(){{ {CALL} {CALL} }}"),
            format!(
                "bool gt_Start_Func(){{ {} }}",
                CALL.replace("World_7", "Another")
            ),
            format!("bool gt_Start_Func(){{ if (run) {CALL} }}"),
            format!("{CALL}\nbool gt_Start_Func() {{}}"),
        ] {
            assert!(p.link(&bad).is_err());
        }
        let p = Scenario {
            workers: "",
            events: "",
            ..p
        };
        assert_eq!(
            p.link(&format!("void Boot(){{ {CALL} }}")).unwrap().editor,
            p.adapter
        );
    }
}
