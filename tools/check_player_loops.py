"""Replay packed, AST-certified player image builders at every yield with mock natives."""
import argparse
from functools import lru_cache
import json
from pathlib import Path
import sys

import mpyq
import quickjs

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key
from check_player_images import verify_player_images


@lru_cache(maxsize=8)
def syntax(text):
    # Key by contents so mutation tests always see their modified source.
    stream=list(tokens(text))
    return stream,pairs(stream)


def native_body(path, name):
    """Translate a named Galaxy routine while retaining calls and branch structure."""
    text=path.read_text(encoding="utf-8-sig")
    stream,ends=syntax(text)
    for i, t in enumerate(stream[:-2]):
        if not i or t.text!=name or stream[i-1].text not in {"void","bool","int","fixed"} or stream[i+1].text!="(":
            continue
        brace=ends[i+1]+1
        if stream[brace].text!="{":
            continue
        start=stream[brace].start
        body=text[start:stream[ends[brace]].end]
        for local in reversed(stream[brace:ends[brace]]):
            if local.text in {"int","string","bool","fixed","playergroup"}:
                body=body[:local.start-start]+"let"+body[local.end-start:]
        return body
    raise ValueError(f"Missing native test implementation for {name}")


def exercise(source, rows):
    entries=[l.split("\t")[1:] for l in rows if l.startswith("PlayerImage\t")]
    if not entries:
        raise ValueError("No player images in this report")
    stream=list(tokens(source))
    end=pairs(stream)
    verify_player_images(stream,end,rows)
    defs={}
    for i,t in enumerate(stream[:-3]):
        if t.text in {"void","bool"} and stream[i+2].text=="(":
            brace=end[i+2]+1
            if stream[brace].text=="{":
                defs[stream[i+1].text]=(brace,end[brace])

    def loop(fn,key):
        a,b=defs[fn]
        matches=[i for i in range(a,b) if stream[i].text=='"'+key+'"']
        if len(matches)!=1:
            raise ValueError(f"{fn} expected a single key {key}")
        i=matches[0]
        if stream[i-3].text!="{" or stream[i-4].text!=")":
            raise ValueError("Missing indexed transfer")
        start=end[i-4]-1
        if stream[start].text!="while":
            raise ValueError("Missing while")
        return "i0=0;\n"+source[stream[start].start:stream[end[i-3]].end]

    def worker(fn):
        a,b=defs[fn]
        pieces=[]
        cursor=stream[a].start
        for t in stream[a:b+1]:
            if t.text in {"fixed","playergroup","int","bool","string"}:
                pieces.extend((source[cursor:t.start],"var"))
                cursor=t.end
        return "".join(pieces)+source[cursor:stream[b].end]

    fields=worker("UMSW_Fields")
    validator=worker("UMSF48_PlayerFrames")
    roster=worker("UMSF48_PlayerImageRoster")
    if "UMSF48_PlayerFrames()" not in worker("UMS_AutoCheckFields"):
        raise ValueError("Missing player frame preflight")
    harness=Path(__file__).with_name("player_loop_probe.js").read_text(encoding="utf-8")
    # Load the same window codec as the mod. Keep its locals and calls,
    # replacing only the Galaxy function signature and declaration types.
    base=Path(__file__).resolve().parents[1]
    mod=base/"src/mod"
    harness+="\n"+Path(__file__).with_name("player_panel_probe.js").read_text(encoding="utf-8")
    for path,sig in (("Presentation.galaxy","ums_panelIO(id,key,save)"),
                     ("Interface.galaxy","ums_overlaySeat(i,p,visible)"),
                     ("Interface.galaxy","ums_layerDialog(i,p,pg,hide)"),
                     ("tracked/DialogControls.galaxy","UMSX_WindowVisibility(id,slot,p,save,visible)")):
        harness+="\nfunction "+sig+native_body(mod/path,sig.split("(")[0])
    harness+="\n"+Path(__file__).with_name("player_control_probe.js").read_text(encoding="utf-8")
    codecs={
        "Banks":["UMSX_Control(key,id,save)"],
        "TechnologyAndScenes":["UMSX_State(k,id,p,pg,save)","UMSX_Appearance(k,id,p,pg,save)"],
        "Registry":["UMSX_FadeValue(k)","UMSX_Fade(control,audience,delay,value)",
                    "UMSX_FadeIO(key,k,control,pg,save)"],
        "ControlProperties":["UMSX_Properties(key,m,id,p,pg,save)","UMSX_Mismatch(key,p,prop,expected,actual)",
            "UMSX_UIFlags(id,p)","UMSX_ApplyFlags(key,id,p,flags)","UMSX_SeatFlags(key,id,save)",
            "UMSX_FadePayload(key,running)","UMSX_ControlPayload(key)"],
    }
    for module, signatures in codecs.items():
        for sig in signatures:
            harness+="\nfunction "+sig+native_body(mod/"tracked"/(module+".galaxy"),sig.split("(")[0])
    for sig in ("UMSX_CheckStartupChild47(key,id,expected)","UMSX_CheckStartupImage47(key,id)"):
        harness+="\nfunction "+sig+worker(sig.split("(")[0])
    if "UMSW_Track" in defs:
        if "UMSW_ResetButtons();" not in worker("UMS_AutoRefresh"):
            raise ValueError("Missing refresh of tracked control IDs")
        harness+="\nfunction UMSW_Track(key,id)"+worker("UMSW_Track")
    totals={"families":0,"checkpoints":0,"resumes":0}
    for panel,image,name,seat,width in entries:
        if int(width)<4:
            raise ValueError("Three active test slots required")
        p=panel.split("[")[0]
        q=image.split("[")[0]
        key=binding_key(panel,"Dialog")
        code=worker(name)
        stage=worker(name.replace("UMSW_Run","UMSW_StageUI"))
        used=list(tokens(code))
        close=pairs(used)
        trigger=next(used[close[i+1]-1].text for i,t in enumerate(used) if t.text=="UMSW_Park")
        groups={t.text for i,t in enumerate(used) if t.kind=="name" and i+3<len(used)
                and used[i+1].text=="[" and used[i+2].text==seat and t.text not in {p,q}}
        recipients=sorted(groups)
        group_io=[]
        for phase in ("Save","Restore"):
            snippets="".join(loop("UMS_Auto"+phase,binding_key(g+"[i0]","playergroup")) for g in recipients)
            group_io.append("function group"+phase+"(){let i0,k,p,mask;"+snippets+"}")
        ctx=quickjs.Context()
        ctx.set("windowKey",key)
        ctx.set("imageKey",binding_key(image,"Control"))
        ctx.set_time_limit(3)
        ctx.set_memory_limit(32*1024*1024)
        script="\n".join([harness,f"const {p}=windows, {q}=images, {trigger}=1;",
            *(f"const {g}=audience;" for g in sorted(groups)),
            *group_io,"function UMSF48_PlayerPanel(slot,modal,id,verify)"+worker("UMSF48_PlayerPanel"),
            "function readback(){let i0,k;"+loop("UMS_AutoRestore",key)+"}",
            "function UMSF48_PlayerImageRoster(key,present)"+roster,
            "function preflight(){let i0,k;"+loop("UMS_AutoCheckFields",key+"_")+"return frames();}",
            "function frames()"+validator,"function fields(i,key,save)"+fields,
            "function run()"+code, "function rebind(i,step)"+stage,
            "function refresh(){let i0,k;"+loop("UMS_AutoRefresh",key)+loop("UMS_AutoRefresh",binding_key(image,"Control"))+"}",
            "function save(){let i0,k;"+loop("UMS_AutoSave",key)+loop("UMS_AutoSave",binding_key(image,"Control"))+"}",
            "function restore(){let i0,k;"+loop("UMS_AutoPrepareFields",key)+"}",
            f"probe({int(width)},{int(name.removeprefix('UMSW_Run'))})"])
        try:
            count=ctx.eval(script)
        except quickjs.JSException as exc:
            raise ValueError(f"Worker {name} failed: {exc}") from exc
        totals["families"]+=1
        totals["checkpoints"]+=count
        totals["resumes"]+=count*4
    return totals


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive")
    parser.add_argument("report",type=Path)
    args=parser.parse_args()
    galaxy=mpyq.MPQArchive(args.archive).read_file("MapScript.galaxy").decode("utf-8-sig")
    print(json.dumps(exercise(galaxy,args.report.read_text(encoding="utf-8-sig").splitlines())))
