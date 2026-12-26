"""A positioning call can read a new host without writing that host."""
from ums_scenario.frontend.recovery_ast import index


def proven(target="gv_icons[i]", group="gv_seats", ref="gv_hosts[i]", x="0", tail="", later="", tree_only=False):
    source = f"""
int[5] gv_icons;
int[5] gv_hosts;
int gv_window;
playergroup gv_seats;
void Build(){{
    int i;
    for (i=0;i<5;i+=1) {{
        DialogControlCreate(gv_window,c_triggerControlTypeImage);
        gv_icons[i]=DialogControlLastCreated();
        libNtve_gf_CreateDialogItemImage(gv_window,80,40,c_anchorTopLeft,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
        gv_hosts[i] = DialogControlLastCreated();
        DialogControlSetPositionRelative({target},{group},c_anchorCenter,{ref},c_anchorCenter,{x},0);
        {tail}
    }}
}}
void Move(){{{later}}}
"""
    tree = index(source)
    assert not tree["errors"]
    if tree_only:
        return tree
    w = tree["widgets"]
    return any(w["widgetOwners"][row[0]][0] == "gv_hosts[]" for row in w["linkedControls"])


cursor="PlayerGroupLoopCurrentDeprecated()"
move=f"DialogControlSetPositionRelative(gv_icons[{cursor}],gv_seats,c_anchorCenter,gv_hosts[{cursor}],c_anchorCenter,0,0);"
assert proven(later=move)
assert not proven(later=move.replace("gv_seats","Next()"))
assert not proven(later=move.replace(cursor,"IntLoopCurrent()",1))
assert proven()
assert not proven(target="gv_icons[Next()]")
assert not proven(group="GetSeats()")
assert not proven(ref="gv_hosts[0]")
assert not proven(target="gv_hosts[i]")
assert not proven(x="Offset()")
assert not proven(tail="Other(DialogControlLastCreated());")
print("PASS named positioning host and unsafe cursor consumers")

from ums_scenario.compiler.selections import linked_constructors


def allocator(tree, length=5, ready=True):
    child, host = "gv_icons[i0]", "gv_hosts[i0]"
    raw = {child:"c_triggerControlTypeImage"} if ready else {}
    linked_constructors(tree, {child:"gv_window",host:"gv_parent[i0]"},
                        {child:[("i0",5)],host:[("i0",length)]},raw,{},set())
    return raw.get(host)


tree=proven(later=move,tree_only=True)
assert allocator(tree)=="c_triggerControlTypeImage"
assert not allocator(tree,length=4)
assert not allocator(tree,ready=False)
assert not allocator(proven(later=move.replace("gv_seats","Next()"),tree_only=True))
print("PASS cross-window constructor needs a recoverable consumer and matching cell counts")
