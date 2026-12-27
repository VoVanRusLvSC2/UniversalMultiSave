"""Join closed AST rows with the actual slot bounds and template factories."""
from collections import defaultdict
from dataclasses import dataclass

from ..presentation import binding_key
from ..templates import galaxy


@dataclass(frozen=True)
class Column:
    field: str
    index: int
    kind: str
    anchor: int
    required: int

    def address(self):
        # The outer loop iterates the original owner axis, independently
        # of the active-seat permutation applied to control properties.
        key = binding_key(self.field, "Control")
        suffix = f'+"_{self.index}"' if self.index >= 0 else ""
        return f'"{key}"+"_"+IntToString(row50){suffix}'

    def render(self, host, root, columns, declared=True):
        panel = self.kind == "Panel"
        owner = "shell50" if panel else "root50"
        parent = host if panel else root.replace("i0]", "row50]")
        field = self.field.replace("[i0]", "[row50]").replace("[i1]", f"[{self.index}]")
        rel = columns[self.anchor].address() if self.anchor >= 0 else '""'
        return (galaxy("PanelRowStep50").strip().replace("@cell",self.address())
                .replace("@owner",owner).replace("@target",field).replace("@parent",parent)
                .replace("@kind","c_triggerControlType"+self.kind)
                .replace("@declared","true" if declared else "false")
                .replace("@relative",rel).replace("@required",str(self.required)))


def _path(name):
    return name.replace("[]","[i0]",1).replace("[]","[i1]",1)


def _required(effects):
    bits = {"Text":16,"Style":256,"ImageType":1024}
    return sum(bit for suffix, bit in bits.items() if "libNtve_gf_SetDialogItem"+suffix in effects)


def plan(facts, host, root, slots, fields):
    """No unclaimed columns, unknown dimensions or other siblings allowed."""
    columns = [Column(_path(name), index, kind, anchor, _required(effects))
               for name,index,kind,anchor,effects in facts]
    if not columns or columns[0] != Column(root, -1, "Panel", -1, 0):
        return
    bounds = {field:tuple(str(size) for _,size in axes) for field,t,axes in fields if t=="Control"}
    sizes = bounds.get(root, ())
    if len(sizes)!=1 or not sizes[0].isdecimal() or not 1<=int(sizes[0])<=256:
        return
    used = defaultdict(set)
    kinds = {}
    for i, col in enumerate(columns):
        dims = bounds.get(col.field, ())
        if (col.field not in slots or dims[:1]!=sizes or len(dims)!=(2 if col.index>=0 else 1)
                or col.index in used[col.field] or col.anchor>=i):
            return
        if col.index>=0 and (not dims[1].isdecimal() or not col.index<int(dims[1])<=128):
            return
        if i and (not slots[col.field].panel or slots[col.field].panel[:2] !=
                  (root,"c_triggerControlType"+col.kind)):
            return
        used[col.field].add(col.index)
        kinds[col.field] = col.kind
    # Match the exact order of the already verified preparation loops.
    children = [key for key,slot in slots.items() if slot.panel and slot.panel[0]==root]
    children.sort(key=lambda name: slots[name].ordinal)
    if [(c.field,c.index) for c in columns[1:]] != [
            (field,i) for field in children for i in sorted(used[field])]:
        return
    if not children or any(not used[field] for field in children):
        return
    steps = [col.render(host,root,columns) for col in columns]
    # Check every hole as well. A later write cannot turn a vacant element
    # into a valid saved sibling merely by reusing the numeric handle.
    for field in children:
        if len(bounds[field])==2:
            for index in sorted(set(range(int(bounds[field][1]))) - used[field]):
                hole = Column(field,index,kinds[field],-1,0)
                steps.append(hole.render(host,root,columns,False))
    code = (galaxy("PanelRows50").replace("@key",binding_key(host,"Dialog"))
            .replace("@size",sizes[0]).replace("@root",columns[0].address())
            .replace("// @cells","\n        ".join(steps)))
    return code, children
