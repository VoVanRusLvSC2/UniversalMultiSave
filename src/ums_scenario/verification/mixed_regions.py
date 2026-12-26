"""Bind each mixed geometry codec to its bank key and the map's region IDs."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify(stream, ends, rows, manifest=None):
    entries = [row.split("\t") for row in rows if row.startswith("MixedRect49\t")]
    present = {t.text for t in stream if t.text.startswith("UMSF49_MixedAllowed")}
    if not present and not entries:
        return
    phases = {}
    words = [t.text for t in stream]
    for i, name in enumerate(words[:-2]):
        if name not in ("UMS_AutoSave", "UMS_AutoRestore", "UMS_AutoCheckFields") or words[i+1]!="(":
            continue
        brace = ends[i+1]+1
        if words[brace]=="{":
            if name in phases:
                raise ValueError("Duplicate mixed region phase "+name)
            phases[name]="".join(words[brace:ends[brace]])
    packed="".join(words)
    for _,kind,path,encoded,*effects in entries:
        key=binding_key(path,"region")
        helper="UMSF49_MixedAllowed"+key
        ids=[int(n) for n in encoded.split(",")]
        if (kind!="region" or helper not in present or ids!=sorted(set(ids))
                or not ids or min(ids)<=0 or (manifest is not None and not set(ids)<=set(manifest))):
            raise ValueError("Invalid mixed region inventory "+path)
        present.remove(helper)
        status="Partial" if effects else "Supported"
        if not any(row.startswith(f"{status}\tregion\t{path}\tPlaced ID or constructed rectangle") for row in rows):
            raise ValueError("Missing mixed region coverage "+path)
        recipe=galaxy("MixedRect49").replace("@key",key).replace("@ids"," || ".join(f"code=={n+2}" for n in ids))
        if packed.count("".join(t.text for t in tokens(recipe)))!=1:
            raise ValueError("Modified mixed region codec "+path)
        invocations={
            "UMS_AutoSave":f"UMSF49_MixedSave{key}(k,{path});",
            "UMS_AutoRestore":f"{path}=UMSF49_MixedLoad{key}(k,{path});",
            "UMS_AutoCheckFields":f'if(!UMSF49_MixedValid{key}(k)){{DataTableSetString(true,"UMS.Block","Invalid region reference "+k);returnfalse;}}',
        }
        for name,action in invocations.items():
            if phases.get(name,"").count(f'k="{key}";'+action)!=1:
                raise ValueError("Mixed region binding mismatch "+path+" in "+name)
    if present:
        raise ValueError("Unreported mixed region helper")
