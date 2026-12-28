"""Audit scalar sibling order, bank references and post-layout identity."""
from .packed_tokens import compact_script
from collections import defaultdict

from ..presentation import binding_key
from ..templates import galaxy
from ..parser.lexer import tokens


def verify(stream, ends, rows):
    groups = [line.split("\t") for line in rows if line.startswith("LayoutGroup50\t")]
    check = "UMSF49_CheckSibling"
    if not groups and not any(t.text==check for t in stream):
        return 0
    phases = {"UMS_AutoCheckFields", "UMSX_Prepare", "UMS_AutoPrepareFields"}
    code = {}
    for i, t in enumerate(stream[:-1]):
        if t.text not in phases or stream[i+1].text!="(":
            continue
        start = ends[i+1]+1
        if stream[start].text=="{":
            if t.text in code:
                raise ValueError("Duplicate layout group phase")
            code[t.text] = "".join(x.text for x in stream[start+1:ends[start]])
    if not groups:
        if any(check+"(" in body for body in code.values()):
            raise ValueError("Missing layout group manifest")
        return 0
    if phases!=code.keys():
        raise ValueError("Incomplete layout group lifecycle")
    helper = galaxy("GraphControl49").split("bool "+check,1)[1].split("bool UMSF49_BuilderAnchor",1)[0]
    expected = "".join(t.text for t in tokens("bool "+check+helper))
    if compact_script(stream).count(expected)!=1:
        raise ValueError("Modified sibling readback")
    before = code["UMS_AutoCheckFields"]
    after = code["UMSX_Prepare"].partition("UMSX_EndLayout();")[2]
    prepare = code["UMS_AutoPrepareFields"]
    edges = {r[2]:r[3] for r in (line.split("\t") for line in rows if line.startswith("GraphControl49\t"))}
    anchors = {r[2]:r[3] for r in (line.split("\t") for line in rows if line.startswith("GraphAnchor49\t"))}
    last = defaultdict(lambda:-1)
    seen = set()
    total = 0
    for _, role, host, names in groups:
        members = names.split(",")
        if role!="Control" or len(members)<2 or host not in edges:
            raise ValueError("Invalid layout group "+host)
        target = binding_key(host,"Control")
        for field in [*members,host]:
            if field in seen or "[" in field or edges.get(field)!=edges[host]:
                raise ValueError("Unverified layout peer "+field)
            seen.add(field)
            marker = field+"=UMSF48_PrepareRaw("
            pos = prepare.find(marker)
            if prepare.count(marker)!=1 or pos<=last[edges[host]]:
                raise ValueError("Changed sibling order "+field)
            last[edges[host]] = pos
            if field==host:
                continue
            key = binding_key(field,"Control")
            gate = f'if(!{check}("{key}","{target}",0,true,true)){{returnfalse;}}'
            live = f'if(!{check}(k,"{target}",{host},false,true)){{returnfalse;}}'
            block = after.split(f'k="{key}";')
            if (anchors.get(field)!=host or before.count(gate)!=1 or len(block)!=2
                    or block[1].partition('k="')[0].count(live)!=1):
                raise ValueError("Missing layout group check "+field)
            total += 1
    if before.count(check+"(")!=total or after.count(check+"(")!=total:
        raise ValueError("Unexpected group checks")
    return total
