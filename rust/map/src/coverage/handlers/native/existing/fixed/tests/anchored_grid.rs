use super::{json, proof, BTreeMap, Names, Syntax, Window};

const SCRIPT: &str = r#"
int[4] panels;
int[4] background;
int parent;
trigger boot;
void Reset(){
    int n;
    for(n=0;n<=3;n+=1){panels[n]=c_invalidDialogId;}
}
void Draw(){
    DialogCreate(1,2,3,4,5,true);
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),1,1,1,1,1,null,"",1,true,null,1);
}
void Populate(){
    int row;
    const int limit=2;
    const int step=1;
    row=1;
    for(;((step>=0 && row<=limit)||(step<0 && row>=limit));row+=step){
        Draw();
        background[row]=DialogControlLastCreated();
        panels[row]=DialogLastCreated();
        DialogSetPositionRelative(panels[row],1,parent,2,0,0);
    }
}
bool Start(bool test,bool run){
    if(!run){return true;}
    DialogCreate(4,4,1,1,1,true);
    parent=DialogLastCreated();
    Populate();
    return true;
}
void Register(){
    boot=TriggerCreate("Start");
    TriggerAddEventMapInit(boot);
}
void InitMap(){
    Reset();
    Register();
}
"#;

fn prove(source: &str) -> Option<Window> {
    let syntax = Syntax::parse(source).ok()?;
    let mut calls = vec![];
    let mut functions = vec![];
    for (i, name) in ["Reset", "Draw", "Populate", "Start", "Register", "InitMap"]
        .iter()
        .enumerate()
    {
        let start = source.find(&format!("{name}("))?;
        let end = start + source[start..].find("\n}")? + 2;
        functions.push(json!([start, end, name]));
        calls.extend(
            syntax
                .calls("")
                .filter(|c| start < c.start && c.start < end && !matches!(c.name, "if" | "for"))
                .map(|c| json!([c.start, c.end, i, c.name, c.spans.len()])),
        );
    }
    let g = |s: &str| source.find(&format!("{s}=DialogLastCreated()")).unwrap() + s.len() + 1;
    let tree = json!({"errors":[],"calls":calls,"functions":functions,
        "widgets":{"assignmentAxes":[["parent",null,g("parent")]],
        "invalidWrites":["panels[]"],
        "unprovenGetters":[["panels[]","Dialog",g("panels[row]"),"",""]]}});
    let imports = Names::new();
    let boot = json!([["boot", "Start"]]);
    let index = proof::Index::new(source, &tree, &boot)?;
    let parent = Window {
        slots: BTreeMap::from([(vec![], 1)]),
        anchor: None,
    };
    index.anchored_grid(
        "panels[i0]",
        &[("i0".into(), "4".into())],
        &BTreeMap::from([("parent".into(), parent)]),
        &imports,
        &json!(["SelectionReadback50\tDialog\tactive[i0]\tpanels[i0]\tparent"]),
    )
}

#[test]
fn prove_immutable_page_range_and_reject_unsafe_writers() {
    let result = prove(SCRIPT).unwrap();
    assert_eq!(result.anchor.as_deref(), Some("parent"));
    assert_eq!(
        result.slots.into_keys().collect::<Vec<_>>(),
        [vec![1], vec![2]]
    );
    for (a, b) in [
        ("row+=step", "row+=2"),
        ("limit=2", "limit=4"),
        ("Populate();", "Populate();Populate();"),
        ("n<=3", "n<=1"),
        ("Draw();", "if(flag)Draw();"),
        ("panels[row],1,parent", "panels[row],1,another"),
        ("background[row]", "Wait(1.0,1);background[row]"),
        ("DialogCreate(1", "if(flag)DialogCreate(1"),
        (
            "return true;\n}",
            "DialogDestroy(panels[1]);return true;\n}",
        ),
        ("Populate();", "Wait(1.0,1);Populate();"),
    ] {
        assert!(prove(&SCRIPT.replace(a, b)).is_none(), "{a}");
    }
}

#[test]
fn only_a_direct_page_reference_can_supply_the_anchor() {
    let source = SCRIPT.replace("int parent;", "int parent; int[4] active; int follower;")
        .replace("Populate();", "Populate(); active[1]=panels[1]; DialogSetPositionRelative(follower,1,active[1],1,0,0);");
    assert!(prove(&source).is_some());
    for expr in [
        "parent,1,Opaque(0,active[1],0),0",
        "active[1]+1,1,0,0",
        "parent,1,0,active[1]",
    ] {
        assert!(
            prove(&source.replace("active[1],1,0,0", expr)).is_none(),
            "{expr}"
        );
    }
}

#[path = "../../../../../../../../recovery/tests/support/galaxy_functions.rs"]
mod galaxy_functions;

#[test]
fn sparse_layout_rejects_stale_handles_and_bad_records() {
    let mut script = String::new();
    for (source, name) in [
        (
            include_str!(
                "../../../../../../../../../src/ums_scenario/galaxy/StartupRelative50.galaxy"
            ),
            "UMSF50_Relative",
        ),
        (
            include_str!("../../../../../../../../../src/ums_scenario/galaxy/StartupGrid67.galaxy"),
            "UMSF67_AnchoredCell",
        ),
    ] {
        galaxy_functions::append(&mut script, source, &[name]);
    }
    script += include_str!("anchored_grid.js");
    let mut session = ums_recovery::query::Session::new(String::new(), false);
    assert_eq!(
        session.probe(&script).unwrap().1,
        ums_recovery::Scalar::Boolean(true)
    );
}

#[test]
fn page_target_comes_from_the_checkpoint_not_the_current_parent() {
    use ums_galaxy::transfer::window_slots::{grid_slots, page_name, page_template};
    let owner = "pages[i0][i1]";
    let grid = grid_slots(owner, "((i0==1 && i1==0) || (i0==1 && i1==1))").unwrap();
    for invalid in [
        "true",
        "((i0==1))",
        "((i0==1 && i0==2))",
        "((i0==1 && i1==0) || (i0==1 && i1==0))",
    ] {
        assert!(grid_slots(owner, invalid).is_none());
    }
    let code = page_template("menu", owner, &grid);
    let mut script = String::new();
    galaxy_functions::append(&mut script, &code, &[&page_name("menu")]);
    script += &include_str!("page_follow.js")
        .replace("@name", &page_name("menu"))
        .replace("@base", &ums_galaxy::keys::binding_key(owner, "Dialog"));
    let mut session = ums_recovery::query::Session::new(String::new(), false);
    assert_eq!(
        session.probe(&script).unwrap().1,
        ums_recovery::Scalar::Boolean(true)
    );
}
