"""Rebuild simple image dialogs without invoking the original gameplay callback."""

import re
from collections import defaultdict

from ..source import PATH, arguments, clean
from .call_graph import functions

# Only these statements are copied. Calls elsewhere in the helper, including
# local initializers, are never replayed during a load.
ACTIONS = {
    "DialogCreate",
    "DialogSetVisible",
    "DialogSetImageVisible",
    "libNtve_gf_CreateDialogItemImage",
}
VALUES = {
    "DialogLastCreated",
    "PlayerGroupAll",
    "StringToText",
    "Color",
    "ColorWithAlpha",
}
LITERAL = re.compile(r'(?:-?\d+(?:\.\d+)?|true|false|c_\w+|"(?:\\.|[^"\\])*")')
PAIR = re.compile(
    r"(?m)^[ \t]*(gf_\w+)\(([^;\n]*)\);\s*"
    r"(" + PATH + r")\s*=\s*DialogLastCreated\(\);\s*"
    r"(" + PATH + r")\s*=\s*DialogControlLastCreated\(\);"
)


def factory(fn):
    """Recognize a straight-line, fixed UI factory by its validated body."""
    if not fn.name.startswith("gf_") or "DialogCreate(" not in fn.body:
        return None
    params = []
    for arg in arguments(fn.arguments):
        match = re.fullmatch(r"(?:int|string|fixed|bool)\s+(lp_\w+)", arg)
        if not match:
            return None
        params.append(match[1])
    operations = []
    if "/*" in fn.body or "*/" in fn.body:
        return None
    calls = []
    finished = False
    for line in fn.body.splitlines():
        masked = clean(line).strip()
        if finished and masked:
            return None
        if masked.startswith("return"):
            finished = True
        if not masked or re.fullmatch(
            r"int\s+lv_\w+;|lv_\w+\s*=\s*c_\w+;|return(?:\s+lv_\w+)?;", masked
        ):
            continue
        stmt = re.fullmatch(r"(\w+)\(([^;{}]*)\);", masked)
        if not stmt or stmt[1] not in ACTIONS or re.search(r"[=+*/]|\-\-", stmt[2]):
            return None
        identifiers = set(re.findall(r"\b[A-Za-z_]\w*", stmt[2]))
        if any(
            s not in VALUES
            and s not in params
            and not s.startswith("c_")
            and s not in {"true", "false"}
            for s in identifiers
        ):
            return None
        if stmt[1] != "DialogCreate" and not stmt[2].startswith("DialogLastCreated()"):
            return None
        if set(re.findall(r"\b(\w+)\s*\(", stmt[2])) - VALUES:
            return None
        calls.append(stmt[1])
        operations.append(line.strip())
    if (
        not calls
        or calls[0] != "DialogCreate"
        or calls.count("DialogCreate") != 1
        or calls.count("libNtve_gf_CreateDialogItemImage") != 1
    ):
        return None
    return params, "\n    ".join(operations)


def image_builders(source):
    """Bind constant arguments and the original array index to each creation site."""
    if "libNtve_gf_CreateDialogItemImage" not in source:
        return {}
    mask = clean(source)
    recipes = {fn.name: result for fn in functions(source) if (result := factory(fn))}
    candidates = defaultdict(list)
    for m in PAIR.finditer(source):
        if not mask.startswith(m[1], m.start(1)) or m[1] not in recipes:
            continue
        names, code = recipes[m[1]]
        values = arguments(m[2])
        if len(values) != len(names) or not all(LITERAL.fullmatch(v) for v in values):
            continue
        params = dict(zip(names, values))
        for token in reversed(list(re.finditer(r"\blp_\w+\b", clean(code)))):
            code = code[: token.start()] + params[token[0]] + code[token.end() :]
        dialog, control = m[3], m[4]
        indices = re.findall(r"\[([^\]]+)\]", dialog)
        if indices:
            if (
                len(indices) != 1
                or not re.fullmatch(r"(?:auto|lv_)\w+", indices[0])
                or indices != re.findall(r"\[([^\]]+)\]", control)
            ):
                continue
            index = "[" + indices[0] + "]"
            dialog, control = (
                dialog.replace(index, "[i0]"),
                control.replace(index, "[i0]"),
            )
        elif "[" in control:
            continue
        candidates[dialog].append(
            "\n    "
            + code
            + f"\n    {dialog}=DialogLastCreated();\n    {control}=DialogControlLastCreated();\n"
        )
    return {path: items[0] for path, items in candidates.items() if len(items) == 1}
