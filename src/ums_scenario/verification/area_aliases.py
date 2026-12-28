"""Check the packed save, validation and restore paths against the placed manifest."""
from .packed_tokens import compact_script
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..compiler.static_refs import checkpoint_ref
from ..compiler.region_aliases import witness, verdict


def verify(stream, rows, manifest):
    entries = [r for r in rows if r.startswith("RegionAlias50\t")]
    names = [r.split("\t")[2] for r in rows if r.startswith("Supported\tregion\t")
             and "\tNullable placed alias," in r]
    if not entries and not names:
        return
    packed = compact_script(stream)
    for row in entries:
        _, kind, name, values = row.split("\t")
        ids = tuple(map(int, values.split(",")))
        expected = []
        verdict(name, ids, expected)
        if (kind != "region" or names.count(name) != 1 or row != expected[0]
                or expected[1] not in rows or ids != tuple(sorted(set(ids)))
                or (manifest is not None and not set(ids) <= set(manifest))):
            raise ValueError("Invalid placed alias " + name)
        names.remove(name)
        key = f'k="{binding_key(name, kind)}";'
        checks = []
        save = checkpoint_ref(kind, name, ids, True, checks, key)
        echo = witness(name, ids, checks, key)
        restore = checkpoint_ref(kind, name, ids, False, [], key)
        for block in (key + save + " " + echo, " ".join(checks), key + restore):
            if packed.count("".join(t.text for t in tokens(block))) != 1:
                raise ValueError("Changed placed alias codec " + name)
    if names:
        raise ValueError("Missing placed alias inventory " + names[0])
