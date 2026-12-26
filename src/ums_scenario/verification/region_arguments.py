"""Verify argument slots against the packed startup identity table."""
from ..compiler.regions import argument_guard
from ..parser.lexer import tokens
from ..presentation import binding_key


def verify_arguments(stream, ends, rows):
    claims = {r.split("\t")[2] for r in rows if r.startswith("Supported\tregion\t")
              and "\tStartup argument via " in r}
    evidence = [r.split("\t") for r in rows if r.startswith("RegionArgument49\t")]
    if not claims and not evidence:
        return
    owners = {r.split("\t")[2] for r in rows if r.startswith("Supported\tregion\t")
              and "\tStartup identity," in r}
    functions = {"UMS_AutoSave":"Save", "UMS_AutoRestore":"Load", "UMS_AutoCheckFields":"Check",
                 "UMSF47_RegionValue":"Lookup"}
    bodies = {}
    for i,t in enumerate(stream[:-1]):
        if t.text not in functions or stream[i+1].text!="(":
            continue
        start = ends[i+1]+1
        if stream[start].text=="{":
            phase = functions[t.text]
            if phase in bodies:
                raise ValueError("Duplicate argument phase "+phase)
            bodies[phase] = "".join(v.text for v in stream[start+1:ends[start]])
    for _,kind,path,fn,*codes in evidence:
        if (kind!="region" or path not in claims or not codes or len(codes)!=len(set(codes))
                or not any(r.startswith(f"Supported\tregion\t{path}\tStartup argument via {fn}.") for r in rows)):
            raise ValueError("Invalid region argument evidence "+path)
        claims.remove(path)
        for code in codes:
            if not code.isdecimal() or int(code)<2 or not any(
                    f'if(key=={code}){{return{owner};}}' in bodies.get("Lookup","") for owner in owners):
                raise ValueError("Missing startup target "+code)
        prefix = 'k="'+binding_key(path,kind)+'";'
        for phase in ("Save","Check","Load"):
            guard = "".join(t.text for t in tokens(argument_guard(phase,path,codes)))
            if bodies.get(phase,"").count(prefix+guard)!=1:
                raise ValueError(f"Bad region argument {phase} for {path}")
    if claims:
        raise ValueError("Missing region argument evidence")
