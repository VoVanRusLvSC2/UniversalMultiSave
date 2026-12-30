use super::*;
use ums_recovery::{
    analysis::Analysis,
    query::{Cache, Policy, Session},
};

// Nonzero lower bounds, reversed axes and a projected last write. The
// order of declarations deliberately differs from registration order.
const SOURCE: &str = r#"
struct Sheet {
    int window;
    int[7] pages;
    int[6][5] icons;
    int[6] picks;
};
Sheet gv_sheet;
trigger gv_a;
trigger gv_b;
bool ready=false;
void Variables(){
    int j;
    int k;
    gv_sheet.window=c_invalidDialogId;
    for(j=0;j<=6;j+=1){gv_sheet.pages[j]=c_invalidDialogControlId;}
    for(j=0;j<=5;j+=1){gv_sheet.picks[j]=c_invalidDialogControlId;}
    for(j=0;j<=5;j+=1){
        for(k=0;k<=4;k+=1){gv_sheet.icons[j][k]=c_invalidDialogControlId;}
    }
}
bool Pages(bool check,bool run){
    int outer;
    int inner;
    const int firstLimit=3;
    const int secondLimit=4;
    const int firstStep=1;
    const int secondStep=1;
    if(!run){return true;}
    DialogCreate(320,210,c_anchorCenter,0,0,true);
    gv_sheet.window=DialogLastCreated();
    outer=1;
    for(;((firstStep>=0&&outer<=firstLimit)||(firstStep<0&&outer>=firstLimit));outer+=firstStep){
        DialogControlCreate(gv_sheet.window,c_triggerControlTypePanel);
        gv_sheet.pages[outer]=DialogControlLastCreated();
        DialogControlSetVisible(gv_sheet.pages[outer],PlayerGroupAll(),false);
        DialogControlSetSize(gv_sheet.pages[outer],PlayerGroupAll(),150,80);
        inner=2;
        for(;((secondStep>=0&&inner<=secondLimit)||(secondStep<0&&inner>=secondLimit));inner+=secondStep){
            DialogControlCreateInPanel(gv_sheet.pages[outer],c_triggerControlTypeImage);
            gv_sheet.icons[inner][outer]=DialogControlLastCreated();
            DialogControlCreateInPanel(gv_sheet.pages[outer],c_triggerControlTypeListBox);
            gv_sheet.picks[inner]=DialogControlLastCreated();
        }
    }
    return true;
}
bool Opener(bool check,bool run){
    if(!run){return true;}
    DialogCreate(64,48,c_anchorTop,40,0,true);
    gv_sheet.window=DialogLastCreated();
    return true;
}
void First(){gv_a=TriggerCreate("Opener");TriggerAddEventMapInit(gv_a);}
void Second(){gv_b=TriggerCreate("Pages");TriggerAddEventMapInit(gv_b);}
void Register(){First();Second();}
void Library(){if(ready){return;} ready=true; Variables();Register();}
void InitMap(){Library();}
"#;

#[test]
fn library_grid_requires_order_and_closed_induction_variables() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
    let api = crate::coverage::frontend(&root).unwrap();
    let cache = Cache::default();
    let mut vm = Session::new(api.bundle("worker").unwrap(), false);
    let ast = Analysis {
        frontend: &api,
        worker: &mut vm,
        cache: &cache,
        policy: Policy::Memory,
    };
    let init = json!([]);
    let proof = |src: &str| {
        let tree = ast.project_tree(src).unwrap();
        proof::Index::new(src, &tree, &init)?.startup_grid("gv_sheet.window", &Names::new())
    };
    let (window, cells) = proof(SOURCE).unwrap();
    assert_eq!(
        window.slots.values().copied().next(),
        SOURCE
            .lines()
            .position(|l| l.contains("DialogCreate(320"))
            .map(|i| i + 1)
    );
    let image = &cells["gv_sheet.icons[i0][i1]"];
    assert_eq!(image.capacity, [6, 5]);
    assert_eq!(image.bounds, [(2, 4), (1, 3)]);
    assert_eq!(image.panel, "gv_sheet.pages[i1]");
    assert_eq!(cells["gv_sheet.picks[i0]"].panel, "gv_sheet.pages[3]");
    for (from, to) in [
        ("First();Second();", "Second();First();"),
        ("First();Second();", "First();Second();Second();"),
        ("First();Second();", "First();if(ready){Second();}"),
        ("Variables();Register();", "Register();Variables();"),
        ("j<=5", "j<5"),
        ("firstStep=1", "firstStep=2"),
        ("inner=2;", "inner=2;outer+=1;"),
        ("inner=2;", "Wait(1.0,c_timeGame);inner=2;"),
        ("inner=2;", "if(ready){continue;}inner=2;"),
        (
            "pages[outer],c_triggerControlTypeImage",
            "pages[1],c_triggerControlTypeImage",
        ),
        ("icons[inner][outer]", "icons[outer][outer]"),
        ("inner=2;", "gv_sheet.window=c_invalidDialogId;inner=2;"),
        ("inner=2;", "DialogDestroy(gv_sheet.window);inner=2;"),
        ("inner=2;", "TriggerExecute(gv_b,true,true);inner=2;"),
        (
            "void InitMap()",
            "void Copy(){Sheet copy;copy=gv_sheet;} void InitMap()",
        ),
        (
            "void InitMap()",
            "void Copy(){int alias;alias=gv_sheet.icons[2][1];} void InitMap()",
        ),
    ] {
        assert!(proof(&SOURCE.replace(from, to)).is_none(), "{to}");
    }
}
