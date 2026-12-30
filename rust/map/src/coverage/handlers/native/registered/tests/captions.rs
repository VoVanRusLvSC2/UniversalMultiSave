use super::with_dialog_analysis;

const LABEL: &str = include_str!("branch_caption.galaxy");

#[test]
fn joined_label_keeps_the_author_branches_and_replays_only_the_snapshot() {
    with_dialog_analysis(|tree, ast| {
        let mut project = |source: &str, external: &str| {
            tree.private_dialogs(
                &[external.into(), source.into()],
                &["Widgets.galaxy".into()],
                ast,
            )
            .unwrap()
        };
        let merged = project(LABEL, "").unwrap();
        let registry = merged.panels.registered;
        let (_, (owner, code)) = registry
            .factories
            .code
            .iter()
            .find(|r| r.0 == "gv_caption")
            .unwrap();
        assert_eq!(owner, "gv_host");
        assert_eq!(code.matches("CreateDialogItemLabel(").count(), 1);
        assert!(code.contains("StringToText(\"\")") && code.contains("\"Bold\""));
        assert!(!code.contains("StringExternal") && !code.contains("gv_mode"));
        assert!(registry.subscriptions.origins["gv_caption"]
            .1
            .iter()
            .any(|op| op.ends_with("FadeTransparency")));
        assert_eq!(merged.body.matches("CreateDialogItemLabel(").count(), 2);
        assert_eq!(merged.body.matches("StringExternal(").count(), 2);
        let mut supports = |source: &str, external: &str| {
            project(source, external).is_some_and(|p| {
                p.panels
                    .registered
                    .factories
                    .code
                    .iter()
                    .any(|r| r.0 == "gv_caption")
            })
        };
        let otherwise = LABEL
            .replace("\r\n", "\n")
            .replace("if ((gv_mode == c_one)) {", "")
            .replace("        }\n    }", "    }");
        assert!(supports(&otherwise, ""));
        for bad in [
            LABEL.replace("gv_mode=c_one;", "gv_mode=2;"),
            LABEL.replace("c_zero = 0", "c_zero = 3"),
            LABEL.replace("c_one = 1", "c_one = 0"),
            LABEL.replace("gv_mode=c_one;", "gv_mode+=1;"),
            LABEL.replace("gv_mode=c_one;", "gv_mode=Opaque();"),
            LABEL.replace("StringExternal(\"b\")", "BuildText()"),
            LABEL.replace("0,0,StringExternal(\"b\")", "1,0,StringExternal(\"b\")"),
            LABEL.replace(
                "gv_caption=DialogControl",
                "Wait(1.0,c_timeGame); gv_caption=DialogControl",
            ),
            LABEL.replace("return true;", "Leak(gv_caption); return true;"),
            LABEL.replace("return true;", "gv_caption=0; return true;"),
            LABEL.replace(
                "return true;",
                "gv_caption=c_invalidDialogControlId; return true;",
            ),
            LABEL.replace(
                "return true;",
                "Leak(DialogControlLastCreated()); return true;",
            ),
        ] {
            assert!(!supports(&bad, ""), "{bad}");
        }
        assert!(!supports(LABEL, "void Mode() { gv_mode=5; }"));
        assert!(!supports(LABEL, "void Export() { Leak(gv_caption); }"));
    });
}
