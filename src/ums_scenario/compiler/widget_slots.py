"""One ownership decision for capture, preparation and animation dispatch."""
from dataclasses import dataclass

from ..source import shape


@dataclass(frozen=True)
class WidgetSlot:
    """Runtime identity of a registered field. An absent slot never exposes an ID."""

    kind: str
    parent: str = ""
    branches: int = 0
    borrowed: bool = False
    replay_parent: str = ""

    def owns(self, key, handle):
        if self.parent:
            return f"UMSL48_OwnsChild({key},{handle},{self.parent})"
        control = str(self.kind == "Control").lower()
        return f"UMSL47_Owns({key},{control},{handle})"

    def guard(self, statement, handle, save):
        phase = str(save).lower()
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
