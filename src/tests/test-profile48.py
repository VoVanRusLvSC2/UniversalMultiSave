"""Only reopen an unambiguous per-player profile after a resumed sleep."""
from ums_scenario.waits import wait_worker

body = """
    // Variable Declarations
    int seat;
    // Variable Initialization
    seat=2;
    // Actions
    if (!runActions) {return true;}
    BankLoad("player", seat);
    Wait(0.0, c_timeGame);
    if ((BankValueGetAsInt(BankLastCreated(), "slots", "taken") == 1)) {
        Award();
    }
    return true;
"""


def worker(text):
    source = "trigger gt_shop; bool gt_shop_Func(bool testConds,bool runActions) {" + text + "}"
    return wait_worker("gt_shop", text, 7, source)[0]


out = worker(body)
reopen = 'if (uwPc==1) { BankLoad("player",seat); }'
assert out.count(reopen) == 1 and out.count("BankLoad(") == 2
assert out.index("seat=uwData") < out.index("UMSW_Sleep") < out.index(reopen) < out.index("seat=2")
assert out.count("Award();") == 1
for change, replacement in [
    ('"player"', 'ProfileName()'),
    (', seat);', ', CurrentSeat());'),
    ('Wait(', 'Other();\n    Wait('),
    ('if ((', 'Other();\n    if (('),
    ('BankValueGetAsInt', 'CustomRead'),
    ('BankLastCreated()', 'OtherProfile()'),
    ('"slots"', 'DynamicSection()'),
    (' == 1', ' == ChangeProfile()'),
]:
    assert "if (uwPc==1) { BankLoad(" not in worker(body.replace(change, replacement)), change
print("PASS resume profile after sleep with saved player, excluding ambiguous and side-effecting calls")

import re
import quickjs

# Run the emitted worker with an unrelated bank left open by the loader.
script = re.sub(r"\b(?:bool|int|fixed) ", "var ", out).replace("var UMSW_Run7(", "function UMSW_Run7(")
vm = quickjs.Context()
vm.eval("""
let opened, awards, loads, alive, target;
let uwStep=[0,1], uwDeadline=[0,0], uwDataint1=[0,0];
function UMS_IsLoading(){return false;}
function UMSX_Held(){return false;}
function UMSW_Claim(){return 1;}
function GameGetMissionTime(){return 10;}
function UMSW_Sleep(){return alive;}
function BankLoad(key,seat){loads++; opened=key+seat;}
function BankLastCreated(){return opened;}
function BankValueGetAsInt(bank){return +(bank===target);}
function Award(){awards++;}
""" + script)
vm.eval("""
for(let i=0;i<100;i++){
    let seat=1+i%3;
    uwDataint1[1]=seat;
    opened="other";
    target=i%2 ? "player"+seat : "other";
    awards=loads=0;
    alive=i%5!==0;
    UMSW_Run7();
    if(loads!==+alive || awards!==(alive ? i%2 : 0)) throw Error("profile "+i);
}
""")
print("PASS 100 profile resumptions including a foreign bank and expired generations")
