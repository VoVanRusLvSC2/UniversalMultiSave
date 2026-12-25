"""Reject missing or altered selector cells, phase guards, and click witnesses."""
from ..parser.lexer import tokens
from ..presentation import binding_key


def verify_selectors(words, ends, rows, built):
    plans = [row.split("\t") for row in rows if row.startswith("SelectorArray49\t")]
    claims = {r.split("\t")[2] for r in rows if r.startswith("Supported\tControl\t") and "\tClick selector." in r}
    clicks = {r.split("\t")[2] for r in rows if r.startswith("SelectorClick49\t")}
    if claims!=clicks or claims!={p[2] for p in plans} or len(claims)!=len(plans):
        raise ValueError("Incomplete selector proof")
    if not plans:
        return
    from ..compiler.selector_arrays import render
    owners = {child for _,_,child,_,native,codec,_ in built
              if native=="c_triggerControlTypeButton" and codec=="Child"}
    phases = {"UMS_AutoSave":"0", "UMS_AutoCheckFields":"1", "UMSX_Prepare":"2"}
    helpers = {}
    pending = set()
    for _,role,path,choices,sizes in plans:
        dims = tuple((f"i{i}",n) for i,n in enumerate(sizes.split(",")))
        targets = choices.split(",")
        if (role!="Control" or len(targets)!=len(set(targets)) or not set(targets)<=owners
                or any(not size.isdecimal() or int(size)<1 for _,size in dims)):
            raise ValueError(f"Unknown selector target for {path}")
        key = binding_key(path,"Control")
        helpers["UMSF49_Cell"+key] = [t.text for t in tokens(render(path,dims,targets))]
        pending.update((name,"UMSF49_Selector"+key) for name in phases)
    for i,word in enumerate(words):
        if word in helpers and words[i-1]=="bool":
            expected = helpers.pop(word)
            if words[i-1:i-1+len(expected)]!=expected:
                raise ValueError(f"Changed selector body {word}")
        if word not in phases or words[i+1:i+2]!=["("]:
            continue
        brace = ends[i+1]+1
        if words[brace]!="{":
            continue
        drained = False
        for j in range(brace+1,ends[brace]):
            if words[j]=="UMSX_EndLayout":
                drained = True
            if not words[j].startswith("UMSF49_Selector"):
                continue
            ret = ["return",";"] if word=="UMS_AutoSave" else ["return","false",";"]
            expected = ["if","(","!",words[j],"(",phases[word],")",")","{",*ret,"}"]
            if ((word,words[j]) not in pending or (word=="UMSX_Prepare" and not drained)
                    or words[j-3:j-3+len(expected)]!=expected):
                raise ValueError(f"Wrong selector phase {word}")
            pending.remove((word,words[j]))
    if helpers or pending:
        raise ValueError("Missing selector implementation")
