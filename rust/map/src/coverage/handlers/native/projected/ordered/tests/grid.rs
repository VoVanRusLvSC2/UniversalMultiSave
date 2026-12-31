use super::*;

// Windows are built in one trigger, while the actual controls are created
// by a normal helper. Empty slot zero must stay empty along both axes.
const GRID: &str = r#"
void Populate(int panel,int slot){
    int row;
    const int top=2;
    const int step=1;
    row=1;
    for (; ((step>=0 && row<=top)||(step<0 && row>=top)); row+=step) {
        libNtve_gf_CreateDialogItemImage(panel,1,1,1,1,1,"","",1,true,null,1);
        libNtve_gf_CreateDialogItemLabel(panel,1,1,1,1,1,"",null,false,2.0);
        view.cells[slot][row].caption=DialogControlLastCreated();
    }
}
trigger open;
void Bind() {
    open=TriggerCreate("Render");
    TriggerExecute(open,true,true);
}
bool Render(bool test,bool act) {
    const int maxRows=3;
    const int incr=1;
    int j;
    if (test) {
        if (!((TriggerGetExecCount(TriggerGetCurrent()) == 0))) { return false; }
    }
    if (!act) {return true;}
    j=1;
    for (; ((incr>=0 && j<=maxRows)||(incr<0 && j>=maxRows)); j+=incr) {
        DialogCreate(1,2,0,0,0,true);
        view.page[j]=DialogLastCreated();
        Populate(view.page[j],j);
    }
    return true;
}
"#;

fn grid(src: &str) -> Option<Layout> {
    let syntax = Syntax::parse(src).ok()?;
    let def = src.find("Populate(int")?;
    let start = src.find("Render(bool")?;
    let stop = src.find("trigger open")?;
    let calls = syntax
        .calls("")
        .filter(|c| {
            c.start > def && (c.start < stop || c.start > start) && !matches!(c.name, "if" | "for")
        })
        .map(|c| {
            json!([
                c.start,
                c.end,
                usize::from(c.start > start),
                c.name,
                c.spans.len()
            ])
        })
        .collect::<Vec<_>>();
    let origin = src.find("DialogCreate(")?;
    let getter = src.find("DialogLastCreated(")?;
    let child = src.find("DialogControlLastCreated(")?;
    let tree = json!({"calls":calls,"functions":[[def,src.find("trigger open")?,"Populate"],[start,src.len(),"Render"]],
        "widgets":{
         "windowEffects":[["view.page[]",1,["DialogSetVisible"],[],["Populate"]]],
         "widgetOwners":[["view.page[]","Dialog",format!("#{origin}")],["view.cells[][].caption","Control","panel"]],
         "assignmentAxes":[["view.page[]",["j"],getter],["view.cells[][].caption",["slot","row"],child]]
        }
    });
    let triggers = json!({"fixed":[["open","Render"]],"report":["Supported\ttrigger\topen\tSingle startup binding Render, no subscriptions."]});
    proof::recover(
        &syntax,
        &tree,
        &triggers,
        "view.page[i0]",
        4,
        BTreeMap::from([(
            "view.cells[i0][i1].caption".into(),
            ("c_triggerControlTypeLabel".into(), 3),
        )]),
        &Default::default(),
    )
}

#[test]
fn delegated_grid_keeps_both_axes_and_anonymous_order() {
    let layout = grid(GRID).unwrap();
    let code = layout.code();
    assert_eq!(code.matches("UMSF50_OrderedChild(").count(), 4);
    for n in 1..=2 {
        let anon = code
            .find(&format!(r#"umsOrderedKey+"m0"+"_"+IntToString({n})"#))
            .unwrap();
        let caption = code
            .find(&format!("view.cells[umsOrderedIndex][{n}].caption"))
            .unwrap();
        assert!(anon < caption);
        assert!(code.contains(&format!(
            r#"IntToString(umsOrderedIndex)+"_"+IntToString({n})"#
        )));
    }
    let helper = layout.helper.as_ref().unwrap();
    let (definition, worker) = GRID.split_once("trigger open;").unwrap();
    let frames = Syntax::parse(worker).unwrap();
    let source = Syntax::parse(definition).unwrap();
    let marks = helper.locate(&layout, &source, &frames).unwrap();
    assert_eq!(marks.len(), 1);
    assert!(marks[0]
        .1
        .contains(r#"IntToString(slot)+"m0"+"_"+IntToString(row)"#));
    assert!(helper
        .locate(
            &layout,
            &Syntax::parse(&definition.replace("1,true", "2,true")).unwrap(),
            &frames
        )
        .is_none());
    assert!(helper
        .locate(
            &layout,
            &source,
            &Syntax::parse(&worker.replace("],j);", "],k);")).unwrap()
        )
        .is_none());
}

#[test]
fn reject_ambiguous_grid_recipes() {
    for (a, b) in [
        ("[slot][row]", "[row][slot]"),
        ("maxRows=3", "maxRows=4"),
        ("top=2", "top=3"),
        ("null,false", "null,true"),
        ("view.cells", "row+=1;view.cells"),
        ("view.cells", "Wait(1.0,1);view.cells"),
        ("Populate(view", "Populate(view.page[j],j);Populate(view"),
        (
            "libNtve_gf_CreateDialogItemImage",
            "if(flag)libNtve_gf_CreateDialogItemImage",
        ),
        ("DialogCreate(1", "j+=1;DialogCreate(1"),
    ] {
        assert!(grid(&GRID.replace(a, b)).is_none(), "{a}");
    }
}

#[path = "../../../../../../../../recovery/tests/support/galaxy_functions.rs"]
mod galaxy_functions;

#[test]
fn apply_the_generated_grid_in_a_new_session() {
    let layout = grid(GRID).unwrap();
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        template!("OrderedWindow50"),
        &["UMSF50_OrderedChild"],
    );
    galaxy_functions::append(
        &mut script,
        &layout.code(),
        &[&format!("UMSF50_Ordered{}", layout.key())],
    );
    script += &concat!(include_str!("panel.js"), include_str!("grid.js"))
        .replace("@panel", &layout.key())
        .replace(
            "@caption",
            &binding_key("view.cells[i0][i1].caption", "Control"),
        );
    let mut session = ums_recovery::query::Session::new(String::new(), false);
    assert_eq!(
        session.probe(&script).unwrap().1,
        ums_recovery::Scalar::Boolean(true)
    );
}
