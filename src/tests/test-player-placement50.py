"""Check a delayed image before and after the first absolute placement."""
from pathlib import Path
import quickjs
import re
from ums_scenario.compiler.player_images import placement
from ums_scenario.presentation import binding_key

# Reuse the two-wait AST fixture and its frame builder.
from runpy import run_path
fixture = run_path(str(Path(__file__).with_name("test-player-images48.py")))
build = fixture["build"]
source = fixture["source"].replace("group = PlayerGroupActive();", "Wait(0.6,c_timeGame); group = PlayerGroupActive();")
source = source.replace("DialogSetImageVisible(", """Wait(0.0,c_timeGame);
        DialogControlSetPosition(gv_badges[seat],PlayerGroupAll(),c_anchorTopLeft,17,214);
        DialogSetImageVisible(""")
code, report = build(source)
key = binding_key("gv_badges[i0]","Control")
fn = "UMSF50_PlayerPlacement"+key
assert "PlayerImageWrites" in report and "DialogControlSetPosition" in report
assert code.count(fn)==3
worker=fixture["wait_worker"]("gt_open",source.split("runActions){")[1].split("\n}")[0],
                              1,source,staging={},staged_bindings={})[0]
packed=fixture["route_observers"](worker+"\n"+code)
def audit(body, rows):
    stream=list(fixture["tokens"](body))
    return fixture["verify_player_images"](stream,fixture["token_pairs"](stream),rows.splitlines())

assert audit(packed,report)==1
for changed, rows in ((packed.replace(fn+"(true)",fn+"(false)"),report),
                      (packed.replace("DialogControlGetOffsetY(id,q)","0"),report),
                      (packed,report.replace("DialogControlSetPosition","Missing"))):
    try:
        audit(changed,rows)
    except ValueError:
        continue
    raise AssertionError("Lost position proof")
for bad in (source.replace("c_anchorTopLeft","Random()"),
            source.replace("17,214","17,Compute()"),
            source.replace("DialogControlSetPosition(","DialogControlSetPositionRelative("),
            "int c_anchorTopLeft;"+source):
    assert "PlayerImage\t" not in build(bad)[1]

body = placement("gv_badges[i0]",13)
body = re.sub(r"\b(int|string|bool) ","let ",body).replace("let "+fn+"(let verify)", "function check(verify)")
vm=quickjs.Context()
vm.set("key",key)
vm.eval("""
let c_maxPlayers=4,c_playerTypeUser=1,c_playerStatusActive=1,c_triggerControlTypeImage=2;
let gv_badges=[], bank={}, live={}, errorCode;
const IntToString=String,StringToInt=Number,StringWord=(s,n)=>s.split(" ")[n-1]||"";
const UMS_LoadInt=k=>bank[k]||0,UMS_LoadString=k=>bank[k]||"";
const UMS_GetMappedPlayer=p=>3-p,PlayerType=()=>1,PlayerStatus=()=>1;
const DialogControlGetType=id=>2,DialogControlGetRelativeControl=()=>0,DialogControlIsFullDialog=()=>false;
const DialogControlGetAnchor=(id,p)=>live[id][p][0],DialogControlGetOffsetX=(id,p)=>live[id][p][1];
const DialogControlGetOffsetY=(id,p)=>live[id][p][2];
function DataTableSetString(_,e,s){errorCode=e}
function expect(x){if(!x)throw Error("bad placement "+errorCode)}
"""+body+"""
for(let n=0;n<100;n++){
 let k=key+"_1", id=n+1;
 bank[k+"Seats48"]=7;
 bank[k+"u1full"]=bank[k+"u2full"]=1;
 bank[k+"u1pos"]=n%2?"0 0 17 214":"4 0 0 0";
 bank[k+"u2pos"]="1 0 -7 0";
 expect(check(false));
 gv_badges[1]=id;
 live[id]={1:[1,-7,0],2:n%2?[0,17,214]:[4,0,0]};
 expect(check(true));live[id][2][2]++;
 expect(!check(true)&&errorCode==="UMS.VerifyError");
 for(let bad of ["","0 1 17 214","9 0 0 0","4 0 1 X","1 0 3 4 extra"]){
  bank[k+"u1pos"]=bad;expect(!check(false)&&errorCode==="UMS.Block");
 }
}
""")
print("PASS delayed native player images, default anchor, swapped seats, corrupt placement x100")
