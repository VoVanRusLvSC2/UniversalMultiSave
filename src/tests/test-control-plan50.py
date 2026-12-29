"""Cross-route checks for immutable control plans and exact publication sets."""
from ums_scenario.analysis.control_plan import ControlPlan, registered_operations, covered_operations
from ums_scenario.analysis.object_registry import ObjectRegistry


def control(kind, writes=(), events=(), escapes=(), baseline=()):
    return ControlPlan.from_effects("slot", "c_triggerControlType"+kind,
                                    (["libNtve_gf_CreateDialogItem"+kind], writes, events, escapes, baseline))


for kind in ("Label", "Button", "Image", "CheckBox", "ProgressBar"):
    for operation in ("DialogControlSetVisible", "DialogControlSetEnabled",
                      "DialogControlSetPosition", "DialogControlSetSize", "DialogControlFadeTransparency"):
        plan = control(kind, [operation], ["Selected"])
        assert not plan.missing(plan.operations())
        assert not plan.routable({("other","Selected")})
        assert plan.routable({("slot","Selected")})
        assert not control(kind, escapes=["Opaque"]).routable(())
        assert control(kind, ["Opaque"]).missing(plan.operations()) == {"Opaque"}

tint = "libNtve_gf_SetDialogItemColor"
plan = control("Label", [tint])
assert plan.sample_mask(plan.operations()) == 1
assert not control("Label", [tint,"Unknown"]).sample_mask(plan.operations())
assert not control("Label", [tint],baseline=[tint]).missing(control("Label",baseline=[tint]).operations())
rotation = "libNtve_gf_SetDialogItemRotation"
image = control("Image", [rotation])
assert image.missing(image.operations()) == {rotation}
assert not image.missing(registered_operations(image.kind,image.writes,image.baseline,covered_operations))
assert "DialogControlGetWidth" not in registered_operations(
    "Image", ["DialogControlSetFullDialog"], (), covered_operations)

facts = dict(widgetOwners=[["slot","Control","panel"]]*2,
             registrations=[["slot","Control",10],["slot","Control",20]],
             controlEffects=[["slot",["Make"],[],[],[],[]]],
             rawControls=[[0,"Label"],[1,"Label"]])
def sequence(**kwargs):
    return ObjectRegistry({**facts,**kwargs}).sequence("slot","panel",[0,1],"Label")

assert sequence().routable(())
assert not sequence(registrations=[["slot","Control",10]]*2)
assert not sequence(invalidWrites=["slot"])
assert not sequence(widgetOwners=[["slot","Control","other"],["slot","Control","panel"]])
assert not sequence(rawControls=[[0,"Label"],[1,"Button"]])
assert not sequence(controlEffects=facts["controlEffects"]*2)
print("PASS property plans, independent event routes, stock sampling, exact publication sets")

# Two entries from the same site cannot establish a second writer, even
# when the literal columns and total number of entries look correct.
from ums_scenario.compiler.live_owners import raw_kinds
tree = {"widgets": {
    "widgetOwners": [("slots[]", "Control", "window")] * 2,
    "rawControls": [(0, "Button", ["0"], 15), (0, "Button", ["1"], 33)],
}}
args = (tree, {"slots[i0]": "window"}, {"slots[i0]": [("i0", 2)]})
assert not dict(raw_kinds(*args))
tree["widgets"]["rawControls"][1] = (1, "Button", ["1"], 33)
assert dict(raw_kinds(*args)) == {"slots[i0]": "Button"}
print("PASS distinct fixed columns require evidence for each physical writer")
