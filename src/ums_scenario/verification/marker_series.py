"""Cross-check each chronological marker journal against its compiled wait frame."""
from .packed_tokens import compact_script, matching_positions
import re

from ..compiler.marker_clocks import key, render
from ..parser.lexer import tokens


def series(rows, clocks, stream, ends):
    families = {}
    for row in rows:
        if not row.startswith("MarkerSeries50\t"):
            continue
        _,kind,field,model = row.split("\t")
        if (kind!="Ping" or field not in clocks or field in families or
                not re.fullmatch(r'"\w+"',model)):
            raise ValueError(f"Invalid marker history {field}")
        families[field] = clocks[field]+(model,)
    proved = {r.split("\t")[2] for r in rows if r.startswith("Supported\tPing\t")
              and "\tChecked marker generations." in r}
    if not proved<=families.keys():
        raise ValueError("Missing marker history for supported field")
    refs = list(matching_positions(stream, "UMSM50_Resolve"))
    if len(refs)!=2*len(families):
        raise ValueError("Unreported marker history")
    if not families:
        return families
    workers = {}
    for i,tok in enumerate(stream[:-4]):
        if not re.fullmatch(r"UMSW_Run\d+",tok.text) or stream[i+1].text!="(":
            continue
        start = ends[i+1]+1
        if stream[start].text=="{" and any(start<ref<ends[start] for ref in refs):
            workers[i] = "".join(t.text for t in stream[start:ends[start]+1])
    packed = compact_script(stream)
    for field,spec in families.items():
        name = key(field)
        for template in ("MarkerSeries50","MarkerSeriesIO50","MarkerSeriesCheck50"):
            expected = "".join(t.text for t in tokens(render(template,field,spec)))
            if packed.count(expected)!=1:
                raise ValueError(f"Invalid {template} for {field}")
        source = f"UMSM50_Resolve{name}(uwMarkerSerial,{field})"
        bodies = [body for body in workers.values() if source in body]
        if len(bodies)!=1:
            raise ValueError(f"Missing marker worker {field}")
        worker = bodies[0]
        cell = re.findall(r"uwMarkerSerial=(uwDataint\d+)\[uwSlot\];",worker)
        if len(cell)!=1:
            raise ValueError(f"Missing marker frame {field}")
        required = [
            f"{field}=UMSM50_Publish{name}({field},PingLastCreated(),{spec[1]});",
            f"uwMarkerSerial=umsm50Serial{name};",
            f"{cell[0]}[uwSlot]=uwMarkerSerial;",
            f"uwMarkerRef={source};",
            "uwMarkerRef>0",
            "PingSetPosition(uwMarkerRef,",
        ]
        pos=0
        for expected in required:
            pos=worker.find(expected,pos)
            if pos<0:
                raise ValueError(f"Broken marker continuation {field}")
            pos+=len(expected)
        for text in (f"if(!UMSM50_Valid{name}())", f"if(!UMSM50_History{name}(true))",
                     f"if(!UMSM50_History{name}(false))",
                     f'if(!UMS_LoadBool("{name}Live")){{{field}=UMS_LoadInt("{name}Empty");}}'):
            if packed.count(text)!=1:
                raise ValueError(f"Missing marker transfer {field}")
    return families


def verify_preflight(stream, fields, clocks):
    """Require the actual validation body and the pre-world callback binding."""
    from ..rewind import marker_preflight

    if not fields:
        return
    expected = marker_preflight(fields, None, clocks)
    packed = compact_script(stream)
    if packed.count(compact_script(tokens(expected))) != 1:
        raise ValueError("Missing or modified marker preflight")
    if packed.count('UMSX_Bind(24,TriggerCreate("UMSR_CheckMarkers"));') != 1:
        raise ValueError("Missing or duplicate marker preflight registration")
