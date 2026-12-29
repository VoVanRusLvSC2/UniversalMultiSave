"""Run generated UserData capture, validation and restore on mutable CUser fields."""
import json
import re
import quickjs

from ums_scenario.compiler.user_fields import selectors, routine, CODECS
from ums_scenario.frontend.recovery_ast import _signatures, verify_worker
from ums_scenario.fields import generate

sample = """
void Spawn() {
    UserDataSetInt("Phase",UserDataInstance("Phase",2),"Count",1,5);
    UserDataSetInt("Phase",name,"Count",1,0);
    UserDataSetFixed("Difficulty",name,"Hit points",i,100.0);
}
"""
rows, review = selectors(sample)
assert len(rows)==2 and not review
assert selectors(sample.replace('"Count"', 'field'))[1]
assert selectors(sample.replace("5);","5); UserDataSetFixed(\"Phase\",name,\"Count\",1,0.0);"))[1]
assert not selectors(sample+"void UserDataSetInt(){}")[0][1:]
code,report=generate(sample,[],[],expanded=True)
assert report.count("UserDataField\t")==2
for kind in ("Int","Fixed"):
    assert code.count(f"UMSD47_{kind}(")==4
sdk=json.loads(_signatures())["core"]
types=[name[11:] for name in sdk if name.startswith("UserDataSet")]
assert len(types)==18
for kind in types:
    codec="Pair" if kind=="User" else CODECS[sdk["UserDataGet"+kind][0]]
    verify_worker(routine(kind,codec))
print("PASS AST UserData capture and preflight, alias rejection and 18 SDK setter families parsed")

vm=quickjs.Context()
vm.eval("""
let rows=0,width=0,live={},bank={},mutable=true,broken=false,swap=false;
const UserDataInstanceCount=()=>rows,UserDataFieldValueCount=()=>width;
const UserDataFieldType=()=>4,UserDataFieldIsModifiable=()=>mutable;
function UserDataInstance(t,i){if(i<1||i>rows)throw Error("row");return (swap?"other":"row")+i;}
const IntToString=String;
function key(t,s,f,j){if(j<1||j>width)throw Error("column");return s+"."+j;}
function UserDataSetInt(t,s,f,j,v){if(!broken)live[key(t,s,f,j)]=v;}
function UserDataGetInt(t,s,f,j){return live[key(t,s,f,j)];}
function UMS_SaveInt(k,v){bank[k]=v;}
function UMS_LoadInt(k){return bank[k]??0;}
const UserDataSetFixed=UserDataSetInt,UserDataGetFixed=UserDataGetInt;
const UMS_SaveReal=UMS_SaveInt,UMS_SaveString=UMS_SaveInt,UMS_LoadReal=UMS_LoadInt,UMS_LoadString=UMS_LoadInt;
""")
for kind,codec in [("Int","Int"),("Fixed","Real")]:
    body=routine(kind,codec)
    body=body.replace("bool UMSD47_","function UMSD47_")
    body=re.sub(r"\b(?:int|string) (?=\w+[,)])","",body)
    vm.eval(re.sub(r"(?m)^    (?:int|string) ","    let ",body))
    vm.eval(f"globalThis.run=(mode)=>UMSD47_{kind}('k','x','y',mode);")
    vm.eval("""
    for(const dims of [[15,1],[6,7],[6,2]]){
      [rows,width]=dims;
      live={};bank={};
      for(let i=1;i<=rows;i++)for(let j=1;j<=width;j++)live["row"+i+"."+j]=i===1?0:i*10+j;
      const original=JSON.stringify(live);
      if(!run(0))throw Error("capture");
      for(let pass=0;pass<100;pass++){
        for(const k in live)live[k]+=5;
        if(!run(1)||!run(2)||JSON.stringify(live)!==original)throw Error("restore");
      }
      width++;if(run(1))throw Error("wrong size");width--;
      swap=true;if(run(1))throw Error("wrong identity");swap=false;
      mutable=false;if(run(1))throw Error("read only");mutable=true;
      broken=true;live["row1.1"]=100;if(run(2))throw Error("readback");broken=false;
    }
    """)
print("PASS generated integer and fixed UserData x600, zero, arrays, drift, instance order and rejected writes")

from tempfile import TemporaryDirectory
from pathlib import Path
with TemporaryDirectory() as work:
    root=Path(work)/"Base.SC2Data/GameData"
    root.mkdir(parents=True)
    (root/"UserData.xml").write_text("""
    <Catalog><CUser id="Rules">
      <Fields Id="Score" Type="Int"><Flags index="Modifiable" value="1"/></Fields>
      <Fields><Id value="Delay"/><Type value="Fixed"/><Flags index="Modifiable" value="1"/></Fields>
      <Fields Id="Name" Type="Text"/>
    </CUser></Catalog>""")
    reset, notices=selectors("void Reset(){UserDataResetAll();}",Path(work))
    assert notices and len(reset)==2
    dynamic, notices=selectors("void Apply(){UserDataSetInt(t,i,f,1,7);}",Path(work))
    assert dynamic==[('"Rules"','"Score"','Int','Int')] and notices
    bad, notices=selectors('void Apply(){UserDataSetInt("Rules",i,"Delay",1,7);}',Path(work))
    assert not bad and notices
print("PASS local CUser XML types, dynamic selectors, immutable exclusions, resets and type conflict")

import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_capture_routes
from ums_scenario.parser.lexer import tokens, pairs
def check(src):
    stream=list(tokens(src))
    return verify_capture_routes(stream,pairs(stream),report.splitlines())
assert check(code)["userDataFields"]==2
for dirty in [code.replace('"UD47.0."', '"UD47.1."',1),code.replace('"Count",2)', '"Count",0)'),
              code.replace('UMSD47_Int("UD47.', 'Other("UD47.',1)]:
    try:
        check(dirty)
    except ValueError:
        continue
    raise AssertionError("accepted corrupt UserData binding")
print("PASS every reported UserData cell family has the same typed key in three packed phases")

with TemporaryDirectory() as work:
    folder = Path(work) / "Base.SC2Data" / "GameData"
    folder.mkdir(parents=True)
    (folder / "User.xml").write_text(
        '<Catalog><CUser\n id="Mode"><Fields Id="Level" Type="Int">'
        '<Flags index="Modifiable" value="1"/></Fields></CUser></Catalog>', encoding="utf-8"
    )
    fields, review = selectors("void Reset(){UserDataResetAll();}", Path(work))
    assert fields == [('"Mode"', '"Level"', 'Int', 'Int')], (fields, review)
    (folder / "Bad.xml").write_text("<CUser", encoding="utf-8")
    fields, review = selectors("void Reset(){UserDataResetAll();}", Path(work))
    assert len(fields)==1 and any("Cannot parse local CUser" in line for line in review)
print("PASS multiline CUser declarations and separate diagnostics for malformed sources")
