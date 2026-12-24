"""Cross-check Galaxy writes against the effects defined in XML catalogs."""
from collections import Counter, defaultdict
import json
import re

from ..frontend.recovery_ast import _parser_input, _worker_parser, _vm

WRITERS = {
    "CatalogLinkReplace", "CatalogFieldValueSet", "CatalogReferenceSet",
    "CatalogFieldValueModify", "CatalogReferenceModify",
    "libNtve_gf_CatalogFieldValueSetAsReal",
    "libNtve_gf_CatalogReferenceSetAsReal",
    "libNtve_gf_CatalogFieldValueModifyBasedOnDefaultValue",
    "libNtve_gf_CatalogReferenceModifyBasedOnDefaultValue",
}


def targets(source):
    if not any(w in source for w in WRITERS):
        return []
    if len(source) >= 4*1024*1024:
        vm = _vm()
        vm.set_memory_limit(768*1024*1024)
    else:
        vm, _ = _worker_parser()
    names = WRITERS | {"UMSX_"+w for w in WRITERS}
    result = vm.get("umsCatalogTargets")(_parser_input(source), json.dumps(sorted(names)))
    if result is None:
        return None
    rows = []
    for owner, name, args in json.loads(result):
        native = name.removeprefix("UMSX_")
        if owner in ("UMSX_"+native, "UMSX_RewindFields", "UMSX_LoadFields"):
            continue
        coords = ["", "", ""]
        player = ""
        if "Reference" in native and len(args)>=2:
            player = args[1]
            if re.fullmatch(r'"[^"]+"', args[0]) and args[0].count(",")==2:
                coords = [s.strip() for s in args[0][1:-1].split(",")]
        elif "FieldValue" in native and len(args)>=4:
            player = args[3]
            if args[0].startswith("c_gameCatalog"):
                coords[0] = args[0][len("c_gameCatalog"):]
            for i in [1,2]:
                if re.fullmatch(r'"[^"]+"',args[i]):
                    coords[i] = args[i][1:-1]
        rows.append(dict(owner=owner, call=name, player=player, target=coords, args=args))
    return rows


def overlaps(source, *catalogs):
    rows = targets(source)
    if rows is None:
        return dict(parsed=False, counts={}, sites=[])
    refs = defaultdict(set)
    for catalog in catalogs:
        for effect in catalog.get("upgradeEffects", ()):
            key = tuple(s.strip().casefold() for s in (effect.get("reference") or "").split(",",2))
            if len(key)==3 and all(key):
                refs[key].add(effect.get("upgrade") or "<inherited>")
    paths = {(c,p) for c,_,p in refs}
    counts = Counter()
    for row in rows:
        key = tuple(s.casefold() for s in row["target"])
        if "LinkReplace" in row["call"]:
            level = "link"
        elif key in refs:
            level = "literalOverlap"
            row["candidateUpgrades"] = sorted(refs[key])
        elif not all(key):
            level = "computedEntrySameField" if (key[0],key[2]) in paths else "computed"
        else:
            level = "noExplicitMatch"
        counts[level] += 1
        row["match"] = level
    return dict(parsed=True, counts=counts, sites=rows)


def prime_plan(source):
    """Emit only validated primitive selectors. Never re-evaluate player arguments."""
    from pathlib import Path
    from ..templates import galaxy
    rows = targets(source)
    if rows is None:
        return [], ["CatalogReview\tAST diagnostics prevented early catalog sampling"]
    if not rows:
        return [], []
    sdk = json.loads((Path(__file__).parents[1]/"catalog/sdk_types.json").read_text("utf8"))["core"]
    slots = defaultdict(set)
    review = Counter()
    for row in rows:
        cat, entry, path = row["target"]
        if not all(re.fullmatch(r"[a-zA-Z0-9_]+",s) for s in (cat,entry,path)) or sdk.get("c_gameCatalog"+cat)!="int":
            review[row["call"]] += 1
            continue
        player = row["player"]
        slots[cat,entry,path].add(int(player) if player.isdecimal() and len(player)<=2 and int(player)<16 else None)
    lines = []
    for (cat,entry,path), players in sorted(slots.items()):
        bounds = [(0,"c_maxPlayers-1")] if None in players else [(p,p) for p in sorted(players)]
        for first,last in bounds:
            lines.append("    "+galaxy("PrimeCatalog").strip().format(
                cat=cat,entry=entry,path=path,first=first,last=last))
    report = [f"CatalogProbe\t{len(lines)}\tNumeric scalar candidates checked at capture"]
    for name,n in sorted(review.items()):
        report.append(f"CatalogReview\t{name}\t{n} computed, nested or link targets use runtime journal")
    return lines, report
