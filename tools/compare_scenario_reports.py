"""Compare signed-off report sets without treating missing fields as fixes."""

import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path

STATES = {"Supported", "Partial", "Blocked", "Unsupported", "Unstable"}


# Mechanics are independent of a field's coverage verdict. In particular,
# a factory may appear or disappear while coverage stays Partial.
DIALOG_EVIDENCE = {"WindowRoot49", "RegisteredWindow49", "PrivateWindow49",
                   "WindowSlots50", "FixedBuilder50", "ImageOrder50", "ImageWindow50"}
UI_EVIDENCE_WIDTH = {
    "StockPart50": 7,
    "LayerRow50": 4,
    "SlotEffects50": 6,
    "SlotClick50": 4,
    "WindowSlots50": 1,
    "FixedBuilder50": 1,
    "ImageArray50": 2,
    "ImageCell50": 4,
    "ImageOrder50": 2,
    "ImageWindow50": 2,
    "BuilderAnchor49": 1,
    "NamedAnchor49": 2,
    "BuilderCheckbox49": 1,
    "BuilderControl49": 4,
    "BuilderEvent49": 1,
    "ChildChecked49": 4,
    "ChildClick49": 4,
    "ChildPointer50": 6,
    "CursorOwner49": 1,
    "CursorStartup49": 2,
    "CursorDependency49": 3,
    "DelayedClick49": 5,
    "ExcludedClick49": 4,
    "GraphAnchor49": 1,
    "GraphControl49": 5,
    "IndexedClick49": 4,
    "ProjectedPointer49": 6,
    "LocalClick49": 5,
    "PanelAnchor49": 2,
    "PredicateClick49": 6,
    "PrivateWindow49": 1,
    "ProjectedChecked49": 4,
    "RegisteredControl49": 3,
    "RegisteredWindow49": 1,
    "ReverseClick49": 4,
    "SelectorArray49": 2,
    "SelectorClick49": 4,
    "SharedButton49": 3,
    "BroadcastButton50": 1,
    "SharedCheck49": 3,
    "SharedLabel49": 1,
    "SharedEdit49": 1,
    "SharedList50": 3,
    "SharedNativeLabel49": 1,
    "SharedSeatCaption50": 1,
    "ActiveCaption50": 3,
    "AttachedButton50": 3,
    "SharedRawButton49": 1,
    "StagedChild49": 5,
    "StagedInheritance49": 1,
    "StagedPosition49": 3,
    "StagedDefault49": 1,
    "StockSample49": 2,
    "WindowEdge49": 2,
    "WindowRoot49": 1,
}
UI_MECHANISMS = frozenset({
    *UI_EVIDENCE_WIDTH, "FixedWindow49", "AtomicWindow50",
    "SharedRetire49", "SharedWindow49", "CursorGuard49", "PlayerHead49",
    "LayoutSlots50", "RetainedLabel50", "StockForm49", "CheckedRoute49", "Decoration49", "IndexedImageCheck49", "CellRange48", "ClickRoute48", "ClickSelection48", "StartupSize49", "StartupPosition48", "StartupWindow48", "ChildPresence48", "ObservedCell48", "RepeatedClaims48", "ScalarWidgetFactory", "WidgetFactory", "DelayedFactory48", "RelativeWindow48", "WidgetPreflight",
    "OwnedPosition", "LoopRepair50", "StagedPosition", "StockPosition", "WidgetFadeHold", "VacantSlot48",
    "SharedFactory", "ChildRebind", "LiveOwnerCheck", "LiveControl48", "SplitChild48", "ProjectedChild48", "Displaced48", "SharedOwnerCheck",
    "DialogLifetime", "ControlAlias", "ImageRebind", "DirectClaim48", "GuardedClaim48", "BorrowedSlot48", "BorrowedReplay49", "BranchClaim48",
})


def read_manifest(path):
    return read_evidence(path)[0]


def read_evidence(path, skipped=None, *, objects=None):
    """Use a stable map key, independent of the output filename and build."""
    result, mechanisms = {}, {}
    with path.open(encoding="utf-8-sig", newline="") as stream:
        for record in csv.DictReader(stream):
            name = record["map"].strip()
            if not name or name in result:
                raise ValueError(f"{path}: missing or repeated map {name!r}")
            report = path.parent / record["report"]
            contents = report.read_bytes()
            digest = hashlib.sha256(contents).hexdigest()
            if digest != record["sha256"].lower():
                raise ValueError(f"{name}: report digest mismatch")
            fields = {}
            roots, edges, paired = {}, {}, set()
            mechanisms[name] = Counter()
            for line, text in enumerate(contents.decode("utf-8-sig").splitlines(), 1):
                if objects is not None and text.startswith("ObjectEvidence50\t"):
                    _, kind, field, raw = text.split("\t",3)
                    if (name,kind,field) in objects:
                        raise ValueError(f"{name}: duplicate object evidence for {field}")
                    objects[name,kind,field] = json.loads(raw)
                state, *values = text.split("\t", 3)
                if state == "ExternalSkipped" and skipped is not None:
                    if len(values)!=3 or not all(values):
                        raise ValueError(f"{name}:{line}: incomplete external omission")
                    skipped.setdefault(name, []).append(dict(kind=values[0], field=values[1], reason=values[2]))
                if state == "PlayerHead49":
                    parts=text.split("\t")
                    if (len(parts)!=7 or not all(parts) or parts[1] not in {"Control","Dialog"}
                            or not parts[5].startswith("UMSW_Run") or not parts[5][8:].isdecimal()
                            or not parts[6].isidentifier()):
                        raise ValueError(f"{name}:{line}: invalid player history")
                if state == "ImagePair":
                    if len(values) != 3 or not all(values) or "\t" in values[2]:
                        raise ValueError(f"{name}:{line}: incomplete image pair")
                    panel, image, _ = values
                    if panel == image or ("Dialog", panel) in paired or ("Control", image) in paired:
                        raise ValueError(f"{name}:{line}: conflicting image owner")
                    # An exclusive factory binds both ends even if it cannot
                    # yet account for every overwritten generation.
                    for kind, field, peer in (("Control",image,panel), ("Dialog",panel,image)):
                        paired.add((kind, field))
                        mechanisms[name][(state,kind,field,peer)] += 1
                if state == "PlayerImage":
                    # One worker owns a pair. Changes to the seat cursor or
                    # capacity invalidate both sides even with stable names.
                    parts = text.split("\t")
                    if len(parts) != 6 or not all(parts):
                        raise ValueError(f"{name}:{line}: incomplete player image")
                    _, panel, image, worker, seat, size = parts
                    if (panel == image or not worker.startswith("UMSW_Run")
                            or not worker[8:].isdecimal() or not seat.isidentifier()
                            or not size.isdecimal() or not 2 <= int(size) <= 16):
                        raise ValueError(f"{name}:{line}: invalid player image")
                    for kind, field, peer in (("Control",image,panel), ("Dialog",panel,image)):
                        owner = "\t".join((peer,worker,seat,size))
                        mechanisms[name][(state,kind,field,owner)] += 1
                if state == "OverlayReview48":
                    if len(values) < 2 or not values[0].isdecimal():
                        raise ValueError(f"{name}:{line}: missing overlay worker")
                    mechanisms[name][(state, "Worker", values[0], "")] += 1
                if state in UI_MECHANISMS and values and values[0] in ("Dialog", "Control"):
                    if len(values) < 2 or not values[1]:
                        raise ValueError(f"{name}:{line}: incomplete {state} target")
                    owner = ""
                    if state in ("LayoutSlots50", "RetainedLabel50", "CursorGuard49", "StartupSize49", "StartupPosition48", "StartupWindow48", "ChildPresence48", "GuardedClaim48", "WidgetPreflight", "DelayedFactory48", "RelativeWindow48", "LiveOwnerCheck", "LiveControl48", "SplitChild48", "ProjectedChild48", "Displaced48",
                                 "SharedOwnerCheck", "SharedFactory"):
                        if len(values) < 3 or not values[2].split("\t", 1)[0]:
                            raise ValueError(f"{name}:{line}: missing {state} parent")
                        owner = values[2].split("\t", 1)[0]
                    if state in ("ClickRoute48", "CellRange48", "ClickSelection48"):
                        # The callback, literal index and interval endpoints all
                        # distinguish separate contracts on the same field.
                        if len(values)!=3 or len(values[2].split("\t")) != {"ClickRoute48":4, "ClickSelection48":8, "CellRange48":3}[state]:
                            raise ValueError(f"{name}:{line}: incomplete {state} evidence")
                        owner = values[2]
                    if state=="FixedBuilder50":
                        children = values[2].split(",") if len(values)==3 else []
                        if not children or not all(children) or len(set(children))!=len(children):
                            raise ValueError(f"{name}:{line}: incomplete startup children")
                    if state=="AtomicWindow50":
                        chain = values[2].split("\t") if len(values)==3 else []
                        children = chain[0].split(",") if chain else []
                        if (values[0]!="Dialog" or len(chain)<5 or not all(chain) or chain[-1]!="InitMap"
                                or not all(children) or len(set(children))!=len(children)):
                            raise ValueError(f"{name}:{line}: incomplete startup family")
                        # A reordered set of children changes the visual stacking order.
                        owner = values[2]
                    if state=="FixedWindow49":
                        chain=values[2].split("\t") if len(values)==3 else []
                        if values[0]!="Dialog" or len(chain)<5 or not all(chain) or chain[-1]!="InitMap":
                            raise ValueError(f"{name}:{line}: incomplete startup window chain")
                        owner=values[2]
                    if state in UI_EVIDENCE_WIDTH:
                        width = UI_EVIDENCE_WIDTH[state]
                        details = values[2].split("\t") if len(values)==3 else []
                        if len(details)!=width or not all(details) or values[0] != ("Dialog" if state in DIALOG_EVIDENCE else "Control"):
                            raise ValueError(f"{name}:{line}: incomplete {state} evidence")
                        owner = values[2]
                    if state=="LayerRow50":
                        parent, low, high, order = details
                        ranks, columns = set(), set()
                        if not low.isdecimal() or not high.isdecimal() or not 0 <= int(low) < int(high) <= 512:
                            raise ValueError(f"{name}:{line}: invalid layer range")
                        for item in order.split(","):
                            rank, _, col = item.partition(":")
                            suffix = "[i0]" if col == "-" else "[i0][i1]"
                            if (not rank.isdecimal() or int(rank) in ranks or col in columns
                                    or not values[1].endswith(suffix)
                                    or col != "-" and (not col.isdecimal() or int(col) >= 512)):
                                raise ValueError(f"{name}:{line}: invalid layer order")
                            ranks.add(int(rank))
                            columns.add(col)
                    if state in ("LayoutSlots50", "RetainedLabel50"):
                        # The kind, callback and complete publication sequence
                        # belong to this proof, not just its first column.
                        owner = values[2]
                    if state=="WindowRoot49":
                        # Count is a checksum of the edges, not the identity
                        # of a window. A larger inventory must retain every
                        # previous child, parent and index projection.
                        if not owner.isdecimal() or int(owner)<1 or values[1] in roots:
                            raise ValueError(f"{name}:{line}: invalid window root")
                        roots[values[1]] = int(owner)
                        owner = ""
                    if state=="WindowEdge49":
                        if values[1] in edges:
                            raise ValueError(f"{name}:{line}: duplicate window child")
                        edges[values[1]] = details[0]
                    if state in ("Decoration49", "StockForm49","CheckedRoute49"):
                        owner = values[2]
                    if state == "IndexedImageCheck49":
                        if len(values) != 3 or values[0] != "Control" or values[2] not in ("fixed", "fade"):
                            raise ValueError(f"{name}:{line}: invalid indexed image")
                        owner = values[2]
                    identity = (state, values[0], values[1], owner)
                    weight = 1
                    if state in ("RepeatedClaims48","ObservedCell48"):
                        minimum = 1 if state=="ObservedCell48" else 2
                        if (len(values)!=3 or not values[2].isdecimal() or int(values[2])<minimum
                                or (state=="ObservedCell48" and values[0]!="Dialog")
                                or identity in mechanisms[name]):
                            raise ValueError(f"{name}:{line}: invalid repeated writer inventory")
                        weight = int(values[2])
                    if state == "Displaced48":
                        # One report row represents every assignment into this
                        # cell. A lost writer matters even if the owner survives.
                        _, _, count = values[2].partition("\t")
                        if (values[0] != "Control" or not count.isdecimal()
                                or int(count) < 2 or identity in mechanisms[name]):
                            raise ValueError(f"{name}:{line}: invalid displaced writer inventory")
                        weight = int(count)
                    mechanisms[name][identity] += weight
                if state not in STATES:
                    continue
                if len(values) < 2 or not all(values[:2]):
                    raise ValueError(f"{name}:{line}: incomplete field identity")
                key = tuple(values[:2])
                if key in fields:
                    raise ValueError(f"{name}:{line}: duplicate field {key}")
                fields[key] = (state, values[2] if len(values)>2 else "")
            if paired.difference(fields):
                raise ValueError(f"{name}: image pair references a missing field")
            if Counter(edges.values()) != roots:
                raise ValueError(f"{name}: window child counts do not match the recorded edges")
            if not fields or not record["revision"].strip():
                raise ValueError(f"{name}: missing inventory or revision")
            result[name] = (record["revision"], digest, fields)
    if not result:
        raise ValueError(f"{path}: empty map set")
    return result, mechanisms


def compare(before, after):
    """Preserve both explanations so changed claims remain reviewable."""
    if before.keys() != after.keys():
        raise ValueError(f"Different map sets: {sorted(before.keys() ^ after.keys())}")
    if len({item[0] for item in after.values()}) != 1:
        raise ValueError("Current reports must use one compiler revision")
    changes, maps = [], {}
    for name in sorted(before):
        old_rev, old_hash, old = before[name]
        revision, digest, new = after[name]
        counts = Counter(state for state, _ in new.values())
        partial = Counter(kind for (kind, _), (state, _) in new.items() if state=="Partial")
        for kind, field in sorted(old.keys() | new.keys()):
            prior, why = old.get((kind, field), ("Absent", ""))
            current, reason = new.get((kind, field), ("Absent", ""))
            if (prior, why) != (current, reason):
                changes.append(dict(map=name, kind=kind, field=field, before=prior,
                                    after=current, previous_reason=why, reason=reason))
        maps[name] = dict(previous_revision=old_rev, previous_sha256=old_hash,
                          revision=revision, sha256=digest, states=dict(counts),
                          partial_by_type=dict(partial), missing=len(old.keys()-new.keys()),
                          added=len(new.keys()-old.keys()))
    return dict(evidence="static compiler reports", maps=maps, changes=changes)


def _layer_upgrade(key, old, new, fields):
    """Report superseded guards separately. Packed checks still inspect their writers."""
    state, kind, path, owner = key
    if old[key] != 1 or (state, kind) not in {("GuardedClaim48", "Control"), ("DirectClaim48", "Dialog")}:
        return False
    if kind == "Dialog":
        owner = path
    if ("[" in owner or new["ScalarWidgetFactory", "Dialog", owner, ""] != 1
            or new["WidgetPreflight", "Dialog", owner, "-"] != 1
            or fields.get(("Dialog", owner), (None,))[0] != "Supported"):
        return False
    def rows(mechanism, name):
        return [k[3] for k,n in new.items() if k[0] == mechanism and k[2] == name for _ in range(n)]
    if len(rows("RegisteredWindow49", owner)) != 1:
        return False
    layers = [k[2] for k in new if k[0] == "LayerRow50" and k[3].split("\t")[0] == owner]
    if not layers or kind == "Control" and path not in layers:
        return False
    for target in layers:
        if (fields.get(("Control", target), (None,))[0] != "Supported"
                or new["DirectClaim48", "Control", target, ""] != 1
                or new["WidgetPreflight", "Control", target, owner] != 1):
            return False
        for mechanism in ("LayerRow50", "RegisteredControl49"):
            records = rows(mechanism, target)
            if len(records) != 1 or records[0].split("\t")[0] != owner:
                return False
    return True


def _scalar_upgrade(key, old, new, fields):
    """Match the same stamped widget and a complete independently owned factory.

    This compares report evidence only. Both archive gates additionally
    verify the previous assignment against the actual packed Galaxy.
    """
    state, kind, path, owner = key
    if ((state,owner)!=("DirectClaim48","") or kind not in {"Control","Dialog"} or "[" in path or old[key]!=1
            or fields.get((kind,path), (None,))[0]!="Supported"):
        return False

    def unique(tag, role, field):
        matches = [(k[3],n) for k,n in new.items() if k[:3]==(tag,role,field) and n]
        return matches[0][0] if len(matches)==1 and matches[0][1]==1 else None

    def _owned_child(path,parent):
        if "[" in path or fields.get(("Control",path),(None,))[0]!="Supported":
            return False
        registration = (unique("RegisteredControl49","Control",path) or "").split("\t")
        return (len(registration)==3 and registration[0]==parent and
                registration[1].startswith("c_triggerControlType") and bool(registration[2]) and
                unique("OwnedPosition","Control",path)=="" and
                unique("ScalarWidgetFactory","Control",path)=="" and
                unique("ScalarWidgetFactory","Dialog",parent)=="" and
                unique("WidgetPreflight","Dialog",parent)=="-" and
                bool(unique("RegisteredWindow49","Dialog",parent)))

    if kind == "Dialog":
        # A rebuilt window needs a complete set of independently verified
        # children. The archive gate still checks the original dialog writer.
        children = {field for (tag,role,field,target),n in new.items()
                    if n and role=="Control" and tag in {"WidgetPreflight","DelayedFactory48"}
                    and target==path}
        return (unique("WidgetPreflight",kind,path)=="-" and
                unique("ScalarWidgetFactory",kind,path)=="" and
                bool(unique("RegisteredWindow49",kind,path)) and bool(children) and
                all(unique("DelayedFactory48","Control",child)==path and
                    unique("WidgetPreflight","Control",child)==path and
                    _owned_child(child,path) for child in children))

    parent = unique("WidgetPreflight",kind,path)
    if (not parent or parent=="-" or "[" in parent or parent==path or
            fields.get(("Dialog",parent),(None,))[0]!="Supported"):
        return False
    return _owned_child(path,parent)


def compare_files(baseline, current):
    """Compare exact paths, preserving both concrete slots and array projections."""
    prior_skips, current_skips = {}, {}
    before, previous = read_evidence(baseline, prior_skips)
    after, latest = read_evidence(current, current_skips)
    result = compare(before, after)
    result["ui_changes"] = []
    for name, summary in result["maps"].items():
        old, new = previous[name], latest[name]
        # An excluded external is not counted among inventoried fields. Its
        # disappearance alone does not demonstrate that it became portable.
        summary["external_skipped"] = current_skips.get(name, [])
        known = {field for _,field in after[name][2]}
        known.update(item["field"] for item in summary["external_skipped"])
        summary["external_unaccounted"] = [item for item in prior_skips.get(name, [])
                                           if item["field"] not in known]
        # A new warning is a regression signal. Resolving a warning must
        # never be counted as losing an existing restoration mechanism.
        removed, added = old-new, new-old
        migrated = {k:"LayerRow50" for k in removed if _layer_upgrade(k, old, new, after[name][2])}
        migrated.update({k:"ScalarWidgetFactory" for k in removed
                         if _scalar_upgrade(k, old, new, after[name][2])})
        summary["ui_removed"] = sum(n for k,n in removed.items() if k[0] != "OverlayReview48")
        summary["ui_migrated"] = len(migrated)
        summary["ui_lost"] = summary["ui_removed"] - summary["ui_migrated"]
        summary["ui_added"] = sum(n for k,n in added.items() if k[0] != "OverlayReview48")
        summary["ui_review_added"] = sum(n for k,n in added.items() if k[0] == "OverlayReview48")
        for key in sorted(old.keys() | new.keys()):
            if old[key] == new[key]:
                continue
            mechanism, kind, path, owner = key
            result["ui_changes"].append(dict(map=name, mechanism=mechanism, kind=kind,
                                             path=path, owner=owner, before=old[key], after=new[key],
                                             migrated_to=migrated.get(key)))
    return result


def review_counts(result, *, require_full=False):
    """Separate residual coverage gaps from regressions in the new build."""
    reasons = Counter()
    for row in result["maps"].values():
        for key in ("missing", "ui_lost", "ui_review_added"):
            reasons[key] += row[key]
        reasons["external_unaccounted"] += len(row.get("external_unaccounted", ()))
        if require_full:
            reasons["external_skipped"] += len(row.get("external_skipped", ()))
            reasons["Partial"] += row["states"].get("Partial", 0)
        for state in ("Blocked", "Unsupported", "Unstable"):
            reasons[state] += row["states"].get(state, 0)
    reasons["regressed_to_partial"] = sum(
        item["before"]=="Supported" and item["after"]=="Partial" for item in result["changes"]
    )
    return +reasons


def needs_review(result, *, require_full=False):
    return bool(review_counts(result, require_full=require_full))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("current", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--require-full", action="store_true",
                        help="Also fail on any remaining Partial or skipped library field")
    args = parser.parse_args()
    result = compare_files(args.baseline, args.current)
    args.output.write_text(json.dumps(result, indent=2, ensure_ascii=False)+"\n", encoding="utf8")
    for name, row in result["maps"].items():
        print(name, row["states"], "missing", row["missing"], "added", row["added"],
              "UI lost", row["ui_lost"], "UI added", row["ui_added"])
    if args.require_full:
        remaining = sum(row["states"].get("Partial", 0) for row in result["maps"].values())
        print("Remaining Partial", remaining)
        for label in ("external_skipped", "external_unaccounted"):
            print(label, sum(len(row[label]) for row in result["maps"].values()))
    reasons = review_counts(result, require_full=args.require_full)
    if reasons:
        raise SystemExit("Coverage check failed (" + ", ".join(f"{k}={v}" for k,v in reasons.items()) + ")")


if __name__ == "__main__":
    main()
