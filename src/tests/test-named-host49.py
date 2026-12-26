"""A positioning call can read a new host without writing that host."""
from ums_scenario.frontend.recovery_ast import index


def proven(target="gv_icons[i]", group="gv_seats", ref="gv_hosts[i]", x="0", tail="", later="", tree_only=False):
    source = f"""
int[5] gv_icons;
int[5] gv_hosts;
int gv_window;
playergroup gv_seats;
void Build(){{
    int i;
    for (i=0;i<5;i+=1) {{
        DialogControlCreate(gv_window,c_triggerControlTypeImage);
        gv_icons[i]=DialogControlLastCreated();
        libNtve_gf_CreateDialogItemImage(gv_window,80,40,c_anchorTopLeft,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
        gv_hosts[i] = DialogControlLastCreated();
        DialogControlSetPositionRelative({target},{group},c_anchorCenter,{ref},c_anchorCenter,{x},0);
        {tail}
    }}
}}
void Move(){{{later}}}
"""
    tree = index(source)
    assert not tree["errors"]
    if tree_only:
        return tree
    w = tree["widgets"]
    return any(w["widgetOwners"][row[0]][0] == "gv_hosts[]" for row in w["linkedControls"])


cursor="PlayerGroupLoopCurrentDeprecated()"
move=f"DialogControlSetPositionRelative(gv_icons[{cursor}],gv_seats,c_anchorCenter,gv_hosts[{cursor}],c_anchorCenter,0,0);"
assert proven(later=move)
assert not proven(later=move.replace("gv_seats","Next()"))
assert not proven(later=move.replace(cursor,"IntLoopCurrent()",1))
assert proven()
assert not proven(target="gv_icons[Next()]")
assert not proven(group="GetSeats()")
assert not proven(ref="gv_hosts[0]")
assert not proven(target="gv_hosts[i]")
assert not proven(x="Offset()")
assert not proven(tail="Other(DialogControlLastCreated());")
print("PASS named positioning host and unsafe cursor consumers")

from ums_scenario.compiler.selections import linked_constructors


def allocator(tree, length=5, ready=True):
    child, host = "gv_icons[i0]", "gv_hosts[i0]"
    raw = {child:"c_triggerControlTypeImage"} if ready else {}
    linked_constructors(tree, {child:"gv_window",host:"gv_parent[i0]"},
                        {child:[("i0",5)],host:[("i0",length)]},raw,{},set())
    return raw.get(host)


tree=proven(later=move,tree_only=True)
assert allocator(tree)=="c_triggerControlTypeImage"
assert allocator(tree,length=4)=="c_triggerControlTypeImage"
assert not allocator(tree,length=0)
assert not allocator(tree,ready=False)
assert not allocator(proven(later=move.replace("gv_seats","Next()"),tree_only=True))
print("PASS cross-window constructor needs a recoverable consumer and bounded cell counts")

from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.live_owners import verify_live_owners
source="""
int[5] gv_icons;
int[3] gv_hosts;
int[3] gv_windows;
int[5] gv_main;
playergroup gv_seats;
void Create(int w){DialogCreate(w,100,c_anchorTop,0,0,false);}
void Build(){
    int i;

    for (i=0;i<3;i+=1) {
        Create(120);
        gv_main[i]=DialogLastCreated();
        Create(90);
        gv_windows[i]=DialogLastCreated();
        DialogControlCreate(gv_main[i],c_triggerControlTypeImage);
        gv_icons[i]=DialogControlLastCreated();
        DialogControlCreate(gv_windows[i],c_triggerControlTypeImage);
        gv_hosts[i]=DialogControlLastCreated();
        DialogControlSetPositionRelative(gv_icons[i],gv_seats,c_anchorCenter,gv_hosts[i],c_anchorCenter,0,0);
    }
}
"""
code,report=generate(source,[],[],expanded=True)
rows=report.splitlines()
def verify(body):
    stream=list(tokens(body+source))
    verify_live_owners(stream,pairs(stream),rows)

assert "NamedAnchor49" in report and not index(code)["errors"]
verify(code)
guards=[l for l in code.splitlines() if "!UMSF49_NamedAnchor" in l]
assert len(guards)==2 and all("i0<3" in g for g in guards)
for guard in guards:
    for bad in ("",guard.replace("IntToString(i0)","IntToString(0)"),guard.replace("i0<3","i0<5")):
        try:
            verify(code.replace(guard,bad))
        except ValueError:
            continue
        raise AssertionError("unverified binding")

import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy
vm=quickjs.Context()
install(vm,galaxy("GraphControl49").replace("string issue;",'string issue="";'))
vm.eval("""
const c_maxPlayers=3, IntToString=String, UMS_GetMappedPlayer=p=>3-p;
let actual;const DialogControlGetRelativeControl=(id,q)=>q===actual.seat?actual.id:0;
const bank=new Map(),table=new Map(),issues=[];
const UMS_LoadInt=k=>bank.get(k)||0, UMS_LoadString=k=>bank.get(k)||"";
const DataTableValueExists=(_,k)=>table.has(k),DataTableGetInt=(_,k)=>table.get(k);
const DataTableSetString=(_,k,v)=>issues.push(k);
for(let n=0;n<100;n++){
    const id=101+n,seat=1+n%2,k="cu"+seat;
    actual={seat:3-seat,id};
    bank.clear();
    bank.set("cSeats48",6);bank.set("cRaw48",4);bank.set("hRaw48",4);
    bank.set(k+"rel","h");bank.set(k+"pos","1 2 0 0");
    if(!UMSF49_NamedAnchor("c","h",0,true,true))throw Error("preflight");
    table.set("UMS.key.h",id);
    if(!UMSF49_NamedAnchor("c","h",77,false,true))throw Error("rebind");
    if(UMSF49_NamedAnchor("c","h",0,true,false))throw Error("out of range");
    actual.id--;
    if(UMSF49_NamedAnchor("c","h",77,false,true))throw Error("stale handle");
    bank.set(k+"rel","wrong");
    if(UMSF49_NamedAnchor("c","h",0,true,true))throw Error("wrong anchor");
    bank.set(k+"rel","h");bank.set("hRaw48",1);
    if(UMSF49_NamedAnchor("c","h",0,true,true))throw Error("missing anchor");
    bank.set(k+"rel","");
    if(!UMSF49_NamedAnchor("c","h",0,true,false))throw Error("absolute position");
}
""")
print("PASS packed guards and 100 cross-window rebindings with alternating seats")
