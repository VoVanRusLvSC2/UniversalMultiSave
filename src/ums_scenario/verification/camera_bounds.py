"""Check observation coverage and the bank lifecycle in expanded map code."""
from ..parser.lexer import tokens
from ..templates import galaxy


def verify(stream, ends, rows):
    entries=[row.split("\t") for row in rows if row.startswith("CameraBounds49\t")]
    if not entries:
        if any(t.text=="UMS49_CameraSetBounds" for t in stream):
            raise ValueError("Unreported camera bounds observer")
        return
    if len(entries)!=1 or not entries[0][1].isdigit() or int(entries[0][1])<1:
        raise ValueError("Invalid camera bounds inventory")
    words=[t.text for t in stream]
    # One definition and one internal replay, in addition to the author sites.
    if words.count("UMS49_CameraSetBounds")!=int(entries[0][1])+2:
        raise ValueError("Missing or repeated camera bounds observation")
    for template in ("CameraBounds49","CameraCheckpoint49"):
        expected=[t.text for t in tokens(galaxy(template))]
        offset=next(i for i,w in enumerate(expected) if w.startswith(("ums49Camera","UMS49_Camera")))
        matches=[i for i,w in enumerate(words) if w==expected[offset] and i>=offset and
                 words[i-offset:i-offset+len(expected)]==expected]
        if len(matches)!=1:
            raise ValueError("Modified camera bounds runtime "+template)
    phases={
        "UMS_AutoCapture":'if(!UMS49_CameraIO(true)){DataTableSetString(true,"UMS.Block","Invalid camera bounds");returnfalse;}',
        "UMS_AutoCheckFields":'if(!UMS49_CameraIO(false)){DataTableSetString(true,"UMS.Block","Invalid camera bounds");returnfalse;}',
        "UMS_BindScenario":'UMSX_Bind(18,TriggerCreate("UMS49_CameraRestore"));',
    }
    for i,word in enumerate(words[:-2]):
        if word not in phases or words[i+1]!="(":
            continue
        brace=ends[i+1]+1
        if words[brace]=="{" and "".join(words[brace:ends[brace]]).count(phases[word])==1:
            del phases[word]
    if phases:
        raise ValueError("Missing camera bounds phase "+", ".join(sorted(phases)))
