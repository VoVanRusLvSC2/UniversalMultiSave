//! Cutscene and Objective variables are integers. Only direct sentinel
//! writes and by-value native operations establish an invariant empty field.
//! Check both sides of lowering because a write can move into a wait worker.
use ums_galaxy::{calls::Syntax, inventory::policy::Field, transfer::Names, Kind};

pub(crate) fn vacant<'a>(
    fields: &[Field],
    original: &str,
    emitted: impl IntoIterator<Item = &'a str>,
) -> Names {
    invariant_fields(fields, original, emitted, "Cutscene", "c_cutsceneNone")
}

pub(crate) fn objectives<'a>(
    fields: &[Field],
    original: &str,
    emitted: impl IntoIterator<Item = &'a str>,
) -> Names {
    invariant_fields(
        fields,
        original,
        emitted,
        "Objective",
        "c_invalidObjectiveId",
    )
}

fn invariant_fields<'a>(
    fields: &[Field],
    original: &str,
    emitted: impl IntoIterator<Item = &'a str>,
    kind: &str,
    sentinel: &str,
) -> Names {
    let mut candidates: Names = fields
        .iter()
        .filter(|f| f.kind == kind && f.axes.is_empty() && f.path.starts_with("gv_"))
        .map(|f| f.path.clone())
        .collect();
    if candidates.is_empty() {
        return candidates;
    }
    let emitted = emitted.into_iter().collect::<Vec<_>>().join("\n");
    for source in [original, emitted.as_str()] {
        let Ok(tree) = Syntax::parse(source) else {
            return Names::new();
        };
        if kind == "Objective"
            && tree.items.windows(2).any(|p| {
                p[0].kind == Kind::Name
                    && matches!(p[1].text, "c_invalidObjectiveId" | "ObjectiveSetState")
            })
        {
            return Names::new();
        }
        candidates.retain(|path| invariant(&tree, path, sentinel));
        if candidates.is_empty() {
            break;
        }
    }
    candidates
}

fn invariant(tree: &Syntax<'_>, path: &str, sentinel: &str) -> bool {
    let ts = &tree.items;
    let at = |i: usize| ts.get(i).map_or("", |t| t.text);
    let mut segments = path.split('.');
    let root = segments.next().unwrap();
    let mut declared = false;
    let mut reset = false;
    let mut depth = 0usize;
    for (i, token) in ts.iter().enumerate() {
        match token.text {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        if token.text != root {
            continue;
        }
        if depth == 0
            && i > 0
            && ts[i - 1].kind == Kind::Name
            && at(i + 1) == ";"
            && (i == 1 || matches!(at(i - 2), ";" | "}"))
        {
            if declared {
                return false;
            }
            declared = true;
            continue;
        }
        let mut end = i + 1;
        let mut sibling = false;
        for member in segments.clone() {
            // Escaping any ancestor, including a whole-record assignment,
            // permits an indirect writer even if the leaf has no other use.
            if at(end) != "." || ts.get(end + 1).is_none_or(|t| t.kind != Kind::Name) {
                return false;
            }
            if at(end + 1) != member {
                sibling = true;
                break;
            }
            end += 2;
        }
        if sibling {
            continue;
        }
        if i > 0
            && matches!(at(i - 1), ";" | "{" | "}")
            && at(end) == "="
            && at(end + 1) == sentinel
            && at(end + 2) == ";"
        {
            reset = true;
            continue;
        }
        if i < 2 || at(i - 1) != "(" {
            return false;
        }
        if sentinel == "c_invalidObjectiveId" {
            if at(i - 2) != "ObjectiveSetState" || at(end) != "," {
                return false;
            }
            continue;
        }
        match (at(i - 2), at(end)) {
            ("CutsceneStop" | "UMS_FilmStop", ")")
            | (
                "CutsceneShow" | "UMS_FilmShow" | "CutsceneRemoveFilter" | "UMS_FilmRemoveFilter",
                ",",
            ) => {}
            _ => return false,
        }
    }
    declared && reset
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_objective_requires_both_sources_and_no_other_writer() {
        let fields = [Field {
            kind: "Objective".into(),
            path: "gv_goal".into(),
            axes: vec![],
        }];
        let src = "int gv_goal; void Init(){gv_goal=c_invalidObjectiveId;}";
        let use_it = "void Win(){ObjectiveSetState(gv_goal,c_objectiveStateCompleted);}";
        assert!(objectives(&fields, src, [src, use_it]).contains("gv_goal"));
        for bad in [
            "void Win(){gv_goal=ObjectiveLastCreated();}",
            "void Win(){Escape(gv_goal);}",
            "void Init2(){int gv_goal;}",
            "int c_invalidObjectiveId;",
            "void ObjectiveSetState(int a, int b){}",
        ] {
            assert!(objectives(&fields, src, [src, bad]).is_empty(), "{bad}");
            assert!(
                objectives(&fields, &format!("{src}{bad}"), [src]).is_empty(),
                "{bad}"
            );
        }
        assert!(objectives(&fields, src, [use_it]).is_empty());
    }
    fn fields() -> Vec<Field> {
        [
            "gv_movie.clip",
            "gv_movie.other",
            "gv_movie.nested.clip",
            "gv_single",
        ]
        .into_iter()
        .map(|name| Field {
            kind: "Cutscene".into(),
            path: name.into(),
            axes: vec![],
        })
        .collect()
    }
    const CODE: &str = r#"
        Record gv_movie;
        int gv_single;
        void Init(){
            gv_movie.clip = c_cutsceneNone;
            gv_movie.other = c_cutsceneNone;
            gv_movie.nested.clip = c_cutsceneNone;
            gv_single = c_cutsceneNone;
        }
    "#;
    #[test]
    fn inspect_original_and_workers_independently() {
        let reads = r#"void F(){
            CutsceneStop(gv_movie.clip);
            UMS_FilmShow(gv_movie.clip, false);
            UMS_FilmRemoveFilter(gv_movie.nested.clip, "x");
            // gv_movie.clip = CutsceneLastCreated();
            Log("gv_movie.clip = 1;");
        }"#;
        let active = "void G(){gv_movie.other = UMS_FilmLast();}";
        let expected = Names::from([
            "gv_movie.clip".into(),
            "gv_movie.nested.clip".into(),
            "gv_single".into(),
        ]);
        assert_eq!(vacant(&fields(), CODE, [CODE, reads, active]), expected);
        assert_eq!(
            vacant(&fields(), &format!("{CODE}{active}"), [CODE, reads]),
            expected
        );
        assert!(vacant(&fields(), CODE, [reads]).is_empty());
        assert!(vacant(&fields(), CODE, [CODE, "void Broken("]).is_empty());
    }
    #[test]
    fn aliases_unknown_calls_and_mutations_defeat_evidence() {
        for op in [
            "Write(gv_movie)",
            "gv_movie=other",
            "gv_movie.clip+=1",
            "gv_movie.clip=Pick()",
            "CutsceneStop(gv_movie.clip++)",
            "Escape(gv_movie.clip)",
        ] {
            let code = format!("void F(){{{op};}}");
            assert!(
                !vacant(&fields(), CODE, [CODE, &code]).contains("gv_movie.clip"),
                "{op}"
            );
        }
        let names = vacant(
            &fields(),
            CODE,
            [CODE, "void F(){Escape(gv_movie.nested);}"],
        );
        assert!(names.contains("gv_movie.clip"));
        assert!(!names.contains("gv_movie.nested.clip"));
    }
}
