//! A private label can inherit color and style until its first update.
//! Only replace or retire it if code cannot observe its ID or read the payload.
use super::{Graph, Index};

#[derive(Debug, Clone)]
pub struct Retirement {
    pub child: String,
    pub worker: String,
    pub mode: Mode,
}

#[derive(Debug, Clone, Copy)]
pub enum Mode {
    Clear { at: usize, token: usize },
    Clock { argument: usize },
}
impl Retirement {
    pub fn clear_at(&self) -> Option<usize> {
        match self.mode {
            Mode::Clear { at, .. } => Some(at),
            Mode::Clock { .. } => None,
        }
    }
}

const TEXT: &str = "libNtve_gf_SetDialogItemText";
const COLOR: &str = "libNtve_gf_SetDialogItemColor";
const STYLE: &str = "libNtve_gf_SetDialogItemStyle";
const LABEL: &str = "libNtve_gf_CreateDialogItemLabel";
const HIDE: &str = "UMSL47_HideDialogControl";

impl Index<'_> {
    /// This is provisional. The full recipe comparison, closed cursor and
    /// history proof must also pass before emitting either change.
    pub fn retiring_caption(&self, parent: &str, child: &str, graph: &Graph) -> Option<Retirement> {
        let (root, field) = parent.split_once('.')?;
        let (owner, caption) = child.split_once('.')?;
        let w = &self.words;
        if root != owner
            || field == caption
            || parent.contains('[')
            || child.contains('[')
            || [
                root,
                TEXT,
                COLOR,
                STYLE,
                LABEL,
                HIDE,
                "UMSL47_HideDialog",
                "c_invalidDialogId",
                "c_invalidDialogControlId",
                "DialogControlLastCreated",
                "DialogLastCreated",
                "PlayerGroupAll",
            ]
            .iter()
            .any(|name| graph.imports.contains(*name))
            || self.functions.iter().any(|f| {
                matches!(
                    f.2,
                    TEXT | COLOR
                        | STYLE
                        | LABEL
                        | "PlayerGroupAll"
                        | "DialogControlLastCreated"
                        | "DialogLastCreated"
                )
            })
        {
            return None;
        }
        let clock = self
            .references(child)?
            .iter()
            .all(|&(i, _)| i < 2 || w[i - 2] != HIDE);
        if !self.definition("UMSL47_HideDialog", galaxy!("RetainDialog"))
            || (!clock && !self.definition(HIDE, galaxy!("RetainDialogControl")))
        {
            return None;
        }
        let mut clear = None;
        let mut hidden = false;
        let mut publication = None;
        for (i, end) in self.references(parent)? {
            if w[end..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"]) {
                if publication.replace(i).is_some() {
                    return None;
                }
            } else if w[end..].starts_with(&["=", "c_invalidDialogId", ";"])
                && self.owner(i)?.2 != "InitGlobals"
            {
                // Other independent, literal sentinel stores may be interleaved.
                let mut j = i;
                while j >= 6
                    && matches!(&w[j-6..j],[r,".",name,"=","c_invalidDialogId"|"c_invalidDialogControlId",";"]
                    if *r==root && *name!=field && *name!=caption)
                {
                    j -= 6;
                }
                let hide = j.checked_sub(7)?;
                if hide == 0
                    || !matches!(w[hide - 1], ";" | "{" | "}")
                    || w[hide..j] != ["UMSL47_HideDialog", "(", root, ".", field, ")", ";"]
                    || clear.replace(i).is_some()
                {
                    return None;
                }
            } else if i >= 3
                && w[i - 2..i] == ["UMSL47_HideDialog", "("]
                && w[end..].starts_with(&[")", ";"])
            {
                hidden = true;
                continue;
            } else if clock
                && i >= 3
                && matches!(w[i - 3], "{" | "}" | ";")
                && matches!(w[i - 2], "DialogSetPosition" | "UMSX_DialogSetPosition")
                && w[i - 1] == "("
                && w[end] == ","
                && !graph.imports.contains("DialogSetPosition")
                && !self.functions.iter().any(|f| f.2 == "DialogSetPosition")
            {
                continue;
            } else if i < 2 || w[i - 1] != "(" || w[end] != "," || w[i - 2] != LABEL {
                if self.owner(i)?.2 != "InitGlobals" {
                    return None;
                }
            }
        }
        let mut binding = None;
        let mut hide = false;
        let mut text = false;
        let mut color = false;
        for (i, end) in self.references(child)? {
            if w[end..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
                if binding.replace(i).is_some() {
                    return None;
                }
            } else if w[end..].starts_with(&["=", "c_invalidDialogControlId", ";"])
                && self.owner(i)?.2 == "InitGlobals"
            {
                continue;
            } else if i >= 3 && w[i - 1] == "(" && matches!(w[i - 3], ";" | "{" | "}") {
                match w[i - 2] {
                    TEXT if w[end] == "," => text = true,
                    COLOR if w[end] == "," => color = true,
                    STYLE if clock && w[end] == "," => {}
                    HIDE if w[end..].starts_with(&[")", ";"]) => hide = true,
                    _ => return None,
                }
            } else {
                return None;
            }
        }
        let start = publication?;
        let stop = binding?;
        let range = w.get(start..stop)?;
        let mut creators = range
            .iter()
            .filter(|n| n.starts_with("libNtve_gf_CreateDialogItem"));
        if !hidden
            || (!hide && !clock)
            || !text
            || !color
            || creators.next() != Some(&LABEL)
            || creators.next().is_some()
            || range.contains(&"DialogControlCreate")
            || !range.contains(&STYLE)
            || self.owner(start)? != self.owner(stop)?
        {
            return None;
        }
        if clock {
            if clear.is_some()
                || ["TextTimeFormat", "StringToText"].iter().any(|name| {
                    graph.imports.contains(*name) || self.functions.iter().any(|f| f.2 == *name)
                })
            {
                return None;
            }
            let (lo, _, callback) = self.owner(start)?;
            let site = start + range.iter().position(|&n| n == LABEL)?;
            let call = self.tree.calls("").find(|c| c.index == site)?;
            let caption_start = call.spans.get(6)?.0;
            let argument = self.tree.items.partition_point(|t| t.start < caption_start);
            let ["TextTimeFormat", "(", "StringToText", "(", format, ")", ",", param, ")", ",", ..] =
                w.get(argument..)?
            else {
                return None;
            };
            let open = *self.tree.closes.get(lo.checked_sub(1)?)?;
            if open >= lo
                || !format.starts_with('"')
                || call.spans.len() != 10
                || !w.get(open..lo)?.windows(2).any(|p| p == ["int", *param])
                || self.functions.iter().filter(|f| f.2 == callback).count() != 1
                || w[site..stop]
                    .windows(4)
                    .any(|p| p == ["DialogControlLastCreated", "(", ")", ";"])
            {
                return None;
            }
            return Some(Retirement {
                child: child.into(),
                worker: callback.into(),
                mode: Mode::Clock { argument },
            });
        }
        let token = clear?;
        let worker = self.owner(token)?.2;
        if !worker.starts_with("UMSW_Run") || !self.owner(start)?.2.starts_with("UMSW_Run") {
            return None;
        }
        Some(Retirement {
            child: child.into(),
            worker: worker.into(),
            mode: Mode::Clear {
                at: self.tree.items[token].start,
                token,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CREATE: &str = r#"DialogCreate(300,90,c_anchorTop,0,10,true);
        panel.window=DialogLastCreated();
        DialogSetImageVisible(DialogLastCreated(),false);
        DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
        libNtve_gf_CreateDialogItemLabel(panel.window,200,40,c_anchorTop,0,4,StringToText(""),ColorWithAlpha(0,0,0,0),false,2.0);
        libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupAll());
        panel.title=DialogControlLastCreated();"#;
    fn source() -> String {
        format!(
            r#"State panel;
        void InitGlobals(){{panel.window=c_invalidDialogId;panel.title=c_invalidDialogControlId;}}
        {} {}
        bool UMSW_Run1(){{{CREATE} return true;}}
        bool UMSW_Run2(){{
            libNtve_gf_SetDialogItemText(panel.title,StringToText("t"),PlayerGroupActive());
            libNtve_gf_SetDialogItemColor(panel.title,Color(1,2,3),PlayerGroupActive());
            UMSL47_HideDialogControl(panel.title);
            return true;
        }}
        bool UMSW_Run3(){{
            UMSL47_HideDialog(panel.window);
            panel.other=c_invalidDialogId;
            panel.window=c_invalidDialogId;
            return true;
        }}"#,
            galaxy!("RetainDialog"),
            galaxy!("RetainDialogControl")
        )
    }

    fn accepts(src: &str) -> Option<Retirement> {
        let mut graph = Graph::default();
        let index = Index::parse(src).ok()?;
        let plan = index.retiring_caption("panel.window", "panel.title", &graph)?;
        graph
            .children
            .insert("panel.title".into(), "panel.window".into());
        graph
            .retiring_captions
            .insert("panel.window".into(), plan.clone());
        index.candidate("panel.window", CREATE, &graph)?;
        Some(plan)
    }

    #[test]
    fn timed_caption_matches_only_a_silent_placeholder_in_the_same_argument() {
        let recipe = CREATE.replace("Label(panel.window,", "Label(DialogLastCreated(),");
        let body = recipe.replace(
            "StringToText(\"\")",
            r#"TextTimeFormat(StringToText("<sec2/>"),secs)"#,
        );
        let source = format!(
            r#"State panel;
            void InitGlobals(){{panel.window=c_invalidDialogId;panel.title=c_invalidDialogControlId;}}
            {}
            void Show(int secs, bool automatic){{
                {body}
                if(automatic){{Count();}}
                libNtve_gf_SetDialogItemStyle(panel.title,"Warn",PlayerGroupAll());
            }}
            void Count(){{
                libNtve_gf_SetDialogItemText(panel.title,StringToText("t"),PlayerGroupAll());
                libNtve_gf_SetDialogItemColor(panel.title,Color(1,2,3),PlayerGroupAll());
            }}
            void Close(){{UMSL47_HideDialog(panel.window);}}
            void Move(){{DialogSetPosition(panel.window,c_anchorTop,0,20);}}"#,
            galaxy!("RetainDialog")
        );
        let check = |s: &str, body: &str| -> Option<()> {
            let i = Index::parse(s).ok()?;
            let mut g = Graph::default();
            let caption = i.retiring_caption("panel.window", "panel.title", &g)?;
            if caption.clear_at().is_some() {
                return None;
            }
            g.children
                .insert("panel.title".into(), "panel.window".into());
            g.retiring_captions.insert("panel.window".into(), caption);
            i.candidate("panel.window", body, &g)?;
            Some(())
        };
        assert_eq!(check(&source, &recipe), Some(()));
        for (old, new) in [
            ("int secs", "fixed secs"),
            ("secs),Color", "Next()),Color"),
            ("ColorWithAlpha(0", "ColorWithAlpha(1"),
            ("if(automatic)", "Store(panel.title);if(automatic)"),
            (
                "if(automatic)",
                "Store(DialogControlLastCreated());if(automatic)",
            ),
            (
                "panel.title=Dialog",
                "Wait(1,c_timeGame);panel.title=Dialog",
            ),
        ] {
            let bad = source.replace(old, new);
            assert_ne!(source, bad);
            assert!(check(&bad, &recipe).is_none());
        }
        assert!(check(
            &source,
            &recipe.replace("StringToText(\"\")", "StringToText(\"old\")")
        )
        .is_none());
    }

    #[test]
    fn only_a_write_only_label_can_be_cleared_with_the_window() {
        let src = source();
        let reset = accepts(&src).unwrap();
        assert_eq!(reset.worker, "UMSW_Run3");
        assert!(src[reset.clear_at().unwrap()..].starts_with("panel.window=c_invalidDialogId;"));
        for changed in [
            src.replace("panel.other=", "Wait(1,c_timeGame);panel.other="),
            src.replace("panel.other=", "Consume(panel.title);panel.other="),
            src.replace(
                "panel.other=",
                "if(panel.title>0){return false;}panel.other=",
            ),
            src.replace("panel.other=", "Other(panel);panel.other="),
            src.replace(
                "UMSL47_HideDialog(panel.window)",
                "UMSL47_HideDialog(panel.other)",
            ),
            src.replace(
                "HideDialogControl(panel.title)",
                "HideDialogControl(panel.other)",
            ),
            src.replace(
                "panel.title=DialogControlLastCreated",
                "Wait(1,c_timeGame);panel.title=DialogControlLastCreated",
            ),
            src.replace("panel.title=DialogControlLastCreated", "panel.title=Other"),
        ] {
            assert!(accepts(&changed).is_none());
        }
    }
}
