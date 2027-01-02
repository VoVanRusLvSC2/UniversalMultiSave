"""An integer recycled by the engine must not authorize getters on an unset flag."""
from pathlib import Path
import re
import quickjs
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.templates import galaxy

forget=galaxy("ForgetControl")
verify_worker(forget)
from tracked_source import tracked_source
tracked=tracked_source()
flags=re.search(r"^int UMSX_UIFlags\([^}]+.*?^}",tracked,re.M|re.S)[0]
vm=quickjs.Context()
vm.eval("""
let c_maxPlayers=5,c_playerTypeUser=1,table=new Map(),reads=0,uxUnknown=0;
function IntToString(n){return String(n);}
function PlayerType(p){return 1;}
function DataTableValueRemove(_,k){table.delete(k);}
function DataTableValueExists(_,k){return table.has(k);}
function DataTableGetInt(_,k){return table.get(k);}
function UMSX_StandardControl(id){return true;}
function DialogControlIsEnabled(id,p){reads++;return false;}
function DialogControlIsVisible(id,p){reads++;return false;}
""" + re.sub(r"^    (?:int|string) ","    let ",
             forget.replace("void UMSL47_ForgetControl(int id)","function UMSL47_ForgetControl(id)")+
             flags.replace("int UMSX_UIFlags(int id,int p)","function UMSX_UIFlags(id,p)"),flags=re.M))
assert vm.eval("""
for(let i=0;i<100;i++){
    for(let id of [1,11]){
        table.set('UMS.fadeEnd.'+id,1);table.set('UMS.xml.'+id,1);
        table.set('UMS.ctor.'+id,2);
        for(let p=1;p<c_maxPlayers;p++){
            let tag=id+'.'+p;
            for(let s of ['E','V','W','H','C','T','Image','Gray','Prop16','Prop64','Prop16777216','Prop33554432'])
                table.set('UMS.ui.'+tag+s,1);
            table.set('UMS.ui.'+tag+'Prop',33554432|16777216|64|16);
            for(let s of ['','E','D','S'])table.set('UMS.fade.'+tag+s,1);
            for(let s of ['','F','P','FullSet'])table.set('UMS.pos.'+tag+s,1);
            table.set('UMS.list.'+tag+'.',3);
        }
    }
    const size=table.size;
    UMSL47_ForgetControl(1);
    UMSL47_ForgetControl(1);
    if(table.size*2!==size)throw Error('wrong scope');
    for(let p=1;p<c_maxPlayers;p++){
        reads=0;
        if(UMSX_UIFlags(1,p)!==15||reads!==0)throw Error('unsafe getter');
        if(UMSX_UIFlags(11,p)!==10||reads!==2)throw Error('other control changed');
    }
    UMSL47_ForgetControl(11);
    if(table.size)throw Error('stale properties');
}
true
""")
print("PASS recycled control IDs drop properties, layout, fade and getter permissions for four players x100")
