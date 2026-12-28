"""Bind each mixed geometry codec to its bank key and the map's region IDs."""
from .packed_tokens import matching_names
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..compiler.rectangle_sites import render


def verify(stream, ends, rows, manifest=None):
    witnesses = {}
    for line in rows:
        if line.startswith("RectangleWitness50\t"):
            _,field,count,missing = line.split("\t")
            absent = set(map(int,missing.split(",")))
            if (field in witnesses or int(count)<1 or min(absent)<1 or
                    (manifest is not None and absent.intersection(manifest))):
                raise ValueError("Invalid rectangle witness "+field)
            witnesses[field] = int(count)
    entries = [row.split("\t") for row in rows if row.startswith("MixedRect49\t")]
    present = matching_names(stream, "UMSF49_MixedAllowed")
    if not present and not entries and not witnesses:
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
        count=witnesses.pop(path,0)
        if bool(count)!=("UnlistedOrigin" in effects):
            raise ValueError("Missing rectangle witness "+path)
        if count:
            helper="UMSF50_RecordRect"+key
            actual=0
            for i,name in enumerate(words):
                if name!=helper or i<2 or words[i-2:i]!=[path,"="]:
                    continue
                if (words[i+1:i+2]!=["("] or words[i+2] not in ("RegionRect","UMSR47_RegionRect")
                        or words[i+3]!="(" or ends[i+3]+1!=ends[i+1] or words[ends[i+1]+1]!=";"):
                    raise ValueError("Changed rectangle witness "+path)
                actual+=1
            if count!=actual or words.count(helper)!=count+3:
                raise ValueError("Rectangle witness count mismatch "+path)
        recipe=render(key,ids,bool(count))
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
    if present or witnesses:
        raise ValueError("Unreported mixed region helper")
