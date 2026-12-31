use super::*;
use ums_recovery::{
    analysis::Analysis,
    query::{Cache, Policy, Session},
};

const SOURCE: &str = r#"
int panel;
int[5] rows;
trigger init;
void InitGlobals(){
 int j;
 panel=c_invalidDialogId;
 for(j=0;j<=4;j+=1){rows[j]=c_invalidDialogControlId;}
}
bool Begin(bool testConds,bool runActions){
 int i;
 fixed y;
 const int top=4;
 const int step=1;
 y=0.0;
 if (!runActions){return true;}
 DialogCreate(300,600,c_anchorRight,0,-100,true);
 DialogSetImageVisible(DialogLastCreated(),false);
 panel=DialogLastCreated();
 i=1;
 for (;((step>=0 && i<=top)||(step<0 && i>=top));i+=step){
 libCamp_gf_CreateDialogItemInGrid(DialogLastCreated(),c_triggerControlTypeButton,c_anchorTop,0.0,y,4.0,1.0,PlayerName(i));
 libNtve_gf_SetDialogItemImage(DialogControlLastCreated(),"button",PlayerGroupAll());
 rows[i]=DialogControlLastCreated();
 y+=1.0;
 if ((PlayerHandle(i)=="example")){DialogControlSetEnabled(DialogControlLastCreated(),PlayerGroupAll(),false);}
 }
 return true;
}
void Click(){
 int id;
 id=EventDialogControl();
 if (id==rows[1]){DialogSetVisible(panel,PlayerGroupAll(),false);}
 if (EventDialogControl()==rows[2]){DialogControlSetVisible(rows[2],PlayerGroupAll(),false);}
}
void Setup(){init=TriggerCreate("Begin");TriggerAddEventMapInit(init);}
void InitMap(){InitGlobals();Setup();}
"#;

#[test]
fn conditional_buttons_require_closed_publication_and_rebound_clicks() {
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
    let inspect = |source: &str| {
        let tree = ast.project_tree(source).unwrap();
        let triggers = json!([["init", "Begin"]]);
        let ix = proof::Index::new(source, &tree, &triggers)?;
        ix.roster("panel", &Names::new())
    };
    let table = inspect(SOURCE).unwrap();
    assert_eq!((table.width, table.low, table.high), (5, 1, 4));
    for (from, to) in [
        ("top=4", "top=5"),
        ("step=1", "step=2"),
        ("y=0.0;", "if (runActions){y=0.0;}"),
        ("y+=1.0;", "y+=Offset();"),
        ("PlayerName(i)", "CustomLabel(i)"),
        ("rows[i]=", "rows[2]="),
        ("id=EventDialogControl();", "id=Other();"),
        ("y+=1.0;", "y+=1.0;Wait(1.0,0);"),
        ("int id;", "int id;int copied=rows[1];"),
        ("int id;", "int id;DialogDestroy(panel);"),
        (
            "int id;",
            "int id;TriggerAddEventDialogControl(init,rows[2],1);",
        ),
        (
            "int id;",
            "int id;libNtve_gf_SetDialogItemText(rows[2],PlayerName(2),PlayerGroupAll());",
        ),
    ] {
        assert!(inspect(&SOURCE.replace(from, to)).is_none(), "{to}");
    }
}
