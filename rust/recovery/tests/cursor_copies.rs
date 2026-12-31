//! Execute the exact emitted loops. No widget natives are installed: a cursor
//! copy must remain inert even when the old number has since been reused.
use rquickjs::{CatchResultExt, Context, Runtime};
use ums_galaxy::transfer::{cursor_copies, Phase, Plan};

#[test]
fn copies_round_trip_without_accessing_stale_controls() {
    let source = "int[4] ids; bool click(){if(EventDialogControl()==button){ids[2]=DialogControlLastCreated();}return true;}";
    let path = "ids[i0]";
    let proofs = cursor_copies::collect([path].into_iter(), [source].into_iter()).unwrap();
    let plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let mut script = String::new();
    for (phase, name) in [(Phase::Save, "save"), (Phase::Prepare, "restore")] {
        let row = plan
            .row(path, "Control", vec![("i0".into(), "4".into())], phase)
            .unwrap();
        let step = proofs[path].step(&row).unwrap();
        let mut lines = row.begin();
        lines.extend(row.finish(&step.code).unwrap());
        script += &format!("function {name}(){{let i0,k; {} }}", lines.join("\n"));
        if row.save() {
            script += &format!(
                "function valid(){{let i0,k; {} return true; }}",
                step.checks.join("\n")
            );
        }
    }
    script += r#"
    let ids=[0,0,81,0], bank=new Map();
    const IntToString=String, libA55E0401_gv_ums_src=0, libA55E0401_gv_ums_sec=0;
    function UMS_SaveInt(k,v){bank.set("I"+k,v);}
    function UMS_LoadInt(k){return bank.get("I"+k)||0;}
    function UMSX_BankKeyExists(src,sec,key){return bank.has(key);}
    save();
    if(bank.size!==4)throw Error('missing slots');
    for(let i=0;i<100;i++){
      ids=[9,10,11,12];
      if(!valid())throw Error('valid record rejected');
      restore();
      if(ids.join()!=='0,0,81,0')throw Error('stale number or missing zero');
      ids[2]=55;
    }
    save(); ids.fill(0); restore();
    if(ids[2]!==55)throw Error('new click lost');
    bank.delete(bank.keys().next().value);
    if(valid())throw Error('missing zero accepted');
    "#;
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
