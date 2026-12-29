"""Compile non-owning references after their owning arrays have been replayed."""
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from math import prod

from ..native import core
from ..presentation import binding_key
from ..templates import galaxy
from ..source import shape


@dataclass(frozen=True)
class Selection:
    target: str
    dimensions: tuple
    parent: str | None
    native: str | None = field(default=None, repr=False)

    dialog: bool = field(default=False, repr=False)

    # Keep this frozen dataclass in the UMS12 schema signature. The values
    # used for capture, reconstruction and peer checks are compiled in Rust.
    def target_check(self):
        return core.selection_target(self)

    def transfer(self, action, field, loops, key_line, checks, conflicts):
        code, guards = core.selection_transfer(self, action, field, loops, key_line, conflicts)
        checks.extend(guards)
        return code


def compile_selections(aliases, links, lines, report, raw, pages=None):
    if not aliases and not pages:
        return {}
    plans = {path: Selection(target, tuple(dims), links.get(target), raw.get(target))
             for path, (target, dims) in sorted(aliases.items())}
    for path, (target, dims) in sorted((pages or {}).items()):
        plans[path] = Selection(target, tuple(dims), None, dialog=True)
    lines.append(galaxy("Selection48"))
    if any(plan.parent for plan in plans.values()):
        lines.append(galaxy("SelectionOwner48"))
    for plan in sorted(set(plans.values()), key=lambda item: item.target):
        if plan.native or plan.dialog:
            lines.append(plan.target_check())
    for path, plan in plans.items():
        if plan.dialog:
            report.append(f"DialogSelection50\t{path}\t{plan.target}\t-")
            continue
        report.append(f"SelectionBinding48\t{path}\t{plan.target}\t{plan.parent or '-'}")
    return plans


def linked_constructors(tree, owners, dimensions, raw, aliases, builders):
    """Allow a new ID only after all of its consumers can be rebound.

    A selection decodes after the owning cells. Relative layout resolves
    later still. Start at recoverable leaves and work toward the anchors.
    Cycles without a proven leaf stay on the existing-handle path.
    """
    facts = tree.get("widgets") or {}
    sites = facts.get("widgetOwners", ())
    writers = Counter(name for name, _, _ in sites)
    paths = {shape(path): path for path in owners}
    selected = {shape(dest): src for dest, (src, _) in aliases.items()}
    anchors = defaultdict(set)
    for site, host in facts.get("relativeControls", ()):
        anchors[site].add(paths.get(host))
    # A host read after the assignment can span two windows. Both
    # endpoints still require independent owner checks and equal cell axes.
    named = {(index, host) for index, host in facts.get("namedAnchors", ())}
    pending = {}
    from ..analysis.fixed_meters import fixed_links
    fixed = fixed_links(facts, owners, dimensions)
    for site, kind, axes, (children, copies) in facts.get("linkedControls", ()):
        name, role, _ = sites[site]
        path = paths.get(name)
        # A scalar anchor has no selectors. Admit it only for relative
        # placement, never as an unindexed source of a selected array cell.
        if path and not dimensions[path] and children and not copies and all(part.isidentifier() for part in path.split(".")):
            axes = ()
        if (role != "Control" or not path or writers[name] != 1
                or owners[path] in builders or axes is None or len(axes) != len(dimensions[path])
                or not (children or copies)):
            continue
        if any(selected.get(dest) != path for dest in copies):
            continue
        dependents = {paths.get(sites[index][0]) for index in children}
        # A wider consumer can still use absolute positions outside a
        # shorter anchor array. Never index the host from the child's loop.
        def compatible(index):
            other = paths.get(sites[index][0])
            if not other:
                return False
            if dimensions[other] == dimensions[path] or (index,name) in fixed:
                return True
            return ((index,name) in named and len(dimensions[other]) == len(dimensions[path]) == 1
                    and all(axis == "i0" and str(size).isdecimal() and int(size)>0
                            for field in (other,path) for axis,size in dimensions[field]))
        if (not all(compatible(index) for index in children)
                or any(other is None or (dimensions[other] != dimensions[path] and (site,shape(other)) not in fixed) for other in anchors[site])):
            continue
        if any(owners[other] != owners[path] for other in anchors[site]):
            continue
        if any(owners[paths[sites[index][0]]] != owners[path] and (index, name) not in named
               for index in children):
            continue
        if (kind == "c_triggerControlTypeProgressBar" and dimensions[path]
                and not dimensions.get(owners[path]) and not any(p == path for p, _ in fixed.values())):
            continue
        pending[path] = kind, dependents
    while pending:
        ready = [path for path, (_, children) in pending.items() if children.issubset(raw)]
        if not ready:
            break
        for path in ready:
            raw[path] = pending.pop(path)[0]

    # Admission is bottom-up. A rejected host must also retract the
    # scalar caption that provisionally qualified through its meter.
    if fixed:
        edges = [(paths[sites[site][0]], paths[target]) for site, target in fixed]
        while True:
            dangling = {child for child, host in edges if child in raw and host not in raw}
            if not dangling:
                break
            for child in dangling:
                del raw[child]


def dialog_pages(source, rows, windows, excluded, report, reserved=()):
    """Snapshot a reference to a page only when the owner has a Live slot scan."""
    from ..frontend.recovery_ast import control_origins
    dialogs = {path.split("[")[0]: (path, dims) for path, kind, dims in rows
               if kind == "Dialog" and "." not in path}
    if not any(path in windows and dims for path, dims in dialogs.values()):
        return {}
    result = {}
    # GUI exports can erase the type of the selected slot. Derive it from
    # the proven dialog array, never from the destination's spelling.
    candidates = dict(dialogs)
    ints = {path: i for i,(path,kind,_) in enumerate(rows)
            if kind=="int" and "." not in path and path not in reserved}
    for path,i in ints.items():
        candidates[path.split("[")[0]] = path, rows[i][2]
    uses = {}
    links = control_origins(source, candidates, excluded, dialog=True, page_uses=uses)
    for dest, src in sorted(links.items()):
        if src not in dialogs or (dest not in dialogs and dest not in uses):
            continue
        path = candidates[dest][0]
        target, dims = dialogs[src]
        old = (f"Supported\tint\t{path}\tTyped checkpoint value" if path in ints else
               f"Partial\tDialog\t{path}\tExisting window")
        if target not in windows or path in windows or old not in report:
            continue
        if not dims or any(not str(size).isdecimal() or int(size)<=0 for _, size in dims):
            continue
        if prod(int(size) for _, size in dims) >= 2147483647:
            continue
        if path in ints:
            rows[ints[path]] = path, "Dialog", candidates[dest][1]
        if dest in uses:
            report.append(f"PageUses50\t{path}\t{target}\t{','.join(uses[dest]) or '-'}")
        result[path] = target, dims
        report[report.index(old)] = (f"Partial\tDialog\t{path}\tPage reference into {target}. "
                                     "Slot and presence checked. Requires restored owner.")
    return result


def certify_selections(plans, rows, report, lines, stock_checks):
    """Only certify aliases whose complete effect set reached the owner's codec."""
    from ..parser.lexer import tokens
    from ..verification.window_art import _fingerprint

    dims = {field: axes for field, kind, axes in rows if kind in ("Control", "Dialog")}

    def readback(field, plan, owner, dialog, role):
        helper = core.selection_readback(plan, field, dims[field])
        if helper is None:
            return False
        key = binding_key(field, role)
        lines.append(helper)
        digest = _fingerprint([t.text for t in tokens(helper)])
        stock_checks.append(f'    if (!UMSF50_Selection{key}()) {{ DataTableSetString(true,"UMS.VerifyError","Selection mismatch "+"{key}"); return false; }}')
        report.append(f"SelectionReadback50\t{role}\t{field}\t{owner}\t{digest}")
        return True

    pages = {(r[1], r[2]) for r in (line.split("\t") for line in report) if r[0]=="PageUses50"}
    for field, plan in plans.items():
        if not plan.dialog or field not in dims:
            continue
        if not all(str(n).isdecimal() and int(n)>0 for _,n in dims[field]):
            continue
        if not readback(field, plan, plan.target, "-", "Dialog"):
            continue
        old = next((r for r in report if r.startswith(f"Partial\tDialog\t{field}\tPage reference ")), None)
        if old and (field, plan.target) in pages:
            report[report.index(old)] = (f"Supported\tDialog\t{field}\tPage reference into {plan.target}. "
                                          "Exact vacancy and full slot identity checked after layout. "
                                          "Window properties audited separately.")

    pending = {line.split("\t")[2]: i for i,line in enumerate(report)
               if line.startswith("Partial\tControl\t")}
    for row in report.copy():
        if not row.startswith("SelectionUse50\t"):
            continue
        _, _, field, owner, dialog = row.split("\t")
        plan = plans.get(field)
        if (not plan or plan.dialog or not plan.native or plan.target!=owner or plan.parent!=dialog
                or field not in pending or field not in dims):
            raise ValueError(f"Incomplete selection binding for {field}")
        if not readback(field, plan, owner, dialog, "Control"):
            continue
        report[pending[field]] = (f"Supported\tControl\t{field}\tSelection into {owner}. "
                                  "Vacancy, complete peer set, type and dialog checked after refresh.")
