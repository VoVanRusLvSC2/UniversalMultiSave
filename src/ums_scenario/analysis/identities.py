"""Feed resolved Recovery literal sites to the native project identity registry."""
from ..frontend.recovery_ast import index
from ..native import core
from ..templates import galaxy


def declared_banks(folder):
    names, _ = core.project_references([], folder)
    return set(names)


def identities(sources, folder):
    literals = []
    for source in sources:
        if "BankLoad" not in source and "DoodadFromId" not in source:
            continue
        tree = index(source)
        if tree["errors"]:
            continue
        for owner, fn, literal in tree["identityLiterals"]:
            caller = tree["functions"][owner][2] if owner >= 0 else ""
            literals.append((caller, fn, literal))
    banks, doodads = core.project_references(literals, folder)
    return {kind: keys for kind, keys in (("bank", banks), ("doodad", doodads)) if keys}


def definition(kind, keys):
    template = {"bank": "BankReference", "doodad": "DoodadReference"}[kind]
    return core.reference_definition(galaxy(template), kind, list(map(str, keys)))
