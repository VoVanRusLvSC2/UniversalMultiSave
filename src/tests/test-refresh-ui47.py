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
    code, _ = generate(source, [], [], expanded=expanded, index_controls=expanded)
    assert code.count("UMSW_ResetButtons();")==int(expanded)
    assert code.count("UMSW_Track(")==int(expanded)
    assert ("UMSW_Track(k,gv_buttons[i0]);" in code)==expanded
    body = re.search(r"^void UMS_AutoRefresh\(\) (.*?^})",code,re.M|re.S)[1]
    ctx = quickjs.Context()
    ctx.eval("""
    let gv_buttons=[0,0,0],gv_panel=0,active=new Map(),table=new Map(),writes=0;
    function IntToString(n){return String(n);}
    function DataTableValueExists(_,k){return table.has(k);}
    function DataTableSetBool(_,k,v){table.set(k,v);}
    function DataTableValueRemove(_,k){table.delete(k);}
    function register(k,id){active.set(k,id);writes++;}
    function UMSW_Track(key,id){if(id<=0||id===gv_panel)throw Error("wrong event target");}
    function UMSW_ResetButtons(){}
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

from ums_scenario.analysis.globals import ScriptState
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.templates import galaxy
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.widget_fades import verify_widget_fades
grid_helpers = re.findall(r"^void UMSL_\w+\(.*?^}",galaxy("LibraryLayout"),re.M|re.S)
assert len(grid_helpers)==2
for helper in grid_helpers:
    verify_worker(helper)
state=ScriptState()
state.rows=[("libUI_gv_cells[i0]","Control",[("i0","4300")])]
for indexed in (True,False):
    code, report = generate("",[],[],scripts=state,expanded=True,index_controls=indexed)
    stream=list(tokens(code))
    assert verify_widget_fades(stream,pairs(stream),report.splitlines())==1
    for damaged in (code.replace("id=libUI_gv_cells[i0];","id=libUI_gv_cells[0];"),
                    code.replace("UMSL_Grid(k,libUI_gv_cells[i0],false)","UMSL_Grid(k,libUI_gv_cells[0],false)")):
        stream=list(tokens(damaged))
        try:
            verify_widget_fades(stream,pairs(stream),report.splitlines())
        except ValueError as exc:
            assert "grid" in str(exc)
        else:
            raise AssertionError("Wrong grid index accepted")
    route = re.search(r"^void UMSF48_WidgetFades\(bool pause\) (.*?^})",code,re.M|re.S)[1]
    ctx=quickjs.Context()
    ctx.eval("""
    let libUI_gv_cells=Array(4300).fill(0), calls=[];
    function IntToString(n){return String(n);}
    function DataTableValueExists(_,k){return ["UMS.fadeEnd.44","UMS.fadeEnd.88"].includes(k);}
    function UMSX_HoldControl(id,pause){calls.push([id,pause]);}
    function hold(pause) """+re.sub(r"^    int ","    let ",route,flags=re.M))
    assert ctx.eval("""
        libUI_gv_cells[0]=42;
        libUI_gv_cells[4299]=44; hold(true);
        libUI_gv_cells[4299]=88; hold(false);
        JSON.stringify(calls)==="[[44,true],[88,false]]"
    """)
    body = re.search(r"^void UMS_AutoRefresh\(\) (.*?^})",code,re.M|re.S)[1]
    assert "UMS_RegisterControl" not in body
    if not indexed:
        assert "libUI_gv_cells" not in body
        continue
    ctx=quickjs.Context()
    ctx.eval("""
    let libUI_gv_cells=Array(4300).fill(0), seen=new Map();
    function IntToString(n){return String(n);}
    function UMSW_ResetButtons(){seen.clear();}
    function UMSW_Track(k,id){if(id<=0)throw Error("empty cell");seen.set(k,id);}
    function refresh() """+re.sub(r"^    (string|int) ","    let ",body,flags=re.M))
    assert ctx.eval("""
    libUI_gv_cells[4299]=44; refresh();
    let key=Array.from(seen.keys())[0];
    libUI_gv_cells[4299]=88; refresh();
    seen.size===1 && seen.get(key)===88 && key.endsWith("_4299")
    """)
print("PASS late click in library grid keeps field coordinates without using ordinary registry")
