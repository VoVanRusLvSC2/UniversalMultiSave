//! A delayed table is a single closed family, including unnamed labels.
use super::super::super::super::projected::Projected;
use super::*;
use ums_recovery::{
    analysis::Analysis,
    query::{Cache, Policy, Session},
};

const SOURCE: &str = r#"
int total;
int board;
int[5] values;
trigger init;
trigger show;
void InitGlobals(){
 int j;
 board=c_invalidDialogId;
 for(j=0;j<=4;j+=1){values[j]=c_invalidDialogControlId;}
}
void Unused(){board=DialogLastCreated();values[2]=DialogControlLastCreated();}
bool Begin(bool test,bool run){
 if(!run){return true;}
 Wait(0.5,c_timeGame);
 TriggerExecute(show,true,false);
 return true;
}
bool Build(bool test,bool run){
 int y;
 playergroup active;
 int p;
 playergroup all;
 int q;
 if(!run){return true;}
 active=PlayerGroupActive();p=-1;
 while(true){p=PlayerGroupNextPlayer(active,p);if(p<0){break;}
 if((PlayerStatus(p)==c_playerStatusActive)){total+=1;}}
 DialogCreate(300,200,c_anchorCenter,0,0,false);
 board=DialogLastCreated();
 y=12;
 libNtve_gf_CreateDialogItemLabel(board,20,20,c_anchorTop,0,0,IntToText(total),Color(0,0,0),false,1.0);
 all=PlayerGroupAll();q=-1;
 while(true){q=PlayerGroupNextPlayer(all,q);if(q<0){break;}
 if((PlayerStatus(q)==c_playerStatusActive)){
 libNtve_gf_CreateDialogItemLabel(board,20,20,c_anchorTop,0,y,PlayerName(q),Color(0,0,0),false,1.0);
 libNtve_gf_CreateDialogItemLabel(board,20,20,c_anchorTop,20,y,IntToText(q),Color(0,0,0),false,1.0);
 values[q]=DialogControlLastCreated();
 y+=21;}}
 return true;
}
void Register(){show=TriggerCreate("Build");}
void Setup(){init=TriggerCreate("Begin");TriggerAddEventMapInit(init);}
void InitMap(){InitGlobals();Register();Setup();}
"#;

#[test]
fn delayed_rows_require_one_worker_and_a_closed_constructor_sequence() {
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
    let triggers = json!({"initializers":[["init","Begin"]],"fixed":[["show","Build"]],
        "report":["Supported\ttrigger\tshow\tSingle startup binding Build, no subscriptions."]});
    let inspect = |source: &str, steps| {
        let tree = ast.project_tree(source).unwrap();
        let ix = proof::Index::new(source, &tree, &triggers["initializers"])?;
        ix.player_rows("board", &triggers, &[(17, "init".into(), steps)])
    };
    let table = inspect(SOURCE, 1).unwrap();
    assert_eq!((table.width, table.titles, table.worker), (5, 1, 17));
    assert_eq!(table.columns, ["values[i0]"]);
    assert!(table.updates.is_empty());
    let refresh = "void Refresh(int n){libNtve_gf_SetDialogItemText(values[n],IntToText(n),PlayerGroupAll());}";
    let with_text = format!("{SOURCE}\n{refresh}");
    let updated = inspect(&with_text, 1).unwrap();
    assert!(updated.updates.contains("values[i0]"));
    assert!(inspect(
        &with_text.replace("SetDialogItemText", "SetDialogItemStyle"),
        1
    )
    .is_none());
    let script = SOURCE.replace(
        "libNtve_gf_CreateDialogItemLabel",
        "UMSX_libNtve_gf_CreateDialogItemLabel",
    );
    let mut projected = Projected::default();
    let locate = |s: &str| table.locate(&ums_galaxy::calls::Syntax::parse(s).unwrap());
    let prefix = "// 🎧\nvoid f(){sound last=SoundLastPlayed();}\n";
    let before = locate(&script).unwrap();
    let after = locate(&format!("{prefix}{script}")).unwrap();
    assert_eq!(before.len(), after.len());
    for ((a, left), (b, right)) in before.iter().zip(after.iter()) {
        assert_eq!((*a + prefix.chars().count(), left), (*b, right));
    }
    assert!(locate(&format!("{script}\n{script}")).is_none());
    assert!(projected.bind_player_rows(table, &script).unwrap());
    assert_eq!(projected.kind("values[i0]"), Some("Control"));
    assert_eq!(projected.kind("board"), Some("Dialog"));
    let (mut checks, mut notes) = (vec![], vec![]);
    projected
        .install(&mut vec![], &mut checks, &mut notes)
        .unwrap();
    assert!(checks.join("\n").contains("UMSF49_WindowRecord(k)"));
    assert!(notes.iter().any(|s| s == "WindowSlots50\tDialog\tboard\t-"));
    assert!(notes.iter().any(|s|s=="GraphControl49\tControl\tvalues[i0]\tboard\tLabel\tlibNtve_gf_CreateDialogItemLabel\t-\t-"));
    for broken in [
        script.replace("values[q]", "values[p]"),
        script.repeat(2),
        SOURCE.to_string(),
    ] {
        let mut blank = Projected::default();
        assert!(!blank
            .bind_player_rows(inspect(SOURCE, 1).unwrap(), &broken)
            .unwrap());
        assert_eq!(blank.kind("board"), None);
    }
    assert!(inspect(SOURCE, 2).is_none());
    for (old, new) in [
        ("Register();Setup();", "Setup();Register();"),
        ("Register();Setup();", "Register();Unused();Setup();"),
        (
            "TriggerExecute(show",
            "TriggerExecute(show,true,false); TriggerExecute(show",
        ),
        ("values[q]", "values[p]"),
        ("values[q]", "Wait(1.0,c_timeGame);values[q]"),
        ("y+=21;", "DialogDestroy(board);y+=21;"),
        ("y+=21;", "Use(values[q]);y+=21;"),
        ("y+=21;", "if(test){y+=21;}"),
        ("(board,20,20", "(total,20,20"),
        ("j<=4", "j<=3"),
    ] {
        assert!(
            inspect(&SOURCE.replace(old, new), 1).is_none(),
            "accepted {new}"
        );
    }
}
