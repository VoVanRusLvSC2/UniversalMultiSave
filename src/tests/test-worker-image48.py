"""Exercise the emitted worker image transitions, including recycled IDs."""
import quickjs
from ums_scenario.analysis.ui_factory import worker_transfer

vm=quickjs.Context()
recipe=("panel","createImage()")
vm.eval("""
let panel=5, owner=5, kind=3, c_triggerControlTypeImage=3, c_invalidDialogControlId=0;
let image=9, k='sample', trace='', live=true, nextID=12;
function DataTableSetString(_,key,msg){trace+=key;}
function DialogControlGetDialog(id){if(id<=0)throw Error('invalid getter');return owner;}
function DialogControlGetType(id){if(id<=0)throw Error('invalid getter');return kind;}
function UMS_LoadBool(key){return live;}
function UMSL47_ForgetControl(id){trace+='forget';}
function DialogControlDestroy(id){trace+='destroy';}
function UMSX_Control(key,id,save){trace+=save?'save':'apply';}
function createImage(){trace+='create';return nextID;}
function save(){ """+worker_transfer("image",recipe,"UMSX_Control(k,image,true);")+""" }
function prepare(){ """+worker_transfer("image",recipe)+""" }
""")
def run(body,expected):
    result=vm.eval("trace='';"+body+";trace+'#'+image")
    assert result==expected,(body,result)
for change in ["owner=7","kind=1","panel=0"]:
    run("owner=panel=5;kind=3;"+change+";save()", "UMS.Block#9")
    for live in ("true","false"):
        run("live="+live+";prepare()", "UMS.VerifyError#9")
run("owner=panel=5;kind=3;save()", "save#9")
run("prepare()", "forgetdestroy#0")
run("prepare()", "#0")
run("live=true;nextID=0;prepare()", "createUMS.VerifyError#0")
run("panel=0;prepare()", "UMS.VerifyError#0")
run("panel=5;nextID=12;owner=7;prepare()", "createUMS.VerifyError#12")
run("owner=5;image=0;prepare()", "createapply#12")
run("prepare()", "apply#12")
print("PASS worker images reject foreign IDs and failed creation before transfer or retirement")
