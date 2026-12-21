"""Conservative binding proofs for native handles."""
from ..parser.lexer import tokens


def stable_timers(source):
    ts = list(tokens(source))
    depth = 0
    declared = set()
    invalid = set()
    for i, t in enumerate(ts):
        if t.text == "{":
            depth += 1
        elif t.text == "}":
            depth -= 1
        elif t.kind=="name" and i+1<len(ts):
            if t.text=="timer" and ts[i+1].kind=="name":
                symbol = ts[i+1].text
                if depth or symbol in declared or i+2>=len(ts) or ts[i+2].text not in {";", "="}:
                    invalid.add(symbol)
                else:
                    declared.add(symbol)
            if ts[i+1].text=="=":
                rhs = [a.text for a in ts[i+2:i+6]]
                if not i or ts[i-1].text!="timer" or rhs!=["TimerCreate","(",")",";"]:
                    invalid.add(t.text)
    return declared-invalid
