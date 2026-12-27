"""One ownership decision for capture, preparation and animation dispatch."""
from dataclasses import dataclass, replace

from ..source import shape


@dataclass(frozen=True)
class WidgetSlot:
    """Runtime identity of a registered field. An absent slot never exposes an ID."""

    kind: str
    parent: str = ""
    branches: int = 0
    borrowed: bool = False
    replay_parent: str = ""
    panel: tuple = ()
    ordinal: int = -1
    root_dialog: str = ""

    def owns(self, key, handle):
        if self.parent:
            return f"UMSL48_OwnsChild({key},{handle},{self.parent})"
        control = str(self.kind == "Control").lower()
        return f"UMSL47_Owns({key},{control},{handle})"

    def guard(self, statement, handle, save):
        phase = str(save).lower()
        if self.root_dialog:
            from ..presentation import binding_key
            key=binding_key(self.root_dialog,"Dialog")
            call=f'UMSP49_Root(k,{handle},"{key}",{self.root_dialog},{phase});'
            return call if save else f"{handle}="+call
        if self.panel:
            from ..presentation import binding_key
            parent,kind,layout=self.panel
            key=binding_key(parent,"Control")
            call=f'UMSP49_Transfer(k,{handle},"{key}"+"_"+IntToString(i0),{parent},{kind},{layout},{phase});'
            return call if save else f"{handle}="+call
        control = str(self.kind == "Control").lower()
        absent = (f"UMSL_Widget(k,0,0,true,{phase});" if self.parent
                  else f"UMSL47_Widget(k,0,{control},{phase});")
        if self.replay_parent and save:
            absent = f'UMS_SaveBool(k+"WasZero49",{handle}==0); ' + absent
        if self.replay_parent and not save:
            from ..templates import galaxy
            return (galaxy("BorrowedReplay49").replace("@child",handle)
                    .replace("@parent",self.replay_parent).replace("@restore",statement))
        return f"if ({self.owns('k',handle)}) {{ {statement} }} else {{ {absent} }}"

    def evidence(self, path):
        if self.parent:
            return f"GuardedClaim48\tControl\t{path}\t{self.parent}"
        if self.branches:
            return f"BranchClaim48\tControl\t{path}\t{self.branches}"
        tag = "BorrowedSlot48" if self.borrowed else "DirectClaim48"
        return f"{tag}\t{self.kind}\t{path}\tConstructor result with generation check"


def resolve_slots(rows, scripts, observed, isolated, gaps, scalar=()):
    """Resolve after literal expansion, before building separate transfer phases.

    Factories carry their own capture and rebuild checks. Their fades still
    need the same keyed predicate. Never infer ownership from a live ID.
    """
    result = {}
    replay = {member:owner for owner in scalar
              for member in scripts.scalar_widgets.get(owner, (None,None,()))[2]
              if member in scripts.borrowed_controls}
    for path, kind, _ in rows:
        if path in gaps:
            continue
        name = shape(path)
        if path in isolated:
            if kind == "Control" and name in scripts.direct_claims:
                result[path] = WidgetSlot(kind, parent=isolated[path])
            continue
        if path not in observed:
            continue
        borrowed = name in scripts.borrowed_controls
        branches = scripts.branch_claims.get(name, 0)
        if borrowed or branches or name in scripts.direct_claims or path in scripts.observed_cells:
            result[path] = WidgetSlot(kind, branches=branches, borrowed=borrowed, replay_parent=replay.get(name,""))
    return result


def bind_panels(rows, scripts, slots, conflicts, report):
    """Only reconnect matching, registered cells after their parent's transfer."""
    positions={path:(i,dims) for i,(path,t,dims) in enumerate(rows) if t=="Control"}
    plans={}
    siblings={}
    for path,slot in slots.items():
        data=getattr(scripts,"panel_templates",{}).get(shape(path))
        if not data or slot!=WidgetSlot("Control",borrowed=slot.borrowed) or not path.endswith(("[i0]","[i0][i1]")):
            continue
        owner,kind,layout,site,block,axis,last=data
        parent=owner.replace("[]","[i0]")
        if (slots.get(parent)!=WidgetSlot("Control") or path not in positions or parent not in positions
                or positions[parent][0]>=positions[path][0] or positions[parent][1]!=positions[path][1][:1]
                or parent.split("[")[0] in conflicts or path.split("[")[0] in conflicts):
            continue
        plans[path]=(parent,kind,layout)
        siblings.setdefault(parent,[]).append((site,path,block,axis,last))
    ranks={}
    for path,(parent,kind,layout) in plans.items():
        report.append(f"PanelRepair49\tControl\t{path}\t{parent}\t{kind}\t{layout}")
    for parent,entries in siblings.items():
        # Different branches and different axes have no common lexical order.
        entries.sort()
        if (len(entries)>1 and len({(row[2],row[3]) for row in entries})==1
                and all(left[-1]<right[0] for left,right in zip(entries,entries[1:]))):
            order=tuple(row[1] for row in entries)
            ranks.update({path:i for i,path in enumerate(order)})
            report.append(f"PanelOrder49\tControl\t{parent}\t{','.join(order)}")
    for path,spec in plans.items():
        slots[path]=replace(slots[path],panel=spec,ordinal=ranks.get(path,-1))
    for parent,entries in siblings.items():
        root=getattr(scripts,"panel_roots",{}).get(shape(parent))
        if not root:
            continue
        host,members=root
        if (host in conflicts or sorted(shape(row[1]) for row in entries)!=members
                or len(entries)>1 and not all(row[1] in ranks for row in entries)):
            continue
        slots[parent]=replace(slots[parent],root_dialog=host)
        report.append(f"PanelRoot49\tControl\t{parent}\t{host}")
    return plans


def order_panel_children(rows, slots):
    """Preserve unrelated transfer positions and order missing siblings by creation."""
    result=list(rows)
    groups={}
    for i,(path,_,_) in enumerate(rows):
        slot=slots.get(path)
        if slot and slot.ordinal>=0:
            groups.setdefault(slot.panel[0],[]).append((i,slot.ordinal))
    for group in groups.values():
        for (target,_), (source,_) in zip(group,sorted(group,key=lambda entry:entry[1])):
            result[target]=rows[source]
    return result


def panel_checks(rows, slots, checks, stock_checks, position_links):
    """Use the same coordinate loop for validation and live identity checks."""
    from ..analysis.ui_graph import grid_key
    from ..presentation import binding_key

    for path, kind, dims in rows:
        slot = slots.get(path)
        if not slot or not (slot.panel or slot.root_dialog):
            continue
        if slot.panel:
            parent, native, _ = slot.panel
            owner = grid_key(parent)
            root = owner if slots[parent].root_dialog else '""'
            panel = "false"
        else:
            parent = slot.root_dialog
            native = "c_triggerControlTypePanel"
            owner = '"' + binding_key(parent, "Dialog") + '"'
            root, panel = '""', "true"
        for axis, size in dims:
            position_links.append(f"    {axis}=0; while ({axis}<{size}) {{")
        position_links.append(f"    UMSP50_Index({grid_key(path)},{path},{owner},{parent},{native},{panel});")
        for axis, _ in reversed(dims):
            position_links.append(f"    {axis}+=1; }}")
        for output, call in (
            (checks, f"UMSP50_Record(k,{root},{panel})"),
            (stock_checks, f"UMSP50_Result(k,{path},{owner},{parent},{native},{panel})"),
        ):
            for axis, size in dims:
                output.append(f"        {axis}=0; while ({axis}<{size}) {{")
            output.append(f"        k={grid_key(path)};")
            args = ("0", "true") if output is checks else (path, "false")
            verify = f"UMSP50_Seats(k,{args[0]},{native},{args[1]})"
            output.append(f"        if (!{call} || !{verify}) {{ return false; }}")
            for axis, _ in reversed(dims):
                output.append(f"        {axis}+=1; }}")
