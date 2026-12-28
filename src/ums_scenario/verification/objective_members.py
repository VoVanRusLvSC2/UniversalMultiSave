"""Check both sides of each owned objective transfer in the packed script."""
from ..parser.lexer import tokens
from ..templates import galaxy


def compact(text):
    return "".join(token.text for token in tokens(text))


def verify(stream, rows):
    entries = [line.split("\t") for line in rows if line.startswith("ObjectiveMember50\t")]
    if not entries:
        return
    packed = "".join(t.text for t in stream)
    if packed.count(compact(galaxy("ObjectiveMember50"))) != 1:
        raise ValueError("Objective readback implementation missing or changed")
    seen = set()
    for entry in entries:
        if len(entry) != 6 or entry[1] != "Objective" or not all(entry[2:]):
            raise ValueError("Incomplete objective member evidence")
        field = entry[2]
        if field in seen or sum(line.startswith(f"Supported\tObjective\t{field}\t") for line in rows) != 1:
            raise ValueError(f"Ambiguous objective member {field}")
        seen.add(field)
        capture = f"{field}=UMSX_Objective({field},k,true);"
        restore = f"{field}=UMSX_Objective({field},k,false);UMSF50_CheckObjective(k,{field});"
        if packed.count(capture) != 1 or packed.count(restore) != 1:
            raise ValueError(f"Missing objective transfer or readback for {field}")
