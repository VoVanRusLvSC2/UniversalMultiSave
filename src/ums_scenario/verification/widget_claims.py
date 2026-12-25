"""Verify the writer half of each observed UI binding after packaging."""
from ..parser.lexer import pairs, tokens
from ..presentation import binding_key


def _check_assignment(words, ends, call, path, kind):
    """Match the key axes with the destination, even inside a resumed worker."""
    key = words[call + 2]
    cursor = call + 3
    target = []
    for token in tokens(path):
        value = token.text
        if target and target[-1] == "[":
            if words[cursor:cursor + 5] != ["+", '"_"', "+", "IntToString", "("]:
                raise ValueError(f"Missing UI coordinate for {path}")
            end = ends[cursor + 4]
            target.extend(words[cursor + 5:end])
            cursor = end + 1
        else:
            target.append(value)
    target.append("=")
    if words[call-len(target):call] != target:
        raise ValueError(f"Incorrect UI assignment for {path}")
    control = kind == "Control"
    if words[cursor:cursor+3] != [",", str(control).lower(), ","]:
        raise ValueError(f"Incorrect UI type for {path}")
    prefix = "UMSL47_DialogControl" if control else "UMSL47_Dialog"
    factories = {prefix + "Create", prefix + "LastCreated"}
    if control:
        factories.update(prefix + suffix for suffix in (
            "CreateFromTemplate", "CreateInPanel", "CreateInPanelFromTemplate"))
    if (words[cursor+3] not in factories or words[cursor+4] != "("
            or ends[cursor+4]+1 != ends[call+1]):
        raise ValueError(f"Untracked constructor for {path} ({key})")


def verify_observed_claims(sources, rows):
    expected = {}
    for row in rows:
        if row.startswith("DirectClaim48\t"):
            _, kind, path, _ = row.split("\t", 3)
            key = '"' + binding_key(path, kind) + '"'
            if key in expected or kind not in {"Dialog", "Control"}:
                raise ValueError(f"Invalid UI claim entry for {path}")
            expected[key] = path, kind
    found = set()
    for source in sources:
        if "UMSL47_Claim" not in source:
            continue
        stream = list(tokens(source))
        words = [token.text for token in stream]
        ends = pairs(stream)
        for i, word in enumerate(words):
            if word != "UMSL47_Claim" or i+2 >= len(words) or words[i+2] not in expected:
                continue
            key = words[i+2]
            _check_assignment(words, ends, i, *expected[key])
            found.add(key)
    if found != expected.keys():
        raise ValueError(f"Missing observed UI claims {sorted(expected.keys() - found)}")
    return len(found)
