"""Execute generated region identity helpers with a sparse 736-region fixture."""
import re
import quickjs
from ums_scenario.compiler.regions import region_runtime
from ums_scenario.frontend.recovery_ast import verify_worker

ids = list(range(0,1472,2))
runtime = region_runtime(reversed(ids))
verify_worker(runtime)
src = runtime.split("void UMSW_SaveRegion")[0]
src = src.replace("bool uw47SameBankSession()", "function uw47SameBankSession()").replace("    string binding=", "    let binding=")
src = src.replace("region[4096] uw47DynamicArea;","let uw47DynamicArea=Array(4096).fill(null);")
src = src.replace("int uw47AreaCount;","let uw47AreaCount=0;")
src = src.replace("int[16] uwRecentRegionKey;", "let uwRecentRegionKey=Array(16).fill(0);")
src = src.replace("int uwRegionCursor;", "let uwRegionCursor=0;")
src = re.sub(r"^(?:int|region|bool) ((?:UMSW_|uw47)\w+)\((?:int|region) ",r"function \1(",src,flags=re.M)
src = re.sub(r"^    int ", "    let ", src, flags=re.M)
vm=quickjs.Context()
vm.eval("""
let calls=0;
const areas=Array.from({length:1472},(_,i)=>({id:i}));
function RegionFromId(i) {
    if(i<0 || i>=1472 || i%2) throw Error("non-manifest lookup");
    calls++;
    return areas[i];
}
""" + src)
vm.eval("""
let libA55E0401_gv_ums_sec="A", currentCheck=42;
function libA55E0401_gf_GuiGet(k){
 if(k.startsWith("P")) return offsets[k.slice(1)]===undefined?"":String(offsets[k.slice(1)])+" 0 0 0";
 return "7";
}
function libA55E0401_gf_GuiSessionKey(k){return k;}
function libA55E0401_gf_GuiInt(k){return currentCheck;}
function DataTableValueExists(_,k){return k==="checkA7";}
function DataTableGetInt(_,k){return 42;}
""")
assert vm.eval("UMSW_RegionKey(null)") == 1
assert vm.eval("UMSW_RegionKey(areas[1470])") == 1472
assert vm.eval("calls") == 736
assert vm.eval("for(let i=0;i<512;i++) UMSW_RegionKey(areas[1470]); calls") == 1248
assert vm.eval("let old=areas[1470]; areas[1470]={}; UMSW_RegionKey(old)") == 0
assert vm.eval("UMSW_RegionKey(areas[1470])") == 1472
assert vm.eval("[0,3,-2,1473,2147483647].every(k=>!UMSW_ValidRegion(k))")
assert vm.eval("areas.every((v,i)=>i%2 || UMSW_RegionValue(UMSW_RegionKey(v))===v)")
assert vm.eval("""let dynamic={},aliasKey=uw47Index(dynamic);
for(let i=0;i<512;i++){
 if(uw47Index(dynamic)!==aliasKey || uw47Get(aliasKey)!==dynamic || !UMSW_ValidRegion(aliasKey)) throw Error("dynamic wait");
}
libA55E0401_gv_ums_sec="B";!UMSW_ValidRegion(aliasKey)""")
assert vm.eval('libA55E0401_gv_ums_sec="A";currentCheck=43;!UMSW_ValidRegion(aliasKey)')
assert vm.eval('currentCheck=42;UMSW_ValidRegion(aliasKey)&&!UMSW_ValidRegion(-4098)')
print("PASS 512 aliases of a dynamic wait region, different bank and changed revision rejected")
# Exercise actual wait serialization, including the distinction between an
# absent handle, another shape in the same slot and a fresh game.
wait_src = "void UMSW_SaveRegion"+runtime.split("void UMSW_SaveRegion",1)[1]
wait_src = re.sub(r"^(?:void|bool|region) (UMSW_\w+)\(",r"function \1(",wait_src,flags=re.M)
wait_src = re.sub(r"(?<=[(,])(?:string|region) (?=\w+[,)])","",wait_src)
wait_src = re.sub(r"^    (?:int|region) ","    let ",wait_src,flags=re.M)
vm.eval("""
let records={},offsets={},failure="",libA55E0401_gv_ums_sameSession=true;
function UMS_SaveInt(k,v){records[k]=v;}
function UMS_LoadInt(k){return records[k];}
function UMS_RegionState(k,a,save){if(save)offsets[k]=a.pos;else a.pos=offsets[k];}
function DataTableSetString(_,k,v){failure=v;}
"""+wait_src)
assert vm.eval("""dynamic.pos=8;
UMSW_SaveRegion("r",dynamic);dynamic.pos=40;
UMSW_SaveRegion("absent",null);
UMSW_LoadRegion("r")===dynamic && dynamic.pos===8 && UMSW_LoadRegion("absent")===null && !failure""")
assert vm.eval("""delete offsets.r;
if(UMSW_ValidRegionRecord("r") || !UMSW_ValidRegionRecord("absent")) throw Error("missing wait position");
offsets.r=0; UMSW_ValidRegionRecord("r")""")
assert vm.eval("""libA55E0401_gv_ums_sameSession=false;
UMSW_LoadRegion("r")===null && failure.includes("Missing dynamic wait region")""")
print("PASS suspended region restores original handle and offset, explicit null and foreign-session checks")
print("PASS sparse 736-region identity manifest, 512 repeated hits, invalid keys and stale handle eviction")

from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.compiler.regions import field_regions
from ums_scenario.frontend.recovery_ast import index

with TemporaryDirectory() as tmp:
    path=Path(tmp)
    (path/"Regions").write_text('<Regions><region id="1"/><region id="7"/></Regions>')
    text="region[3] gv_area; void f(){ gv_area[1]=RegionFromId(7); }"
    state=scan_scripts(ET.fromstring("<TriggerData/>"),text,{},path)
    generated,report=generate(text,[],[],expanded=True,scripts=state)
    assert "UMS47_regionValid(k)" in generated and "UMS47_regionLoad(k,gv_area[" in generated
    assert "RegionFromId(7)" in generated and "RegionFromId(2)" not in generated
    assert not index(generated)["errors"],index(generated)["errors"][:2]

src=field_regions([1,7]).replace("    string binding=", "    let binding=")
src=src.replace("region[4096] ums47DynamicArea;","let ums47DynamicArea=Array(4096).fill(null);")
src=src.replace("int ums47AreaCount;","let ums47AreaCount=0,libA55E0401_gv_ums_sameSession=true;")
src=src.replace("int[16] uf47RecentRegionKey;","let uf47RecentRegionKey=Array(16).fill(0);")
src=src.replace("int uf47RegionCursor;","let uf47RegionCursor=0;")
src=re.sub(r"^(?:void|bool|int|region) (\w+)\(",r"function \1(",src,flags=re.M)
src=re.sub(r"\b(?:int|region|string) (?=\w+[,)]|\w+,region)","",src)
src=re.sub(r"^    (?:int|region) ","    let ",src,flags=re.M)
vm=quickjs.Context()
vm.eval("""
let libA55E0401_gv_ums_sec="A", candidate=17;
function libA55E0401_gf_GuiGet(k){
 if(k.startsWith("P")) return offsets[k.slice(1)]===undefined?"":String(offsets[k.slice(1)])+" 0 0 0";
 return "1";
}
function libA55E0401_gf_GuiSessionKey(k){return k;}
function DataTableValueExists(_,k){return k==="checkA1";}
function DataTableGetInt(_,k){return 17;}
function libA55E0401_gf_GuiInt(k){return candidate;}
let areas={1:{x:1},7:{x:7}}, written={}, offsets={}, errors=[];
function RegionFromId(id){if(!(id in areas))throw Error("bad id");return areas[id];}
function UMS_SaveInt(k,id){written[k]=id;}
function UMS_LoadInt(k){return written[k]||0;}
function UMS_RegionState(k,a,save){if(save)offsets[k]=a.x;else a.x=offsets[k];}
function DataTableSetString(_,k,msg){errors.push(msg);}
"""+src)
assert vm.eval("""for(let i=0;i<100;i++){
 UMS47_regionSave("k",areas[7]);areas[7]={x:0};
 if(!UMS47_regionValid("k")||UMS47_regionLoad("k",areas[1])!==areas[7]||areas[7].x!==7||areas[1].x!==1)throw Error("rebind");
 UMS47_regionSave("k",null);if(UMS47_regionLoad("k",areas[7])!==null)throw Error("null");
}
delete offsets.k;
if(!UMS47_regionValid("k")) throw Error("null region needs no position");
written.k=9;
if(UMS47_regionValid("k")) throw Error("lost placed coordinates");
offsets.k=0;
if(!UMS47_regionValid("k")) throw Error("zero offset rejected");
written.k=4;!UMS47_regionValid("k")""")
assert vm.eval("""let custom={x:22};UMS47_regionSave("k",custom);custom.x=9;
UMS47_regionLoad("k",custom)===custom && custom.x===22 &&
UMS47_regionLoad("k",areas[1])===custom && areas[1].x===1 && errors.length===0""")
print("PASS placed region arrays rebind by ID and clear future values x100, refusing offsets on unrelated placed regions")

assert vm.eval('''let other={x:22};
for(let i=0;i<100;i++){
 UMS47_regionSave("a",custom);UMS47_regionSave("b",other);
 custom.x=10;other.x=11;
 if(UMS47_regionLoad("a",other)!==custom || custom.x!==22 || other.x!==11) throw Error("wrong dynamic handle");
 if(UMS47_regionLoad("b",null)!==other || other.x!==22) throw Error("lost dynamic handle");
}
ums47AreaCount===2 && written.a!==written.b && errors.length===0''')
assert vm.eval('''libA55E0401_gv_ums_sameSession=false;
UMS47_regionLoad("a",areas[1])===areas[1] && errors.length===1 && areas[1].x===1''')
assert vm.eval('''libA55E0401_gv_ums_sameSession=true;
written.a=-4098;!UMS47_regionValid("a")''')
print("PASS dynamic region identity and alias separation x100, no handle reuse across matches")

assert vm.eval('''let foreign={x:390};
libA55E0401_gv_ums_sameSession=false;
delete offsets.a;
if(UMS47_regionValid("a")) throw Error("lost dynamic coordinates");
offsets.a=22;
written.a=-1;
if(UMS47_regionValid("a")) throw Error("reserved slot");
written.a=-4;
if(UMS47_regionValid("a")) throw Error("missing local slot");
candidate=18;
if(!UMS47_regionValid("a")) throw Error("foreign record mistaken for local");
UMS47_regionLoad("a",foreign)===foreign && foreign.x===390 && errors.length===2''')
print("PASS selected bank session checked before world mutation, foreign dynamic region offset left untouched")

with TemporaryDirectory() as tmp:
    text="region[3] gv_area; void f(){ gv_area[1]=MakeArea(); }"
    for manifest in (None, "<Regions/>", "<Regions><region id='bad'/></Regions>"):
        if manifest:
            (Path(tmp)/"Regions").write_text(manifest)
        state=scan_scripts(ET.fromstring("<TriggerData/>"),text,{},Path(tmp))
        generated,report=generate(text,[],[],expanded=True,scripts=state)
        assert "RegionFromId(" not in generated
        assert "UMS47_regionSave(k,gv_area[" in generated, report
        assert "UMS47_regionLoad(k,gv_area[" in generated
        assert "UMS47_regionValid(k)" in generated
        assert not index(generated)["errors"]
print("PASS dynamic-only fields retain reference and offset codecs without a usable placed region manifest")
