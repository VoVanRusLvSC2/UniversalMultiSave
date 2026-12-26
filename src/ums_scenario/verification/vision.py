"""Check the packed vision transaction and its entry points before shipping."""
from ..parser.lexer import tokens
from ..templates import galaxy


def _compact(source):
    return " ".join(t.text for t in tokens(source))


def verify(stream, ends, rows):
    proofs = sum(row.startswith("VisionPreflight50\t") for row in rows)
    names = {"UMS_AutoCheckFields", "UMS_AutoCapture", "UMS_AutoApply",
             "UMSR47_SaveVision", "UMSR47_LoadVision", "UMSR47_ValidateVision", "UMSR47_AbortVision"}
    stages = {}
    for i, t in enumerate(stream[:-2]):
        if t.text not in names or stream[i+1].text!="(":
            continue
        brace = ends[i+1]+1
        if stream[brace].text!="{":
            continue
        if t.text in stages:
            raise ValueError("Duplicate vision phase "+t.text)
        stages[t.text] = " ".join(x.text for x in stream[brace+1:ends[brace]])
    if not proofs and "UMSR47_ValidateVision" not in stages:
        return 0
    if proofs!=1 or stages.keys()!=names:
        raise ValueError("Incomplete vision transaction")
    gate = 'if(!UMSR47_ValidateVision()){DataTableSetString(true,"UMS.Block","Invalid vision snapshot");return false;}'
    def exactly_once(phase, call):
        return (" "+stages[phase]+" ").count(" "+_compact(call)+" ")==1

    if (not exactly_once("UMS_AutoCheckFields",gate) or
            not exactly_once("UMS_AutoCapture","UMSR47_SaveVision();") or
            not exactly_once("UMS_AutoApply","UMSR47_LoadVision();")):
        raise ValueError("Unbound vision transaction")

    source = galaxy("VisionState")
    validate = stages["UMSR47_ValidateVision"]
    load = stages["UMSR47_LoadVision"]
    table = "UMSR47_CheckSightTable" in validate.split()
    if table:
        if (not exactly_once("UMS_AutoCapture","UMSR47_SaveTableSight();") or
                not exactly_once("UMSR47_ValidateVision","if(!UMSR47_CheckSightTable(total)){return false;}") or
                not exactly_once("UMS_AutoApply","UMSR47_LoadVision();UMSR47_LoadTableSight();")):
            raise ValueError("Unbound shared vision table")
    # Include allocation, abort and commit as one contiguous sequence. A
    # constructor failure must not run a single destructive commit operation.
    transaction = source.split("@tableStart",1)[1].split("@loadFields",1)[0]
    transaction = transaction.replace("@clearTable","UMSR47_ClearTableSight();" if table else "")
    abort = source.split("void UMSR47_AbortVision(int i,string reason) {",1)[1].split("\n}",1)[0]
    checks = source.split("@preflight",1)[1].split("@checkTable",1)[0]
    if (load.count(_compact(transaction))!=1 or stages["UMSR47_AbortVision"]!=_compact(abort)
            or validate.count(_compact(checks))!=1):
        raise ValueError("Altered vision validation, allocation or cleanup")
    return 1
