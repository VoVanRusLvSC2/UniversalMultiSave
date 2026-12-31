use super::super::{collect, verify, Field};
use super::*;
const FIELD: &str = "lights[i0].lamp";
const REPORT: &str = "DoodadTint50\t-";
const ANIM_REPORT: &str = "DoodadJournal50\t2";
const SOURCE: &str = r#"
    switches[6] lights;
    string UMSD47_Key(doodad site) {
        if (site==DoodadFromId(17)) { return "UMS.DD47.123456789abc.17"; }
        if (site==DoodadFromId(31)) { return "UMS.DD47.123456789abc.31"; }
        return "";
    }
    void paint(doodad item,color c,fixed h) {
        if ((item!=null)) { UMSD47_Tint(item,c,h); }
    }
    void off(int row) { paint(lights[row].lamp,Color(100,100,100),1.0); }
    void add(int next, doodad panel, doodad target) {
        lights[next].lamp=target;
        lights[next].panel=panel;
        off(next);
    }
    void setup() {
        add(0,DoodadFromId(11),DoodadFromId(17));
        add(1,null,null);
        add(2,null,DoodadFromId(31));
    }
"#;
fn derive(script: &str) -> Option<String> {
    let fields = [Field {
        kind: "doodad".into(),
        path: FIELD.into(),
        axes: vec![("i0".into(), "6".into())],
    }];
    collect(
        &fields,
        &format!("{REPORT}\n{ANIM_REPORT}"),
        [script, galaxy!("DoodadTint")].into_iter(),
    )
    .remove(FIELD)
}
#[test]
fn tint_follows_only_one_argument_and_its_synchronous_initializer() {
    assert_eq!(
        derive(SOURCE).unwrap(),
        format!("{TAG}{FIELD}\t6\t17,31\t1\t123456789abc")
    );
    for (needle, replace) in [
        ("add(1,null,null)", "add(1,null,unknown)"),
        ("add(1,null,null)", "add(1,null,DoodadFromId(dynamic))"),
        ("off(next);", "off(next+1);"),
        ("off(next);", "wait();off(next);"),
        ("paint(lights[row]", "if (enabled) paint(lights[row]"),
        ("lights[row].lamp", "lights[0].lamp"),
        (
            "lights[next].lamp=target;",
            "lights[next].lamp=target; copy(target);",
        ),
        ("item,c,h", "item,c,0.0"),
        ("123456789abc.31", "123456789abc.17"),
    ] {
        assert!(
            derive(&SOURCE.replace(needle, replace)).is_none(),
            "{replace}"
        );
    }
    for other in [
        "other(lights[i]);",
        "other(lights);",
        "copy(lights[i].lamp);",
        "other(DoodadFromId(31));",
        "other(DoodadFromId(slot));",
        "lights[k].lamp=null;",
    ] {
        assert!(
            derive(&format!("{SOURCE} void worker(){{ {other} }}")).is_none(),
            "{other}"
        );
    }
}

#[test]
fn packed_tint_matches_each_phase_and_preserves_journal_order() {
    round_trip(SOURCE, "", false);
}

const SET: &str = r#"ActorSend(ActorFromDoodad(DoodadFromId(17)), "SetOpacity 0.750000");"#;
const OBSERVE: &str = r#"UMSX_Observe("1234567890abcdef","0123456789abcdef");"#;

#[test]
fn opacity_requires_immediate_observation_and_a_bound_replay_arm() {
    let source = SOURCE.replace(
        "DoodadFromId(17));",
        &format!("DoodadFromId(17));{SET} {OBSERVE}"),
    );
    let replay = format!(
        r#"bool UMSX_Repaint(bool testConds,bool runActions) {{
        int i=0; int n; string key; bool matched;
        n=UMSX_LoadPresentation();
        while(i<n) {{
            key=UMSX_Read(i); matched=false;
            if(key=="0123456789abcdef") {{ {SET} matched=true; }}
            UMSX_Result(matched); i+=1;
        }}
        return true;
    }}
    void bind() {{ UMSX_Bind(17,TriggerCreate("UMSX_Repaint")); }}"#
    );
    round_trip(&source, &replay, true);
    for broken in [
        source.replace(OBSERVE, ""),
        source.replace(SET, &format!("Wait(1); {SET}")),
        source.replace("0.750000", "1.1"),
        source.replace("0.750000", "0.5 2.0"),
        source.replace("SetOpacity", "SetSomething"),
        source.replace(OBSERVE, &format!("if(p) {OBSERVE}")),
    ] {
        assert!(derive(&broken).is_none());
    }
}

#[test]
fn animation_requires_a_closed_set_of_placements_and_commands() {
    let source = SOURCE
        .replace(
            "paint(lights[row].lamp,Color(100,100,100),1.0);",
            "UMSD47_Animation(lights[row].lamp,1); UMSD47_Animation(lights[row].lamp,2);",
        )
        .replace("off(next);", "");
    assert_eq!(
        derive(&source).unwrap(),
        format!("{ANIMATION}{FIELD}\t6\t17,31\t2\t123456789abc\t1,2")
    );
    round_trip(&source, "", false);
    for broken in [
        source.replace("lamp,2", "lamp,n"),
        source.replace("lamp,2", "lamp,0"),
        source.replace("lamp,1", "lamp,1,2"),
        source.replace("add(1,null,null)", "add(1,null,dynamic)"),
        source.replace(
            "lights[next].lamp=target;",
            "lights[next].lamp=target; observe(target);",
        ),
        format!("{source} void alias(){{change(DoodadFromId(17));}}"),
        format!("{source} void overwrite(){{lights[4].lamp=null;}}"),
    ] {
        assert!(derive(&broken).is_none());
    }
}

fn round_trip(source: &str, replay: &str, opacity: bool) {
    let receipt = derive(source).unwrap();
    let code = record_code(&receipt).unwrap().unwrap();
    let presentation = if opacity {
        "UMSX_SavePresentation();"
    } else {
        ""
    };
    let key = binding_key(FIELD, "doodad");
    let bank = |action: &str| {
        format!(r#"i0=0; while(i0<6) {{ k="{key}"+"_"+IntToString(i0); {action} i0+=1; }}"#)
    };
    let save = bank(&format!("UMS47_doodadSave(k,{FIELD});"));
    let load = bank(
        &galaxy!("ReferenceRestore50")
            .replace("@type", "doodad")
            .replace("@field", FIELD),
    );
    let check = bank(
        r#"if (!UMS47_doodadValid(k)) { DataTableSetString(true,"UMS.Block","Invalid doodad reference "+k); return false; }"#,
    );
    let script = format!(
        r#"{source} {replay} {} {}
    int UMS47_doodadKey(doodad value){{if(value==DoodadFromId(17)){{return 1;}}if(value==DoodadFromId(31)){{return 2;}}}}
    doodad UMS47_doodadLoad(){{if(key==1){{return DoodadFromId(17);}}if(key==2){{return DoodadFromId(31);}}}}
    void UMSD47_IO(bool save){{UMSD47_One(17,save);UMSD47_One(31,save);}}
    bool UMS_AutoCapture(){{ {save} UMSD47_IO(true);{} {presentation} }}
    bool UMS_AutoCheckFields(){{ {check} {} }}
    bool UMS_AutoApply(){{ {load} UMSD47_IO(false);{} }}"#,
        galaxy!("DoodadTint"),
        code.body,
        code.capture,
        code.check,
        code.restore
    );
    let animated = receipt.starts_with(ANIMATION);
    let rows = vec![
        receipt,
        if animated { ANIM_REPORT } else { REPORT }.into(),
        format!("Supported\tdoodad\t{FIELD}\ttint"),
    ];
    let valid = |script: &str| verify(&tokens(script).unwrap(), &rows, std::iter::empty()).is_ok();
    assert!(valid(&script));
    if opacity {
        assert!(code.body.contains("UMSF55_Opacity"));
        for bad in [
            script.replace(replay, ""),
            script.replace(replay, &replay.replace("0.750000", "0.8")),
            script.replace(
                replay,
                &replay.replace("0123456789abcdef", "1123456789abcdef"),
            ),
            script.replace(presentation, ""),
            script.replace("UMSX_Bind(17", "UMSX_Bind(18"),
            script.replace("found==1", "found>=0"),
        ] {
            assert!(!valid(&bad));
        }
    }
    let specific = if animated {
        [
            ("action==2", "action==3"),
            ("Anim56", "OldMarker"),
            ("action+1", "action+2"),
        ]
    } else {
        [
            ("journal+\"H\"", "journal+\"C\""),
            ("DataTableGetFixed", "fake"),
            ("DataTableSetColor", "wrong"),
        ]
    };
    for (needle, bad) in specific.into_iter().chain([
        ("index<6", "index<5"),
        ("UMS47_doodadMatches", "other"),
        ("UMSD47_One(31,save);", ""),
        ("UMSD47_IO(false);", ""),
        (code.check.as_str(), ""),
        (code.restore.as_str(), ""),
        (code.capture.as_str(), ""),
    ]) {
        assert!(!valid(&script.replacen(needle, bad, 1)), "{needle}");
    }
    let late = script
        .replace("UMSD47_IO(false);", "")
        .replace(&code.restore, &format!("{}UMSD47_IO(false);", code.restore));
    assert!(!valid(&late));
    assert!(verify(
        &tokens(&script).unwrap(),
        &rows,
        ["void alias(){move(DoodadFromId(17));}"].into_iter()
    )
    .is_err());
    assert!(verify(&tokens(&script).unwrap(), &[], std::iter::empty()).is_err());
}
