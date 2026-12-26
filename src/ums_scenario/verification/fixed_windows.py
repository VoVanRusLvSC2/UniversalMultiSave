"""Preserve the proof of startup window validation in the packed script."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify(words, ends, rows, roots):
    from .live_owners import _join
    records = [row.split("\t") for row in rows if row.startswith("FixedWindow49\t")]
    paths = {r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
             and "\tFixed startup window." in r}
    if not records and not paths:
        return
    if len(records)!=len(paths) or paths!={r[2] for r in records} or not paths<=roots.keys():
        raise ValueError("Incomplete fixed window inventory")
    helper = "UMSF49_FixedSurface"
    # The table instrumentation wraps dynamic keys. UMSX_TableKey returns
    # reserved UMS.* channels unchanged. Require both writes to match one stage.
    source = galaxy("FixedWindow49")
    packed = source.replace("DataTableSetString(true,error,", "DataTableSetString(true,UMSX_TableKey(error),")
    templates = [[t.text for t in tokens(text)] for text in (source, packed)]
    bodies = {}
    for i,word in enumerate(words[:-2]):
        if word not in {"UMS_AutoCheckFields","UMS_AutoRestore",helper} or words[i+1]!="(":
            continue
        brace=ends[i+1]+1
        if words[brace]!="{":
            continue
        if word in bodies:
            raise ValueError("Duplicate fixed window stage "+word)
        bodies[word]=_join(words[brace:ends[brace]])
        if word==helper and words[i-1:ends[brace]+1] not in templates:
            raise ValueError("Changed startup surface checks")
    if helper not in bodies or words.count(helper)!=2*len(paths)+1:
        raise ValueError("Missing startup surface check")
    for _,kind,path,creator,callback,handle,*chain in records:
        key=binding_key(path,"Dialog")
        before=f'if(!{helper}("{key}",0,true)){{returnfalse;}}'
        after=(f'if(!UMSF49_VerifyWindow(k,{path})){{return;}}'
               f'if(!{helper}(k,{path},false)){{return;}}')
        if (kind!="Dialog" or not chain or chain[-1]!="InitMap" or not creator
                or not any(r.startswith(f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventMapInit.") for r in rows)
                or bodies.get("UMS_AutoCheckFields","").count(before)!=1
                or bodies.get("UMS_AutoRestore","").count(after)!=1):
            raise ValueError("Invalid fixed window binding "+path)
