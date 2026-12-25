"""Exercise an emitted window preset and the mod's key/relative-position journal offline."""
from pathlib import Path
import json
import re
import sys
import quickjs

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from ums_scenario.presentation import binding_key


def function(source, name):
    head = re.search(r"(?m)^(?:void|string|bool) "+name+r"\(([^)]*)\)\s*\{", source)
    if not head:
        raise ValueError("Missing constructor or runtime function "+name)
    from ums_scenario.parser.lexer import tokens
    depth = 1
    for tok in tokens(source[head.end():]):
        if tok.text=="{":
            depth+=1
        if tok.text=="}":
            depth-=1
            if depth==0:
                body=source[head.end():head.end()+tok.start]
                args=",".join(a.split()[-1] for a in head[1].split(",") if a.strip())
                return ("function "+name+"("+args+"){"
                        + re.sub(r"(?m)^(\s*)(?:int|string|bool|playergroup) ",r"\1let ",body)+"}")
    raise ValueError("Unclosed function "+name)


def exercise(source, row, runtime, cycles=100):
    _, parent, _, children, refs = row.split("\t")
    fields = children.split(",")
    links = [] if refs=="-" else [e.split(">") for e in refs.split(",")]
    keys = [binding_key(field, "Control") for field in fields]
    if len(set(a for a,_ in links))!=len(links):
        raise ValueError("This simulation requires a unique starting link per source")
    for path in [parent, *fields]:
        if not re.fullmatch(r"[a-zA-Z_]\w*(?:\.[a-zA-Z_]\w*)*",path):
            raise ValueError("Not a scalar or record member")
    ui = function(source,"UMSX_UI"+binding_key(parent, "Dialog"))
    replay = [function(source,"UMSX_Child"+key) for key in keys]
    runtime_names = ["UMSX_Key","UMSX_LayoutParent","UMSX_Position","UMSX_LayoutKey","UMSX_Layout","UMSX_BeginLayout",
                     "UMSX_EndLayout","UMSX_DeferLayout","UMSX_DrainLayout",
                     "UMSX_DialogControlSetPosition","UMSX_DialogControlSetPositionRelative"]
    ctx=quickjs.Context()
    ctx.set_memory_limit(32*1024*1024)
    ctx.set_time_limit(3)
    ctx.eval("""
let db={}, bank={}, coords={}, nextId=0, win=0, id=0, uxUnknown=0, uxSkipped=0;
let uxLayoutCount=0, uxLayoutNames=[], uxLayoutIds=[], uxLayoutPlayers=[], uxLayoutPending=false;
const c_maxPlayers=4, c_playerTypeUser=1, c_playerStatusActive=1;
function must(v){if(!v)throw Error('preset layout mismatch');}
function DataTableValueExists(_,k){return k in db;}
function DataTableValueRemove(_,k){delete db[k];}
function write(_,k,v){must(k!=='UMS.VerifyError');db[k]=v;}
const DataTableSetInt=write, DataTableSetString=write;
const DataTableGetInt=(_,k)=>db[k]??0, DataTableGetString=(_,k)=>db[k]??"";
const PlayerGroupSingle=p=>p, PlayerGroupAll=()=>-1, PlayerType=p=>1, PlayerStatus=p=>1;
const PlayerGroupHasPlayer=(g,p)=>g===-1||g===p;
const UMS_LoadInt=k=>bank[k]??0, UMS_LoadString=k=>bank[k]??"", UMS_SaveString=(k,v)=>bank[k]=v;
const IntToString=String,StringToInt=Number,StringWord=(s,n)=>s.split(" ")[n-1];
function DialogCreate(){return win=++nextId;}
function DialogLastCreated(){return win;}
function make(owner){must(owner===win);return id=++nextId;}
function DialogControlLastCreated(){return id;}
function DialogControlSetPositionRelative(c,p,a,b,r,x,y){must(c>0 && b>0 && b!==c);coords[c+"."+p]=[b,a,r,x,y];}
function nop(){}
function DialogControlSetPosition(){throw Error("Lost relative link");}
const StringExternal=x=>x, StringToText=x=>x, Color=nop, ColorWithAlpha=nop;
""")
    # Only mock the declared UI calls. Unknown calls abort the simulation.
    root=set()
    for path in [parent,*fields]:
        parts=path.split(".")
        for i in range(1,max(2,len(parts))):
            dest=".".join(parts[:i])
            if dest not in root:
                ctx.eval(("let " if i==1 else "")+dest+"={};")
                root.add(dest)
    code="\n".join([ui,*replay])
    for name in set(re.findall(r"\bc_\w+",code)):
        ctx.eval("const "+name+"=1;")
    for name in set(re.findall(r"\b(?:UMSX_)?(?:libNtve_gf_(?:CreateDialogItem(?:Label|Button|Image|CheckBox)|SetDialogItemRenderPriority)|DialogSet(?:Fullscreen|ImageVisible|Visible|Size|Position|Enabled|RenderPriority))(?=\()",code)):
        ctx.eval("const "+name+"="+("make" if "CreateDialogItem" in name else "nop")+";")
    ctx.eval(code+"\n"+"\n".join(function(runtime,n) for n in runtime_names))
    ctx.eval("function build(){UMSX_UI"+binding_key(parent,"Dialog")+"();"+
             "".join("UMSX_Child"+key+"();" for key in keys)+
             "must("+parent+"===win);return ["+",".join(fields)+"];}")
    ctx.set("cycles",cycles)
    ctx.eval("const keys="+json.dumps(keys)+",edges="+json.dumps(
        [(fields.index(a),fields.index(b)) for a,b in links])+""";
function register(ids){ids.forEach((v,i)=>UMSX_Key(keys[i],0,v));}
for(let n=0;n<cycles;n++){
    db={};bank={};coords={};
    const old=build();
    register(old);
    for(let p=1;p<=3;p++)for(const [a,b] of edges){
        UMSX_DialogControlSetPositionRelative(old[a],p,4,old[b],2,n+p,-n);
        UMSX_Layout(keys[a]+"u"+p,old[a],p,true);
        must(bank[keys[a]+"u"+p+"rel"]===keys[b]);
    }
    if(n%2===0)db={};
    const current=build();
    must(new Set(current).size===keys.length);
    UMSX_BeginLayout();
    for(let p=1;p<=3;p++)for(const [a,b] of edges)
        UMSX_DeferLayout(keys[a]+"u"+p,current[a],p);
    register(current);
    UMSX_EndLayout();
    for(let p=1;p<=3;p++)for(const [a,b] of edges){
        must(JSON.stringify(coords[current[a]+"."+p])===JSON.stringify([current[b],4,2,n+p,-n]));
        must(!("UMS.id."+old[b] in db));
    }
    must(!uxSkipped && !uxUnknown && uxLayoutCount===0);
}
""")
    return len(fields), len(links)*cycles*3


if __name__=="__main__":
    import mpyq
    archive=mpyq.MPQArchive(sys.argv[1])
    script=archive.read_file("MapScript.galaxy").decode("utf-8-sig")
    from tracked_source import tracked_source
    runtime=tracked_source()
    presets=[row for row in Path(sys.argv[2]).read_text("utf-8-sig").splitlines() if row.startswith("WindowPreset\t")]
    if not presets:
        raise ValueError("No window presets in report")
    for row in presets:
        print(row.split("\t")[1],exercise(script,row,runtime))
