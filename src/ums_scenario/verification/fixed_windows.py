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
    cells={}
    for item in rows:
        if not item.startswith("FixedCell49\t"):
            continue
        _,role,name,slot,width=item.split("\t")
        if (role!="Dialog" or name not in paths or name in cells or not name.endswith("[i0]") or
                not slot.isdecimal() or not width.isdecimal() or int(slot)>=int(width)):
            raise ValueError("Invalid startup grid cell "+name)
        cells[name]=(slot,width)
    helper = "UMSF49_FixedSurface"
    indexed = "UMSF49_FixedCell"
    # The table instrumentation wraps dynamic keys. UMSX_TableKey returns
    # reserved UMS.* channels unchanged. Require both writes to match one stage.
    source = galaxy("FixedWindow49")
    packed = source.replace("DataTableSetString(true,error,", "DataTableSetString(true,UMSX_TableKey(error),")
    templates = [[t.text for t in tokens(text)] for text in (source, packed)]
    bodies = {}
    for i,word in enumerate(words[:-2]):
        if word not in {"UMS_AutoCheckFields","UMS_AutoRestore",helper,indexed} or words[i+1]!="(":
            continue
        brace=ends[i+1]+1
        if words[brace]!="{":
            continue
        if word in bodies:
            raise ValueError("Duplicate fixed window stage "+word)
        bodies[word]=_join(words[brace:ends[brace]])
        if word==helper and words[i-1:ends[brace]+1] not in templates:
            raise ValueError("Changed startup surface checks")
        if word==indexed and words[i-1:ends[brace]+1]!=[t.text for t in tokens(galaxy("FixedCell49"))]:
            raise ValueError("Changed fixed cell checks")
    expected_calls=2*(len(paths)-len(cells))+1+int(bool(cells))
    if any(row.startswith("ArtHistory49\t") for row in rows):
        expected_calls+=2
    if cells:
        if (indexed not in bodies or
                words.count(indexed)!=2*len(cells)+1 or "inti0;" not in bodies.get("UMS_AutoCheckFields","")):
            raise ValueError("Incomplete fixed cell checks")
    elif indexed in bodies:
        raise ValueError("Unreported fixed cell guard")
    if helper not in bodies or words.count(helper)!=expected_calls:
        raise ValueError("Missing startup surface check")
    for _,kind,path,creator,callback,handle,*chain in records:
        key=binding_key(path,"Dialog")
        before=f'if(!{helper}("{key}",0,true)){{returnfalse;}}'
        after=(f'if(!UMSF49_VerifyWindow(k,{path})){{return;}}'
               f'if(!{helper}(k,{path},false)){{return;}}')
        if path in cells:
            slot,width=cells[path]
            before=(f'i0=0;while(i0<{width}){{if(!{indexed}("{key}_"+IntToString(i0),'
                    f'{path},i0=={slot},true)){{returnfalse;}}i0+=1;}}')
            after=(f'if(!UMSF49_VerifyWindow(k,{path})){{return;}}'
                   f'if(!{indexed}(k,{path},i0=={slot},false)){{return;}}')
        if (kind!="Dialog" or not chain or chain[-1]!="InitMap" or not creator
                or not any(r.startswith(f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventMapInit.") for r in rows)
                or bodies.get("UMS_AutoCheckFields","").count(before)!=1
                or bodies.get("UMS_AutoRestore","").count(after)!=1):
            raise ValueError("Invalid fixed window binding "+path)
