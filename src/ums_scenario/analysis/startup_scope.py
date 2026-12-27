"""Distinguish a single cross-file startup call from a shared mutable symbol."""
from collections import Counter

from ..frontend.recovery_ast import index
from ..parser.lexer import tokens


def _identifiers(source):
    return Counter(t.text for t in tokens(source) if t.text.isidentifier())


def scope(state, exported, providers):
    seen = _identifiers(exported)
    shared = set()
    for source in providers:
        # A quoted callback is not an identifier, but can keep an otherwise
        # disconnected editor action live. Reuse this pass over the include.
        names = Counter()
        for token in tokens(source):
            name = token.text
            if name.isidentifier():
                names[name] += 1
            elif name.startswith('"gf_') and name.endswith('"'):
                state.include_actions.add(name[1:-1])
        shared.update(seen.keys() & names.keys())
        seen.update(names)
        state.include_names.update(names)
    state.private_include_names = state.include_names - shared

    # A script-only import has two occurrences, the engine entry call and
    # its definition. The combined AST still has to prove the entire route,
    # including a unique, unconditional call and no string dispatch.
    if not shared or "DialogControlHookupStandard" not in state.include_names:
        return
    tree = index(exported)
    if tree["errors"]:
        return
    entries = {i for i, (_, _, name) in enumerate(tree["functions"]) if name == "InitMap"}
    if len(entries) != 1:
        return
    state.startup_imports = frozenset(
        name for _, _, owner, name, arity in tree["calls"]
        if owner in entries and not arity and name in shared and seen[name] == 2
    )


def conflicts(chain, shared, imports):
    """Only the edge directly below InitMap can cross the import boundary."""
    if not chain or chain[-1] != "InitMap":
        return True
    overlap = shared.intersection(chain)
    return bool(overlap and (len(chain) < 2 or overlap != {chain[-2]} or chain[-2] not in imports))
