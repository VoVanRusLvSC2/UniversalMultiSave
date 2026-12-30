use super::with_dialog_analysis;

const IMAGES: &str = include_str!("reused.galaxy");

#[test]
fn shared_image_keeps_both_publications_and_uses_the_banked_selector() {
    with_dialog_analysis(|tree, ast| {
        let mut project = |body: &str, outside: &str| {
            tree.private_dialogs(
                &[outside.into(), body.into()],
                &["Panels.galaxy".into()],
                ast,
            )
            .unwrap()
        };
        let plan = project(IMAGES, "").unwrap();
        let key = ums_galaxy::keys::fingerprint("gv_base.gv_shared");
        let active = format!("gv_umsActive50_{key}");
        let image = format!("gv_umsImage50_{key}");
        let script = plan.body;
        assert!(script.contains(&format!("bool {active};")));
        assert_eq!(script.matches(&format!("if ({active})")).count(), 2);
        assert_eq!(script.matches("CreateDialogItemImage(").count(), 3);
        let yes = script.find(&format!("{active} = true;")).unwrap();
        let no = script.find(&format!("{active} = false;")).unwrap();
        assert!(
            script.find("fixed.dds").unwrap() < yes
                && yes < script.find("DialogSetVisible(").unwrap()
        );
        assert!(
            script.find("second.dds").unwrap() < no && no < script.find("void Update(").unwrap()
        );
        assert_eq!(
            plan.panels.image_routes,
            vec![("gv_shared".to_string(), image.clone(), active.clone())]
        );
        let registry = plan.panels.registered;
        assert!(registry.members["gv_base"].contains(&image));
        assert!(registry.members["gv_base"].contains("gv_fixed"));
        let profile = &registry.subscriptions.origins[&image].1;
        for op in ["DialogControlFadeTransparency", "DialogControlSetPosition"] {
            assert!(profile.iter().any(|name| name == op));
            assert!(script.contains(&format!("{op}({image},")));
            assert!(script.contains(&format!("{op}(gv_shared,")));
        }
        let (_, (_, ctor)) = registry
            .factories
            .code
            .iter()
            .find(|r| r.0 == "gv_base")
            .unwrap();
        assert!(ctor.contains("first.dds") && ctor.contains("fixed.dds"));
        assert!(!ctor.contains("second.dds") && !ctor.contains(&active));
        for source in [
            format!("{IMAGES}\nvoid Escape() {{ Leak(gv_shared); }}"),
            format!("{IMAGES}\nvoid Clear() {{ gv_shared=0; }}"),
            IMAGES.replace("gv_fixed=DialogControlLastCreated();", "Wait(0.1,c_timeGame); gv_fixed=DialogControlLastCreated();"),
            IMAGES.replace("lp_x,0);", "Compute(),0);"),
            IMAGES.replace("Image(lp_other,", "Image(gv_base,"),
            IMAGES.replace("DialogSetVisible(", "DialogControlSetPosition(gv_shared,PlayerGroupAll(),c_anchorTopLeft,0,0); DialogSetVisible("),
            format!("{IMAGES}\nint {active};"),
        ] {
            assert!(!project(&source,"").is_some_and(|p| p.body.contains("gv_umsImage50_")));
        }
        assert!(!project(IMAGES, "void Export() { Leak(gv_shared); }")
            .is_some_and(|p| p.body.contains("gv_umsImage50_")));
    });
}
