"""Check the namespace boundary between editor globals and verbatim Galaxy."""
from ..parser.lexer import tokens


def verify_adapter_globals(source, globals_by_name):
    prefix = "libA55E0401_gv_"
    for token in tokens(source):
        if token.kind != "name":
            continue
        name = token.text
        if name.startswith(prefix) and name[len(prefix):] not in globals_by_name:
            raise ValueError(f"Adapter line {token.line} references unknown GUI variable {name}")
        if name in globals_by_name:
            raise ValueError(f"Adapter line {token.line} must reference {prefix}{name}")
