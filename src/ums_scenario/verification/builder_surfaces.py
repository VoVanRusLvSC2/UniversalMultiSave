"""Match saved, validated and restored UI builder slots in packed scripts."""
from ..parser.lexer import tokens
from ..presentation import binding_key, index_table_names
from ..templates import galaxy


def verify(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("BuilderSurface50\t")]
    if not entries:
        if any(t.text=="UMSF50_BuilderSurface" for t in stream):
            raise ValueError("Unreported UI builder surface")
        return
    words = [t.text for t in stream]
    packed = "".join(words)
    for helper in ("WindowGraph49","BuilderSurface50"):
        source = galaxy(helper)
        # Compilation instruments engine destroys and dynamic data table keys.
        variants = (source, source.replace("DialogDestroy(id)", "UMSX_DialogDestroy(id)"),
                    index_table_names(source))
        bodies = {"".join(t.text for t in tokens(v)) for v in variants}
        if sum(packed.count(body) for body in bodies)!=1:
            raise ValueError("Changed builder validation "+helper)
    phases = {}
    for i,word in enumerate(words[:-2]):
        if word in ("UMS_AutoSave","UMS_AutoCheckFields","UMS_AutoRestore","UMS_AutoPrepareFields") and words[i+1]=="(":
            begin = ends[i+1]+1
            if words[begin]=="{":
                if word in phases:
                    raise ValueError("Duplicate UI phase "+word)
                phases[word]="".join(words[begin+1:ends[begin]])
    seen=set()
    if words.count("UMSF50_BuilderSurface")!=2*len(entries)+1:
        raise ValueError("Incomplete UI builder surface inventory")
    for _,kind,field,key in entries:
        if (kind!="Dialog" or key in seen or binding_key(field,kind)!=key or
                f"Partial\tDialog\t{field}\tUI-only builder and live controls" not in rows):
            raise ValueError("Invalid UI builder surface "+field)
        seen.add(key)
        prefix = f'k="{key}";'
        checks = {
            "UMS_AutoSave":prefix+f'UMS_SaveBool(k+"Live",{field}>0);',
            "UMS_AutoCheckFields":f'if(!UMSF50_BuilderSurface("{key}",0,true)){{returnfalse;}}',
            "UMS_AutoPrepareFields":prefix+f'if(UMS_LoadBool(k+"Live")&&{field}<=0){{UMSX_UI{key}();}}',
            "UMS_AutoRestore":prefix+f'if(!UMSF50_BuilderSurface(k,{field},false)){{return;}}',
        }
        for phase,guard in checks.items():
            if phases.get(phase,"").count(guard)!=1:
                raise ValueError(f"Missing UI builder check {field} in {phase}")
