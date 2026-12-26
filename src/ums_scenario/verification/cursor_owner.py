"""Cross-check each bank witness against its exact array cell and live parent."""
from collections import Counter

from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify(words, ends, rows, guarded):
    from .live_owners import _join, _verify_key
    records=[r.split("\t") for r in rows if r.startswith("CursorOwner49\t")]
    built={r[2] for line in rows if line.startswith("BuilderControl49\t")
           if (r:=line.split("\t"))[5]=="Raw48"}
    decorated={r.split("\t")[2] for r in rows if r.startswith("Decoration49\t")}
    built.update(r.split("\t")[2] for r in rows if r.startswith("CursorStartup49\t")
                 and r.split("\t")[2] in decorated)
    expected={child:parent for child,parent in guarded.items() if child in built}
    if (len(records)!=len(expected) or
            any(len(r)!=4 or r[1]!="Control" for r in records) or
            {r[2]:r[3] for r in records}!=expected):
        raise ValueError("Incomplete dialog cursor ownership")
    if not expected:
        return
    helper="UMSF49_CursorOwner"
    template=[t.text for t in tokens(galaxy("CursorOwner49"))]
    sites=[i for i,w in enumerate(words) if w==helper]
    if (len(sites)!=1+3*len(records) or
            sum(words[i-1:i-1+len(template)]==template for i in sites)!=1):
        raise ValueError("Changed cursor evidence transfer")
    phases={"UMS_AutoSave":0,"UMS_AutoCheckFields":1,"UMSX_Prepare":2}
    bindings={'"'+binding_key(c,"Control")+'"':c for c in expected}
    seen=Counter()
    for pos,name in enumerate(words[:-2]):
        if name not in phases or words[pos+1]!="(":
            continue
        brace=ends[pos+1]+1
        if words[brace]!="{":
            continue
        phase=phases[name]
        key=None
        for i in range(brace+1,ends[brace]):
            if words[i].startswith('"A') and words[i-1]=="=":
                key=i
            if words[i]!=helper:
                continue
            if key is None or words[key] not in bindings:
                raise ValueError("Missing cursor address")
            child=bindings[words[key]]
            parent=expected[child]
            _verify_key(words,key,words[key],child,name)
            owner=binding_key(parent,"Dialog")
            values="0,0" if phase==1 else f"{child},{parent}"
            stop="return;" if phase==0 else "returnfalse;"
            check=f'if(!{helper}(k,"{owner}",{values},{phase})){{{stop}}}'
            if _join(words[i-3:ends[i+1]+(6 if phase==0 else 7)])!=check:
                raise ValueError("Wrong cursor witness "+child+" in "+name)
            seen[child,phase]+=1
    if seen!=Counter((child,p) for child in expected for p in phases.values()):
        raise ValueError("Missing cursor transfer phase")
