"""Certify nullable external aliases only when all their consumers are readers."""
import json
from ..templates import galaxy


def prove(state, sources):
    candidates = {n: ids for n, ids in state.static_refs.items()
                  if ids and all(isinstance(i, int) for i in ids)}
    if not candidates or not state.library_graph.providers:
        return
    from ..frontend.recovery_ast import _worker_parser, _parser_input
    source = "\n".join([*state.library_graph.providers.values(), *sources])
    vm, _ = _worker_parser()
    observed = json.loads(vm.get("umsReadOnlyAreas")(_parser_input(source), json.dumps(sorted(candidates))) or "{}")
    for name, ids in candidates.items():
        if sorted(set(observed.get(name) or ())) == list(ids) and set(ids) <= set(state.region_ids):
            state.area_aliases.add(name)


def verdict(name, ids, report):
    report.append(f"RegionAlias50\tregion\t{name}\t" + ",".join(map(str, ids)))
    report.append(f"Supported\tregion\t{name}\tNullable placed alias, {len(ids)} targets, independent ID and offset readback")


def witness(name, ids, checks, key_line):
    # The ordinal is schema-dependent. A second lookup by editor ID prevents
    # a damaged ordinal from redirecting an offset to another valid target.
    cases = []
    matches = ['(mask==1 && UMS_LoadInt(k+"Origin")==1)']
    for slot, i in enumerate(ids, 2):
        cases.append(f'else if ({name}==RegionFromId({i})) {{ UMS_SaveInt(k+"Origin",{i+2}); }}')
        matches.append(f'(mask=={slot} && UMS_LoadInt(k+"Origin")=={i+2})')
    checks.extend([key_line, 'mask=UMS_LoadInt(k);',
                   'if (!(' + " || ".join(matches) + ')) { DataTableSetString(true,"UMS.Block","Invalid region identity "+k); return false; }'])
    return galaxy("AreaWitness50").strip().replace("@table", " ".join(cases)).replace("@field", name)
