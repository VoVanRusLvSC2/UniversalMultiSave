"""Check the real emitted codec, including substitution of another valid ordinal."""
import quickjs
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.compiler.region_aliases import prove, verdict, witness
from ums_scenario.compiler.static_refs import checkpoint_ref
from ums_scenario.parser.lexer import tokens
from ums_scenario.presentation import binding_key
from ums_scenario.verification.area_aliases import verify

ids = (2, 14)
for extra in ("", "send(area);", "region other=area;", "RegionAddRegion(other,other);",
              "area=RegionFromId(3);", "area=unknown();"):
    state = ScriptState(static_refs={"area":ids}, region_ids=ids)
    state.library_graph.providers["LibA"] = "region area;"
    prove(state, ["void Run(){area=null;area=RegionFromId(2);area=RegionFromId(14);"
                  "RegionGetCenter(area);" + extra + "}"])
    assert bool(state.area_aliases) == (not extra), extra

# Bank ordinals must match the complete, canonical set in the linked AST.
for expected, placed in (((14, 2), ids), ((2, 2, 14), ids), (ids, (2,)), ((2,), ids)):
    state = ScriptState(static_refs={"area": expected}, region_ids=placed)
    state.library_graph.providers["LibA"] = "region area; void Init(){area=RegionFromId(14);}"
    prove(state, ["void Run(){area=RegionFromId(2);}"])
    assert not state.area_aliases, (expected, placed)

key = f'k="{binding_key("area","region")}";'
checks = []
save = checkpoint_ref("region","area",ids,True,checks,key)
save += " " + witness("area",ids,checks,key)
restore = checkpoint_ref("region","area",ids,False,[],key)
check = " ".join(checks)
rows = []
verdict("area",ids,rows)
script = key + save + check + key + restore
verify(list(tokens(script)), rows, ids)
for changed, report, manifest in (
    (script.replace("Origin","Bogus",1),rows,ids),
    (script.replace("area=RegionFromId(14)", "area=null"),rows,ids),
    (script,rows[1:],ids), (script,rows,(2,))):
    try:
        verify(list(tokens(changed)), report, manifest)
    except ValueError:
        continue
    raise AssertionError("Invalid packed alias accepted")

quickjs.Context().eval("""
let k,mask,area,bank={},targets,issue;
function RegionFromId(i){return targets[i]}
function UMS_SaveInt(key,n){bank[key]=n}
function UMS_LoadInt(key){return bank[key]||0}
function libA55E0401_gf_GuiGet(key){return bank[key]||""}
function UMS_RegionState(key,a,s){if(s)bank["P"+key]=a.offset;else a.offset=bank["P"+key]}
function DataTableSetString(_,e,s){issue=e}
function save(){"""+key+save+"""}
function check(){"""+check+"""return true}
function load(){"""+key+restore+"""}
function fresh(){return {2:{offset:9},14:{offset:13}}}
function expect(x){if(!x)throw Error("alias mismatch")}
targets=fresh();
for(let i=0;i<100;i++)for(let id of [0,2,14]){
 bank={};area=targets[id]||null;save();
 let n=bank[k];bank[k]=n===2?3:2;
 expect(!check() && issue==="UMS.Block");bank[k]=n;
 targets=fresh();area=targets[14];if(id)targets[id].offset=-9;
 expect(check());load();expect(area===(targets[id]||null));
 if(id)expect(area.offset===(id===2?9:13));
 delete bank[k+"Origin"];expect(!check());
}
""")
print("PASS external nullable region alias, AST exclusions, packed tampering and fresh IDs x100")
