use super::*;

// Two branches, one named button. A list is inserted below the button in
// one branch only. A second window in the same counted loop precedes it.
fn sample() -> String {
    let button = r#"libNtve_gf_CreateDialogItemButton(DialogLastCreated(),1,1,1,1,1,"","","");
        view.pick[j]=DialogControlLastCreated();"#;
    SRC.replace(button,&format!(r#"
        if (names!=null) {{
            DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
            DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,24);
            DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),1,2,3);
            view.options[j]=DialogControlLastCreated();
            row=1;
            while ((StringWord(names,row)!=null)) {{
                DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringToText(StringWord(names,row)));
                row+=1;
            }}
            DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),2);
            {button}
        }} else {{
            {button}
        }}"#)).replacen("DialogCreate(","DialogCreate(9,8,7,6,5,true); view.other[j]=DialogLastCreated();DialogCreate(",1)
}

fn recover(src: &str) -> Option<Layout> {
    candidate(src, |tree| {
        let owner = src.find("DialogCreate(1,2").unwrap();
        let other = src.find("view.page[j]=").unwrap() + "view.page[j]=".len();
        let options = src.find("view.options[j]=").unwrap() + "view.options[j]=".len();
        let [a, b] = src
            .match_indices("view.pick[j]=")
            .map(|(i, s)| i + s.len())
            .collect::<Vec<_>>()[..]
        else {
            panic!()
        };
        tree["widgets"]["widgetOwners"] = json!([
            ["view.page[]", "Dialog", format!("#{owner}")],
            ["view.options[]", "Control", format!("#{owner}")]
        ]);
        tree["widgets"]["assignmentAxes"] = json!([
            ["view.page[]", ["j"], other],
            ["view.options[]", ["j"], options],
            ["view.pick[]", ["j"], a],
            ["view.pick[]", ["j"], b]
        ]);
        tree["calls"]
            .as_array_mut()
            .unwrap()
            .retain(|v| v[3] != "while");
    })
}

#[test]
fn branch_outcome_is_recorded_once_and_layers_are_reset_on_shape_change() {
    let src = sample();
    let result = recover(&src).unwrap();
    let mut worker = src.replace("libNtve_gf_", "UMSX_libNtve_gf_");
    for method in [
        "DialogControlCreate",
        "DialogControlSetPosition",
        "DialogControlSetSize",
    ] {
        worker = worker.replace(method, &format!("UMSX_{method}"));
    }
    worker = worker.replace("DialogControlAddItem", "UMSX_AddItem");
    assert_eq!(
        result
            .locate(&Syntax::parse(&worker).unwrap())
            .unwrap()
            .len(),
        1
    );
    assert!(result
        .locate(&Syntax::parse(&worker.replace("UMSX_AddItem", "DialogControlAddItem")).unwrap())
        .is_none());
    let code = result.code();
    assert_eq!(code.matches("UMSF50_OrderedChild(").count(), 3);
    assert_eq!(code.matches("UMSF51_ClearLayer(").count(), 3);
    assert_eq!(code.matches("UMSF50_ListCapture(").count(), 1);
    assert!(!code.contains('@'));
    assert!(!code.contains("StringWord("));
    Syntax::parse(&code).unwrap();
}

#[test]
fn unconditional_art_resumes_only_after_the_proven_join_and_setter_guard() {
    let input = sample();
    let boundary = input.rfind("DialogCreate(").unwrap();
    let image =
        r#"libNtve_gf_CreateDialogItemImage(DialogLastCreated(),1,1,1,1,1,"","",1,true,null,1);"#;
    let disable = "DialogControlSetEnabled(view.pick[j],PlayerGroupAll(),false);";
    let append = |body: &str| format!("{}{}{}", &input[..boundary], body, &input[boundary..]);
    let recipe = append(&format!("{image} if (locked) {{ {disable} }} {image}"));
    let layout = recover(&recipe).unwrap();
    assert_eq!(
        layout.children.iter().filter(|v| v.kind == "Image").count(),
        3
    );
    assert_eq!(layout.code().matches("UMSF50_OrderedChild(").count(), 5);
    for rejected in [
        format!("if (locked) {{ {image} }}"),
        format!("{image} if (locked) {{ {disable} {image} }}"),
        format!("{image} if (locked) {{ {disable} }} if (extra) {{ {image} }}"),
        format!("{image} if (locked) {{ {disable} }} unknown(); {image}"),
    ] {
        assert!(recover(&append(&rejected)).is_none());
    }
}

#[test]
fn unknown_writer_counter_escape_or_conditional_art_blocks_promotion() {
    let src = sample();
    for invalid in [
        src.replace("row=1;","j+=1;"),
        src.replace("row=1;","SaveSomewhere(view.options[j]);"),
        src.replace("row=1;","view.cached=view.options[j];"),
        src.replace("view.other[j]", "view.other[j-1]").replace("view.other","j*=2; view.other"),
        src.replace("else {","else { libNtve_gf_CreateDialogItemImage(DialogLastCreated(),1,1,1,1,1,\"\",\"\",1,true,null,1);"),
        src.replace("row=1;", "Wait(1.0, c_timeGame);"),
        src.replace("row=1;","if (x) { return false; }"),
    ]{
        assert!(recover(&invalid).is_none());
    }
}
