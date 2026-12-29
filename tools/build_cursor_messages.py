"""Derive string-only NativeLib adapters from the Recovery AST of a reviewed SDK."""
from collections import Counter, defaultdict
from pathlib import Path
import argparse
import json
import sys

SRC = Path(__file__).resolve().parents[1] / "src"
sys.path.insert(0, str(SRC))

from ums_scenario.frontend.recovery_ast import index, _signatures
from ums_scenario.parser.lexer import tokens
from ums_scenario.catalog.cursor_natives import _BODIES, _SIGNATURES

PREFIX = "libNtve_gf_"


def review_bodies(source, core):
    """Fail if a reviewed helper gains a call or its declared SDK contract changes."""
    tree = index(source)
    if tree["errors"]:
        raise ValueError("Incomplete NativeLib syntax tree")
    calls = defaultdict(set)
    for _, _, owner, name, arity in tree["calls"]:
        if owner >= 0:
            calls[owner].add((name, arity))
    owners = defaultdict(list)
    for owner, (_, _, name) in enumerate(tree["functions"]):
        owners[name].append(owner)
    for short, (signature, children) in _BODIES.items():
        name = PREFIX + short
        if core.get(name) != signature.split() or len(owners[name]) != 1:
            raise ValueError("Missing or incompatible reviewed helper " + name)
        expected = set()
        for child in children.split():
            callee = child if child in _SIGNATURES else PREFIX + child
            expected.add((callee, len(core[callee])-1))
        if calls[owners[name][0]] != expected:
            raise ValueError("Changed NativeLib dependencies for " + name)


def messages(source, core):
    tree = index(source)
    if tree["errors"]:
        raise ValueError("Cannot audit an incomplete NativeLib syntax tree")
    calls = defaultdict(dict)
    for start, _, owner, name, arity in tree["calls"]:
        calls[owner][start] = (name, arity)
    counts = Counter(name for _, _, name in tree["functions"])
    candidates = {}
    for owner, (start, end, name) in enumerate(tree["functions"]):
        if not name.startswith(PREFIX) or counts[name] != 1 or name not in core:
            continue
        key = name[len(PREFIX):]
        if core[name][0] != "string" or key in _BODIES or key in _SIGNATURES or not calls[owner]:
            continue
        # No assignments, indirect calls, nested statements or lookups through
        # arbitrary globals. Check actual parameters against the pinned SDK.
        stream = list(tokens(source[start:end]))
        words = [t.text for t in stream]
        brace = words.index("{")
        params = words[2:brace-1]
        if (words[brace:brace+2] != ["{","return"] or words[-2:] != [";","}"]
                or params[::3] != core[name][1:] or any(v != "," for v in params[2::3])
                or len(params[1::3]) != len(core[name])-1):
            continue
        args = set(params[1::3])
        deps = set()
        for t in stream[brace+2:-2]:
            if (call := calls[owner].get(start+t.start)):
                callee, arity = call
                if callee != t.text or len(core.get(callee, ())) != arity+1:
                    break
                if callee.startswith(PREFIX):
                    deps.add(callee[len(PREFIX):])
                elif callee in _SIGNATURES:
                    deps.add(callee)
                else:
                    break
            elif (t.text not in args and t.text not in {"(",")",",","+","-","c_fixedPrecisionAny"}
                  and t.kind not in {"number","string"}):
                break
        else:
            if deps:
                candidates[key] = deps
    # Admit only acyclic chains ending at individually reviewed leaf helpers.
    known = set(_SIGNATURES) | set(_BODIES)
    result = {}
    while True:
        ready = {k for k, deps in candidates.items() if k not in known and deps <= known}
        if not ready:
            return dict(sorted(result.items()))
        for key in ready:
            result[key] = (" ".join(core[PREFIX+key]), " ".join(sorted(candidates[key])))
        known.update(ready)


def render(entries):
    return json.dumps(entries, sort_keys=True, indent=2) + "\n"


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("library", type=Path)
    cli.add_argument("--check", action="store_true")
    args = cli.parse_args()
    output = SRC.parent / "rust/recovery/src/cursor_messages.json"
    source = args.library.read_text("utf-8-sig")
    core = json.loads(_signatures())["core"]
    review_bodies(source, core)
    records = messages(source, core)
    if not records:
        raise SystemExit("Empty helper catalog")
    if args.check:
        if output.read_text("utf-8") != render(records):
            raise SystemExit("NativeLib dependency catalog changed")
    else:
        output.write_text(render(records),encoding="utf-8",newline="\n")
    print(len(records), "string message adapters")
