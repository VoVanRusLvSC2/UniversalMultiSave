"""Check the restore boundary in the final, post-expansion script."""

from ..parser.lexer import tokens
from ..templates import galaxy


# Function declarations can acquire generated locals. The statements between
# the first action and stock readback must stay in this order and scope.
def _prepare_prefix(graph=False):
    source, marker, _ = galaxy("PrepareUI").partition("// @stock_checks")
    if not marker:
        raise ValueError("Missing UI readback insertion point")
    if graph:
        if source.count("// @graph_apply") != 1:
            raise ValueError("Missing widget restore insertion point")
        source = source.replace("// @graph_apply",
            'if (DataTableGetString(true,"UMS.VerifyError")=="") { UMSJ_Apply(); }')
    return tuple(t.text for t in tokens(source.split("{", 1)[1]))


_PREFIX = _prepare_prefix()
_GRAPH_PREFIX = _prepare_prefix(True)
_RESULT = tuple(t.text for t in tokens('return DataTableGetString(true,"UMS.VerifyError")=="";'))
_STAGES = {"UMSX_BeginLayout", "UMS_AutoPrepareFields", "UMS_AutoRefresh", "UMSX_EndLayout", "UMSJ_Apply"}


def verify_layout_transaction(stream, ends, *, graph=False):
    """Allow scripts without Expanded UI. A registered callback requires a body."""
    found = False
    required = graph
    prefix = _GRAPH_PREFIX if graph else _PREFIX
    for i, token in enumerate(stream):
        if token.text == '"UMSX_Prepare"' and i >= 2 and stream[i-2].text == "TriggerCreate":
            required = True
        if token.text != "UMSX_Prepare" or i == 0 or stream[i-1].text != "bool":
            continue
        if i + 1 >= len(stream) or stream[i+1].text != "(":
            continue
        brace = ends[i+1] + 1
        if brace >= len(stream) or stream[brace].text != "{":
            continue
        if found:
            raise ValueError("Duplicate UI prepare callback")
        found = True
        body = tuple(t.text for t in stream[brace+1:ends[brace]])
        start = 0
        while start + 2 < len(body) and body[start] in {"string", "int"} and body[start+2] == ";":
            start += 3
        if body[start:start+len(prefix)] != prefix:
            raise ValueError("Missing or reordered UI restore guard, refresh or drain")
        tail = body[start+len(prefix):]
        if (graph or "UMSX_CheckStock47" in tail) and tail[-len(_RESULT):] != _RESULT:
            raise ValueError("UI callback ignores final readback errors")
        if _STAGES.intersection(tail):
            raise ValueError("Duplicate UI restore stage during readback")
    if required and not found:
        raise ValueError("Registered UI prepare callback missing")
    return found
