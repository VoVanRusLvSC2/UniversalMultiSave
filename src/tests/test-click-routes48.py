"""A wildcard click must still resolve the current field after ID changes."""
from ums_scenario.verification.click_routes import describe, verify_click_routes
from ums_scenario.parser.lexer import tokens, pairs
from widget_vm48 import install
import quickjs

callback="""bool OnClick(bool conditions,bool actions){
    if (EventDialogControl()==gv_menu.box[2]) { grant(); }
    return true;
}"""
listen="TriggerAddEventDialogControl(gt_click,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);"
source="""struct Menu { int[4] box; };
Menu gv_menu;
trigger gt_click;
""" +callback+'\nvoid InitMap(){gt_click=TriggerCreate("OnClick");'+listen+'}'
rows=["LiveControl48\tControl\tgv_menu.box[i0]\tgv_window\tc_triggerControlTypeButton"]
describe(source,{"gt_click":"OnClick"},{"gv_menu.box[i0]"},rows)
assert len(rows)==2,rows

def check(body):
    t=list(tokens(body))
    assert verify_click_routes(t,pairs(t),rows)==1

check(source)
check(source.replace(listen,"UMSX_"+listen))
for damaged in (source.replace(listen,""),source.replace(listen,listen*2),
                source.replace("box[2]","box[1]"),source.replace("box[2]","box[2]+1"),
                source.replace('"OnClick"','"Other"'),source.replace("c_playerAny","1")):
    try:
        check(damaged)
    except ValueError:
        continue
    raise AssertionError(damaged)
vm=quickjs.Context()
install(vm,callback)
vm.eval("""
let gv_menu={box:[0,0,9,0]},cursor=0,count=0;
function grant(){count++}
function EventDialogControl(){return cursor}
for(let n=0;n<100;n++){
    cursor=gv_menu.box[2];
    gv_menu.box[2]=n+10;
    OnClick(false,true);
    if(count!==n)throw Error("old ID accepted");
    cursor=gv_menu.box[2];
    OnClick(false,true);
    if(count!==n+1)throw Error("wrong effect count");
}
""")
print("PASS direct click route x100, changed IDs, wrong slot, listener duplication and changed callback")

rows = ["LiveControl48\tControl\tgv_menu.box[i0]\tgv_window\tc_triggerControlTypeButton"]
describe(source, {"gt_click":"OnClick"}, {"gv_menu.box[i0]"}, rows)
rows[-1] = rows[-1].rsplit("\t",1)[0]+"\t2"
worker = """bool UMSW_Run9(){
    uwParent=UMSW_Parent(gt_click,uwSlot);
    if(resume){uwEventDialogControl=uwDatacontrol1[uwSlot];}
    else {uwEventDialogControl=EventDialogControl();}
    if(uwEventDialogControl==gv_menu.box[2]){uwDatacontrol1[uwSlot]=uwEventDialogControl;}
    return true;
}"""
split = worker + source.replace("grant();", "UMSW_Run9();")
check(split)
check(callback.replace("OnClick(bool conditions,bool actions)", "UMSX_Action8()") +
      source.replace("grant();", "UMSX_Action8();"))
for wrong in (split.replace("gt_click,uwSlot", "gt_other,uwSlot"),
              split.replace("uwDatacontrol1", "uwDatacontrol2", 1),
              split.replace("UMSW_Run9();", "UMSW_Run7();"),
              split.replace("box[2]", "box[3]", 1)):
    try:
        check(wrong)
    except ValueError:
        continue
    raise AssertionError("incorrect continuation accepted")
print("PASS split callback, action dispatch, wrong trigger, slot, dispatch and target")
