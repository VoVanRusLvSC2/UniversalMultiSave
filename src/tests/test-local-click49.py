"""A local event cursor can select multiple player buttons without escaping."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.click_routes import describe, verify_click_routes

source = """
int[4] gv_a;
int[4] gv_b;
trigger gt;
void Build(int i){
    DialogCreate(100,100,c_anchorTop,0,0,false);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_a[i]=DialogControlLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_b[i]=DialogControlLastCreated();
}
bool Pick(bool conditions,bool actions){
    int cursor;
    cursor=EventDialogControl();
    if(cursor==gv_a[EventPlayer()]){return true;}
    else if(cursor==gv_b[EventPlayer()]){return false;}
    return true;
}
void InitMap(){
    gt=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
"""
paths = {"gv_a[i0]", "gv_b[i0]"}
rows = ["LiveControl48\tControl\t"+p for p in paths]
describe(source, {"gt":"Pick"}, paths, rows, paths)
assert sum(r.startswith("LocalClick49") for r in rows)==2, (rows,index(source)["widgets"]["localClicks"],index(source)["widgets"]["clicks"])


def check(text):
    stream = list(tokens(text))
    assert verify_click_routes(stream, pairs(stream), rows)==2


check(source)
for old,new in (("else if","if"), ("gv_b[EventPlayer()]","gv_b[1]"),
                ("EventDialogControl();","EventDialogControl(); Wait(1,0);"),
                ("c_playerAny","1"), ("int cursor;", "")):
    try:
        check(source.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)
assert not index(source.replace("if(cursor==gv_a", "Wait(1,0); if(cursor==gv_a"))["widgets"]["localClicks"]
print("local click routes passed")


# The callback's condition compares the event directly. Its generated action
# worker must independently prove the same identity across a suspension.
from ums_scenario.verification.click_routes import describe_children

scalar = source.replace("int[4]","int").replace("[i]","").replace("[EventPlayer()]","")
scalar = scalar.replace("cursor=EventDialogControl();", """
    if(EventDialogControl()==gv_a || EventDialogControl()==gv_b){ }
    cursor=EventDialogControl();""")
rows = ["ChildPresence48\tControl\t"+name+"\twindow" for name in ("gv_a","gv_b")]
describe_children(scalar, {"gt":"Pick"}, {"gv_a","gv_b"}, rows)
assert sum(r.startswith("ChildClick49") for r in rows)==2
assert sum(r.startswith("LocalClick49") for r in rows)==2
worker = """
bool UMSW_Run1(){
    int cursor;
    int uwEventDialogControl;
    uwParent=UMSW_Parent(gt,uwSlot);
    if(uwPc!=0){
        uwEventDialogControl=uwDatacontrol2[uwSlot];
        cursor=uwDatacontrol1[uwSlot];
    }else{
        uwEventDialogControl=EventDialogControl();
    }
    if(uwPc==0){cursor=uwEventDialogControl;}
    if(uwPc==0 || (uwPc>=1 && uwPc<=2)){
        if(false || (uwPc==0 && (cursor==gv_a))){return true;}
        else if((uwPc>=1 && uwPc<=2) || (uwPc==0 && (cursor==gv_b))){
            uwDatacontrol1[uwSlot]=cursor;
            uwDatacontrol2[uwSlot]=uwEventDialogControl;
        }
    }
    return true;
}
"""
packed = worker+scalar[:scalar.index("cursor=EventDialogControl();")]+"UMSW_Run1();return true;}\n"+scalar[scalar.index("void InitMap"):]

def verify_worker(text):
    stream = list(tokens(text))
    return verify_click_routes(stream, pairs(stream), rows)

assert verify_worker(packed)==4
for old,new in (("cursor=uwDatacontrol1","cursor=uwDatacontrol2"),
                ("uwDatacontrol2[uwSlot]=uwEventDialogControl","uwDatacontrol1[uwSlot]=uwEventDialogControl"),
                ("cursor==gv_b","cursor==gv_a"), ("else if","if"),
                ("cursor=uwEventDialogControl;", "cursor=uwEventDialogControl; Wait(1,0);")):
    try:
        verify_worker(packed.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)
print("resumed scalar click routes passed")

# Member arrays keep their literal index through both forms of dispatch.
def indexed(text):
    return text.replace("int gv_a;\nint gv_b;", "struct Panel { int[2] slots; }; Panel gv_ui;").replace(
        "gv_a", "gv_ui.slots[0]").replace("gv_b", "gv_ui.slots[1]")


paths = {"gv_ui.slots[i0]"}
rows = ["LiveControl48\tControl\tgv_ui.slots[i0]"]
describe(indexed(scalar), {"gt":"Pick"}, paths, rows, paths)
assert sum(row.startswith("LocalClick49") for row in rows)==2, rows
for text in (indexed(scalar), indexed(packed)):
    assert verify_worker(text)>=2
    for target in ("gv_ui.slots[0]", "gv_ui.slots[i]", "other.slots[1]"):
        try:
            verify_worker(text.replace("cursor==gv_ui.slots[1]", "cursor=="+target))
        except ValueError:
            continue
        raise AssertionError(target)
print("literal member click routes passed")

# Resume a per-player switch only when both columns travel together.
from ums_scenario.verification.click_routes import _resumed_local_hits

dynamic = worker.replace("cursor==gv_a", "cursor==gv_a[uwEventPlayer]").replace(
    "cursor==gv_b", "cursor==gv_b[uwEventPlayer]").replace(
    "uwEventDialogControl=uwDatacontrol2", "uwEventPlayer=uwDataplayer1[uwSlot];uwEventDialogControl=uwDatacontrol2").replace(
    "uwEventDialogControl=EventDialogControl", "uwEventPlayer=EventPlayer();uwEventDialogControl=EventDialogControl").replace(
    "uwDatacontrol2[uwSlot]=uwEventDialogControl", "uwDataplayer1[uwSlot]=uwEventPlayer;uwDatacontrol2[uwSlot]=uwEventDialogControl")


def resumed(code):
    return _resumed_local_hits([token.text for token in tokens(code)], "gt", "cursor", "gv_b[EventPlayer()]")


assert resumed(dynamic)==1
for old,new in (("uwEventPlayer=EventPlayer()", "uwEventPlayer=1"),
                ("uwEventPlayer=uwDataplayer1", "uwEventPlayer=uwDataplayer2"),
                ("uwDataplayer1[uwSlot]=uwEventPlayer;", ""),
                ("gv_b[uwEventPlayer]", "gv_b[EventPlayer()]"),
                ("cursor=uwEventDialogControl;", "uwEventPlayer=2;cursor=uwEventDialogControl;")):
    assert not resumed(dynamic.replace(old,new)),old
