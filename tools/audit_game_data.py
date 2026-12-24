"""Inventory catalog classes and upgrade field targets in SC2 dependencies and maps.

Data definitions are immutable inputs to a game. Presence in a catalog does
not prove that an in-flight effect, queue or script mutation can be restored.
"""
import argparse
from collections import Counter, defaultdict
import json
import re
from pathlib import Path
import xml.etree.ElementTree as ET


WRITERS = {
    "CatalogLinkReplace", "CatalogFieldValueSet", "CatalogReferenceSet",
    "CatalogFieldValueModify", "CatalogReferenceModify",
    "libNtve_gf_CatalogFieldValueSetAsReal",
    "libNtve_gf_CatalogReferenceSetAsReal",
    "libNtve_gf_CatalogFieldValueModifyBasedOnDefaultValue",
    "libNtve_gf_CatalogReferenceModifyBasedOnDefaultValue",
}


TECH_WRITERS = {
    "TechTreeSetProduceCap",
    "TechTreeAbilityAllow", "TechTreeUnitAllow", "TechTreeUpgradeAllow",
    "TechTreeBehaviorAllow", "TechTreeSpecificRequirementEnable",
    "TechTreeRequirementsEnable", "TechTreeRestrictionsEnable",
}


# Keep unsampled engine state visible even when the map writes it only once.
UNTRACKED_TECH = {
    "TechTreeUnitHelp": "No native readback for per-unit help overrides",
    "TechTreeUnitHelpDefault": "No native readback for default unit help visibility",
}


USER_ACTIONS = {"UserDataSet"+kind for kind in (
    "AbilCmd", "Actor", "Color", "Compare", "Fixed", "GameLink", "ImageAttachPoint", "ImageEdge",
    "ImagePath", "Int", "Model", "Movie", "Sound", "String", "Text", "Unit", "Upgrade", "User"
)} | {"UserDataResetAll","UserDataResetValue","UserDataResetType","UserDataResetInstance",
     "UserDataLoadType","UserDataLoadInstance","UserDataSaveType","UserDataSaveInstance"}


def unreviewed_actions(signatures):
    """Fail the inventory test when a new native action lacks a review decision."""
    reviewed = USER_ACTIONS | WRITERS | TECH_WRITERS | set(UNTRACKED_TECH) | {"TechTreeUpgradeAddLevel"}
    return sorted(name for name, info in signatures.items()
                  if name.startswith(("TechTree", "Catalog", "UserData")) and name not in reviewed
                  and ("Action" in info.get("guiFlags", ())
                       or any(info.get(k, [])[:1] == ["void"] for k in ("sdk", "editor97563"))))


def catalog_writes(stream, pairs):
    """Count direct catalog and technology permission calls in emitted function bodies, excluding adapter internals."""
    routed, bypass, upgrades, untracked = Counter(), [], [], []
    shadowed = []
    watched = WRITERS | TECH_WRITERS | set(UNTRACKED_TECH) | {"TechTreeUpgradeAddLevel"}
    # A same-name body (even below a call site) owns its own effects. Keep
    # prototypes eligible for the native adapter.
    local = set()
    for i, t in enumerate(stream[:-1]):
        if t.text in watched and stream[i+1].text == "(":
            after = pairs[i+1]+1
            if after < len(stream) and stream[after].text == "{":
                local.add(t.text)
    owner, end = "", -1
    for i, t in enumerate(stream[:-1]):
        if i >= end:
            owner = ""
        if t.kind != "name" or stream[i+1].text != "(":
            continue
        after = pairs[i+1]+1
        if after < len(stream) and stream[after].text == "{" and not owner:
            owner, end = t.text, pairs[after]
            continue
        if owner and t.text in local:
            shadowed.append(dict(owner=owner, line=t.line, call=t.text))
            continue
        name = t.text.removeprefix("UMSX_")
        # Completed upgrade levels are sampled by ums_players, not via a
        # wrapper. Preserve all argument expressions for ownership review.
        if t.text == "TechTreeUpgradeAddLevel" and owner and owner not in {"ums_players","libA55E0401_gf_GuiPlayers"}:
            args = [[]]
            j = i+2
            while j < after-1:
                if stream[j].text == ",":
                    args.append([])
                    j += 1
                else:
                    stop = pairs[j]+1 if stream[j].text in ("(", "[") else j+1
                    args[-1].extend(x.text for x in stream[j:stop])
                    j = stop
            values = ["".join(a) for a in args]
            upgrades.append(dict(owner=owner,line=t.line,arguments=values,
                                 scope="neutral" if values[0]=="0" else
                                       "slot" if values[0].isdecimal() else "expression"))
            continue
        if owner and name in UNTRACKED_TECH:
            untracked.append(dict(owner=owner, line=t.line, call=t.text, reason=UNTRACKED_TECH[name]))
            continue
        if name not in WRITERS and name not in TECH_WRITERS:
            continue
        if owner == "UMSX_RestoreProduceCap" and t.text=="TechTreeSetProduceCap":
            continue
        if owner == "UMSX_TechSet" and name in TECH_WRITERS and t.text == name:
            continue
        if owner in ("UMSX_LoadFields", "UMSX_RewindFields") and name in ("CatalogLinkReplace","CatalogReferenceSet","CatalogFieldValueSet"):
            continue
        if owner == "UMSX_"+name and t.text == name:
            continue
        if not owner and i and stream[i-1].text in {"bool","void"}:
            continue
        if t.text != name:
            routed[name] += 1
        else:
            bypass.append({"owner":owner, "line":t.line, "call":t.text})
    return dict(routed=routed, bypass=bypass, upgrades=upgrades, untracked=untracked, shadowed=shadowed)


def selector_candidates(expression, ids):
    """Filter known IDs only. The runtime can select unknown IDs from other mods."""
    from ums_scenario.frontend.recovery_ast import _worker_parser, _parser_input
    if len(expression)>4096:
        return None
    vm, _ = _worker_parser()
    projection = vm.get("umsCatalogSelector")(_parser_input(expression))
    if not projection:
        return None
    parts = json.loads(projection)
    if not any(parts):
        return None
    # Match each decimal segment with a bounded scan, avoiding backtracking
    # through adjacent substitutions and ambiguous digit-only separators.
    def accepts(link):
        offsets = {0}
        for part in parts:
            if part is not None:
                offsets = {i+len(part) for i in offsets if link.startswith(part, i)}
            else:
                offsets = {j for i in offsets for j in range(i+1, min(i+11,len(link))+1)
                           if re.fullmatch(r"0|-?[1-9][0-9]*", link[i:j]) and -2147483648 <= int(link[i:j]) <= 2147483647}
            if not offsets:
                return False
        return len(link) in offsets
    return sorted(link for link in ids if accepts(link))


def upgrade_dependencies(writes, installed, local):
    """Relate emitted level writes to possible DATA effects without guessing mod order."""
    ids = {scope: set(row["upgradeIds"]) for scope, row in (("local", local), ("installed", installed))}
    effects = defaultdict(list)
    for scope, source in (("local", local), ("installed", installed)):
        for row in source["upgradeEffects"]:
            link = row.get("upgrade")
            if link in ids[scope]:
                effects[link].append((scope, row))
    calls = Counter()
    computed = {}
    sites = []
    links = {}
    for write in writes:
        args = write["arguments"]
        expr = args[1] if len(args) == 3 else ""
        link = None
        if re.fullmatch(r'"[^"\\]*"', expr):
            link = expr[1:-1]
        if len(args) != 3:
            status = "invalid_arity"
        elif link is None:
            status = "computed"
            if expr not in computed:
                computed[expr] = selector_candidates(expr, ids["local"] | ids["installed"])
        elif link in ids["local"]:
            status = "local"
        elif link in ids["installed"]:
            status = "installed_candidate"
        else:
            status = "missing_literal"
        calls[status] += 1
        sites.append(dict(write, resolution=status, link=link))
        if link is None or link in links:
            continue
        targets = set()
        sources = set()
        incomplete = 0
        for scope, row in effects.get(link, ()):
            sources.add((scope, row["source"]))
            parts = [s.strip() for s in row["reference"].split(",", 2)]
            if len(parts) != 3 or not all(parts):
                incomplete += 1
            else:
                targets.add(tuple(parts))
        links[link] = dict(candidates=sorted(sources), targets=sorted(targets),
                           incompleteReferences=incomplete)
    return dict(counts=calls, sites=sites, links=links, computedCandidates=computed)


def script_dependencies(root, installed, local):
    """Inspect the actual MapScript without modifying map components."""
    from ums_scenario.parser.lexer import tokens, pairs
    if root.is_dir():
        raw = (root / "MapScript.galaxy").read_bytes()
    else:
        import mpyq
        raw = mpyq.MPQArchive(str(root)).read_file("MapScript.galaxy")
    if not raw:
        raise ValueError(f"{root.name} has no readable MapScript.galaxy")
    stream = list(tokens(raw.decode("utf-8-sig")))
    journal = catalog_writes(stream, pairs(stream))
    from ums_scenario.compiler.user_fields import selectors
    cells, notices = selectors(raw.decode("utf-8-sig"),root if root.is_dir() else None)
    journal["userData"] = dict(fields=cells, review=notices)
    from ums_scenario.analysis.catalog_targets import overlaps
    journal["catalogOverlap"] = overlaps(raw.decode("utf-8-sig"), installed, local)
    journal["dependencies"] = upgrade_dependencies(journal.pop("upgrades"), installed, local)
    return journal


def documents(root):
    if root.is_file():
        import mpyq
        archive = mpyq.MPQArchive(str(root))
        if not archive.files:
            raise ValueError(f"{root.name} has no readable component list")
        for raw in archive.files:
            name = raw.decode("utf8") if isinstance(raw, bytes) else raw
            if name.lower().endswith(".xml"):
                yield name, lambda raw=raw: archive.read_file(raw)
    else:
        for path in root.rglob("*"):
            if path.is_file() and path.suffix.lower() == ".xml":
                yield path.relative_to(root).as_posix(), path.read_bytes


def catalog_entries(root):
    """Compare actual ordered definitions, including parents and indexed overrides."""
    if not root.exists():
        raise FileNotFoundError(root)
    result = {}
    for name, read in documents(root):
        key = name.replace(chr(92), "/").casefold()
        try:
            xml = ET.fromstring(read())
        except ET.ParseError:
            if "gamedata" in key.split("/") or key.endswith("data.xml"):
                raise
            continue
        if xml.tag != "Catalog":
            continue
        if key in result:
            raise ValueError(f"Duplicate DATA path {name}")
        result[key] = []
        for child in xml:
            child.tail = None
            result[key].append(ET.canonicalize(ET.tostring(child, encoding="unicode")))
    return result


def compare_game_copy(original, game, mod):
    """Permit only the exact additional UMS light definitions in the game copy."""
    expected = catalog_entries(original)
    actual = catalog_entries(game)
    light = "base.sc2data/gamedata/lightdata.xml"
    additions = catalog_entries(mod)[light]
    if not additions:
        raise ValueError("Missing UMS light definitions")
    expected.setdefault(light, []).extend(additions)
    return sorted(k for k in expected.keys() | actual.keys() if expected.get(k) != actual.get(k))


def inventory(root):
    classes = defaultdict(Counter)
    fields = defaultdict(set)
    paths = defaultdict(set)
    # Removal directives can change the meaning of an inherited slot even if
    # every class and field name was already present in the base catalog.
    removals_by_path = defaultdict(Counter)
    unindexed = defaultdict(Counter)
    references = Counter()
    targets = Counter()
    upgrade_ids = set()
    effects = []
    removals = []
    files = 0
    errors = []
    for name, read in documents(root):
        path = Path(name.replace("\\", "/").lower())
        # A GameData include can use an arbitrary filename. Inspect every
        # XML root, but keep unrelated malformed UI XML out of DATA failures.
        expected = "gamedata" in path.parts or path.name.endswith("data.xml")
        try:
            data = read()
            if not expected and data:
                expected = b"<Catalog" in data.replace(b"\0", b"")
            doc = ET.fromstring(data)
        except (ET.ParseError, OSError, TypeError, ValueError) as error:
            if expected or not isinstance(error, ET.ParseError):
                errors.append([name, str(error)])
            continue
        if doc.tag != "Catalog":
            continue
        files += 1
        kind = path.stem.removesuffix("data")
        for entry in doc:
            classes[kind][entry.tag] += 1
            fields[entry.tag].update(field.tag for field in entry)
            # Keep full paths separately from top-level class discovery.
            # Nested elements and compact attribute syntax both carry values.
            pending = [(entry, "")]
            while pending:
                node, prefix = pending.pop()
                if node.get("removed", "").strip().casefold() in {"1", "true"}:
                    field = prefix.rstrip(".") or "<entry>"
                    removals_by_path[entry.tag][field] += 1
                    if node is not entry and not node.get("index", "").strip():
                        unindexed[entry.tag][field] += 1
                for attr in node.attrib:
                    if attr not in ("id", "parent", "index", "value", "removed", "default"):
                        paths[entry.tag].add(prefix + "@" + attr)
                for child in node:
                    key = prefix + child.tag
                    paths[entry.tag].add(key)
                    pending.append((child, key + "."))
            if entry.tag == "CUpgrade":
                # Local price, icon or requirement overrides may have no EffectArray.
                identifier = entry.get("id", "").strip()
                if entry.get("removed", "").strip().casefold() in {"1", "true"}:
                    continue
                if identifier and entry.get("default", "").strip().lower() not in ("1", "true"):
                    upgrade_ids.add(identifier)
                for ordinal, change in enumerate(entry.iter("EffectArray")):
                    if change.get("removed", "").strip().lower() in {"1", "true"}:
                        removals.append(dict(source=name, upgrade=entry.get("id"), parent=entry.get("parent"),
                                             index=change.get("index"), ordinal=ordinal))
                        continue
                    ref = change.get("Reference") or change.findtext("Reference")
                    if not ref:
                        ref = change.find("Reference")
                        ref = ref.get("value") if ref is not None else None
                    ref = (ref or "").strip()
                    effects.append(dict(source=name, upgrade=entry.get("id"), parent=entry.get("parent"),
                                        index=change.get("index"), ordinal=ordinal, reference=ref))
                    if ref:
                        parts = ref.split(",", 2)
                        parts = [part.strip() for part in parts]
                        if len(parts) == 3 and all(parts):
                            references[parts[0]+"."+parts[2]] += 1
                            targets[parts[0]+"."+parts[2].split("[")[0].split(".")[0]] += 1
                        else:
                            targets["Unresolved"] += 1
                    else:
                        targets["NoExplicitReference"] += 1
    return dict(catalogFiles=files, classes=classes, errors=errors,
                removalPaths=dict(removals_by_path), unindexedRemovals=dict(unindexed),
                upgradeIds=sorted(upgrade_ids), upgradeEffects=effects, removedEffects=removals,
                catalogTypes=sum(key.startswith("C") for key in fields),
                structureTypes=sum(key.startswith("S") for key in fields),
                otherTags=sorted(key for key in fields if not key.startswith(("C","S"))),
                fieldPaths={k:sorted(v) for k,v in paths.items()}, upgradePaths=references,
                fields={k:sorted(v) for k,v in fields.items()}, upgradeTargets=targets)


def upgrade_path_delta(base, row):
    """Compare leaf paths independently of object ID and preserve index variants."""
    if "upgradePaths" not in base or "upgradePaths" not in row:
        return None

    def shape(path):
        return re.sub(r"\[[^\[\]]*\]", "[]", path)

    known = {shape(path) for path in base["upgradePaths"]}
    new, variants = {}, {}
    for path, count in sorted(row["upgradePaths"].items()):
        if path in base["upgradePaths"]:
            continue
        target = variants if shape(path) in known else new
        target[path] = count
    return dict(newPaths=new, indexVariants=variants)


def differences(base, row):
    """Report differences in observed definitions, without inferring engine defaults."""
    extra = {}
    for cls, fields in sorted(row["fields"].items()):
        added = sorted(set(fields) - set(base["fields"].get(cls, ())))
        if added:
            extra[cls] = added
    # Absence of a baseline inventory is different from an empty inventory.
    nested = None
    if "fieldPaths" in base and "fieldPaths" in row:
        nested = {}
        for cls, paths in sorted(row["fieldPaths"].items()):
            new_paths = sorted(set(paths) - set(base["fieldPaths"].get(cls, ())))
            if new_paths:
                nested[cls] = new_paths
    targets = set(base["upgradeTargets"])
    unusual, unknown = [], []
    for effect in row["upgradeEffects"]:
        parts = [part.strip() for part in effect["reference"].split(",", 2)]
        if len(parts) != 3 or not all(parts):
            unknown.append(effect)
            continue
        target = parts[0] + "." + parts[2].split("[")[0].split(".")[0]
        if target not in targets:
            unusual.append(dict(effect, target=target))
    # The effective sequence may span several dependency overlays. A bare
    # index is never an ordinal in an arbitrarily selected SDK file.
    inherited = [e for e in unknown if not e["reference"] and e.get("index") not in (None, "")]
    return dict(additionalFields=extra, additionalFieldPaths=nested,
                upgradePathDelta=upgrade_path_delta(base, row),
                indexedWithoutReference=inherited, additionalUpgradeEffects=unusual,
                unresolvedUpgradeEffects=unknown)


def compare(base, maps):
    known = {k for k in base["fields"] if k.startswith("C")}
    observed = {k for row in maps.values() for k in row["fields"] if k.startswith("C")}
    structures = {k for k in base["fields"] if k.startswith("S")}
    used = {k for row in maps.values() for k in row["fields"] if k.startswith("S")}
    return dict(installed=base, maps=maps, installedClasses=len(known),
                installedStructures=len(structures), mapStructures=len(used),
                mapOnlyStructures=sorted(used-structures),
                differences={name:differences(base, row) for name, row in maps.items()},
                mapClasses=len(observed), mapOnlyClasses=sorted(observed-known),
                errorCount=sum(len(row["errors"]) for row in [base,*maps.values()]))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("installed", type=Path)
    cli.add_argument("maps", type=Path, nargs="+")
    cli.add_argument("--out", type=Path, required=True)
    cli.add_argument("--scripts", action="store_true", help="Link MapScript upgrade calls to DATA candidates")
    cli.add_argument("--copies", type=Path, help="Compare ordered catalog entries with packed *_UMS.SC2Map copies")
    cli.add_argument("--mod", type=Path, default=Path(__file__).resolve().parents[1]/"src"/"UniversalMultiSave.SC2Mod")
    args = cli.parse_args()
    if len(set(p.name.casefold() for p in args.maps)) != len(args.maps):
        cli.error("Use unique map names")
    report = compare(inventory(args.installed), {p.name:inventory(p) for p in args.maps})
    if args.copies:
        report["changedCatalogs"] = {
            p.name: compare_game_copy(p, args.copies/(p.stem+"_UMS.SC2Map"), args.mod)
            for p in args.maps
        }
    if args.scripts:
        import sys
        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
        report["scripts"] = {p.name: script_dependencies(p, report["installed"], report["maps"][p.name])
                             for p in args.maps}
    args.out.write_text(json.dumps(report, indent=2, sort_keys=True), "utf8")
    print({k:v for k,v in report.items() if k not in ("installed","maps","differences","scripts")})
    if any(report.get("changedCatalogs", {}).values()):
        raise SystemExit("Game copy changed original catalog definitions.")
    if not report["installedClasses"] or report["errorCount"] or any(
        not row["catalogFiles"] for row in report["maps"].values()
    ):
        raise SystemExit("Incomplete catalog evidence. Check missing or invalid sources.")
