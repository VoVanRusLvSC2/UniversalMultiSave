"""Compile non-owning references after their owning arrays have been replayed."""
from dataclasses import dataclass
from math import prod

from ..presentation import binding_key
from ..templates import galaxy


@dataclass(frozen=True)
class Selection:
    target: str
    dimensions: tuple
    parent: str | None

    @property
    def size(self):
        return prod(int(size) for _, size in self.dimensions)

    def transfer(self, action, field, loops, key_line, checks, conflicts):
        if action not in ("Save", "Prepare"):
            return ""
        cell = self.target
        if cell.split("[", 1)[0] in conflicts:
            cell = "@global@" + cell
        for j, (index, _) in enumerate(self.dimensions):
            cell = cell.replace("[" + index + "]", f"[slot{j}]")
        if action == "Save":
            for i, size in loops:
                checks.append(f"        {i}=0; while ({i}<{size}) {{")
            checks.extend([key_line, f'        if (!UMSF48_CheckSelection(k,UMS_LoadInt(k+"Alias"),{self.size})) {{ DataTableSetString(true,"UMS.Block","Invalid selection slot "+k); return false; }}'])
            for i, _ in reversed(loops):
                checks.append(f"        {i}+=1; }}")
            return self.capture(field, cell)
        return self.restore(field, cell)

    def capture(self, field, cell):
        # The first match is canonical. A terminal key also guards against truncated
        # snapshots. On rollback all of those slots must still agree.
        begin = " ".join(f"slot{j}=0; while (slot{j}<{size}) {{"
                         for j, (_, size) in enumerate(self.dimensions))
        end = " ".join(f"slot{j}+=1; }}" for j in reversed(range(len(self.dimensions))))
        return render("SelectionCapture48", field=field, cell=cell, begin=begin, end=end)

    def restore(self, field, cell):
        owner = ""
        if self.parent:
            key = '"' + binding_key(self.target, "Control") + '"'
            key += "".join(f'+"_"+IntToString(slot{j})' for j in range(len(self.dimensions)))
            # A selection has its own indices. Only decoded owner slots belong
            # in the dialog projection, including swapped dimensions.
            parent = self.parent.replace("[i", "[slot")
            owner = f" || !UMSF48_SelectionOwner({key},{cell},{parent})"
        decode = " ".join(f"slot{j}=p%{size}; p=p/{size};"
                          for j, (_, size) in reversed(list(enumerate(self.dimensions))))
        return render("SelectionRestore48", field=field, cell=cell, owner=owner,
                      decode=decode, size=str(self.size))


def render(template, **values):
    body = " ".join(line.strip() for line in galaxy(template).splitlines())
    for name, value in values.items():
        body = body.replace("@" + name, value)
    return body


def compile_selections(aliases, links, lines, report):
    if not aliases:
        return {}
    plans = {path: Selection(target, tuple(dims), links.get(target))
             for path, (target, dims) in sorted(aliases.items())}
    lines.append(galaxy("Selection48"))
    if any(plan.parent for plan in plans.values()):
        lines.append(galaxy("SelectionOwner48"))
    for path, plan in plans.items():
        report.append(f"SelectionBinding48\t{path}\t{plan.target}\t{plan.parent or '-'}")
    return plans
