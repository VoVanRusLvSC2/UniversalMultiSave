"""Refresh only previously bound slots when a map clears a UI variable."""
import re
import quickjs

from ums_scenario.fields import generate

source = """int[3] gv_buttons;
int gv_panel;
void Build() {
gv_panel=DialogLastCreated();
gv_buttons[0]=DialogControlLastCreated();
}"""
for expanded in (False, True):
    code, _ = generate(source, [], [], expanded=expanded)
    body = re.search(r"^void UMS_AutoRefresh\(\) (.*?^})",code,re.M|re.S)[1]
    ctx = quickjs.Context()
    ctx.eval("""
    let gv_buttons=[0,0,0],gv_panel=0,active=new Map(),table=new Map(),writes=0;
    function IntToString(n){return String(n);}
    function DataTableValueExists(_,k){return table.has(k);}
    function DataTableSetBool(_,k,v){table.set(k,v);}
    function DataTableValueRemove(_,k){table.delete(k);}
    function register(k,id){active.set(k,id);writes++;}
    const UMS_RegisterControl=register,UMS_RegisterDialog=register;
    function refresh() """+re.sub(r"^    (string|int) ","    let ",body,flags=re.M))
    assert ctx.eval("""
    refresh();
    if(writes)throw Error("empty slots consumed registry capacity");
    for(let i=0;i<100;i++){
        gv_panel=20+i;
        gv_buttons[1]=130+i;
        refresh();
        if(active.size!==2||![...active.values()].includes(130+i))throw Error("bind");
        gv_panel=-1;gv_buttons[1]=0;
        refresh();
        if([...active.values()].some(id=>id!==0))throw Error("stale handle");
        let before=writes;
        refresh();
        if(before!==writes)throw Error("repeated detach");
    }
    table.size===0
    """)
print("PASS scalar dialog and sparse control refresh detach stale handles once over 100 cycles")
