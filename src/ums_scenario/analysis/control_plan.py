"""Shared, fail-closed property and event checks for stock UI rollback.

A plan is scoped to one allocation route. Runtime sampling can cover missing
baselines only when that route also emits and verifies the matching codec.
"""
from dataclasses import dataclass


@dataclass(frozen=True)
class ControlPlan:
    path: str
    native: str
    makers: tuple
    writes: frozenset
    events: frozenset
    escapes: frozenset
    baseline: frozenset

    @classmethod
    def from_effects(cls, path, native, effects):
        makers, writes, events, escapes, baseline = effects
        return cls(path, native, tuple(makers), frozenset(writes), frozenset(events),
                   frozenset(escapes), frozenset(baseline))

    @property
    def kind(self):
        return self.native.removeprefix("c_triggerControlType")

    def routable(self, routes):
        return (len(self.makers)==1 and not self.escapes and
                all((self.path, fn) in routes for fn in self.events))

    def operations(self):
        return covered_operations(self.kind, list(self.makers), self.baseline)

    def missing(self, operations):
        return self.writes.difference(operations)

    def writable_sample_bits(self):
        """Upper bound for validating masks in the packed script report."""
        table = _SAMPLES.get(self.kind, {})
        return sum(table.get(op, 0) for op in self.writes)

    def sample_mask(self, operations):
        """Refuse partial samples. Every uncovered property needs a readback."""
        missing = self.missing(operations)
        if ("libNtve_gf_SetDialogItemTintColor" in missing and
                self.makers != ("libNtve_gf_CreateDialogItemImage",)):
            return 0
        # Only the stock button factory guarantees a standard image surface.
        # XML buttons and raw frame hooks can reject even a typed getter.
        if ("libNtve_gf_SetDialogItemImageType" in missing and
                self.makers != ("libNtve_gf_CreateDialogItemButton",)):
            return 0
        table = _SAMPLES.get(self.kind, {})
        if missing and missing <= table.keys():
            return sum(table[op] for op in missing)
        return 0


def registered_operations(kind, writes, baseline, allowed):
    """Registered controls add only the reads guaranteed by StockPosition."""
    operations = allowed(kind, ["libNtve_gf_CreateDialogItem"+kind], baseline)
    if kind == "EditBox":
        operations = {"DialogControlSetSize", "DialogControlSetPosition", "libNtve_gf_SetDialogItemEditorValue"}
    elif kind in {"Pulldown", "ListBox"}:
        from .list_plan import ALLOWED
        operations = ALLOWED | {"DialogControlFadeTransparency"}
    elif kind == "Image":
        # Registered stock images have a typed zero-reset path in UMSX_Properties.
        operations = operations | {"libNtve_gf_SetDialogItemRotation"}
    elif kind == "Button":
        operations = operations | {"DialogControlIsEnabled"}
    if "DialogControlSetFullDialog" not in writes:
        operations = operations | {"DialogControlGetWidth", "DialogControlGetHeight",
                                   "DialogControlGetOffsetX", "DialogControlGetOffsetY"}
    return operations


_LAYOUT = {"DialogControl" + op for op in (
    "SetSize", "SetPosition", "SetVisible", "SetEnabled", "IsVisible", "Destroy", "FadeTransparency")}
_JOURNAL = {"libNtve_gf_SetDialogItem" + op for op in (
    "Image", "Image2", "ImageType2", "Text", "Tooltip", "Color", "Desaturated")}


# Property types follow the SDK declarations. Restrict reads to stock
# controls with an observed matching setter. No template or string getters.
_SAMPLES = {
    # Label tint has its own HasC/C payload, outside the property bitset.
    "Label": {"libNtve_gf_SetDialogItemColor": 1},
    "Image": {"libNtve_gf_SetDialogItemDesaturationColor": 32768,
              "libNtve_gf_SetDialogItemTintColor": 524288},
    "Button": {"libNtve_gf_SetDialogItemImageType": 1024,
               "libNtve_gf_SetDialogItemAcceptMouse": 262144,
               "libNtve_gf_SetDialogItemAllowedMouseButtons": 8388608,
               "libNtve_gf_SetDialogItemClickOnDown": 16384},
}


def seat_meter(makers, writes, events, escapes=()):
    """Restrict the indexed codec to the complete stock progress surface."""
    required = {"DialogControlSetPosition", "DialogControlSetSize"} | {
        "libNtve_gf_SetDialogItem"+op for op in ("MinimumValue","MaximumValue","CurrentValue")}
    return (makers==["DialogControlCreate"] and not events and not escapes and
            required <= set(writes) <= required | {"DialogControlSetVisible","DialogControlSetEnabled"})


def covered_operations(kind, makers, baseline):
    if kind == "ProgressBar":
        # The stock range codec reads all three values, even before the
        # first update. Fill has no such getter and needs a proven seed.
        operations = {"libNtve_gf_SetDialogItem"+op for op in (
            "MinimumValue", "MaximumValue", "CurrentValue")}
        return _LAYOUT | operations | (set(baseline) & {"libNtve_gf_SetDialogItemFillColor"})
    if kind == "CheckBox":
        # The stock checkbox factory always seeds the typed Checked journal.
        return _LAYOUT | {"libNtve_gf_SetDialogItemChecked", "libNtve_gf_SetDialogItemTooltip"}
    allowed = _LAYOUT | _JOURNAL | {"DialogControlSetFullDialog"}
    if kind == "Image":
        allowed.discard("libNtve_gf_SetDialogItemText")
        if "libNtve_gf_SetDialogItemRotation" in baseline:
            allowed.add("libNtve_gf_SetDialogItemRotation")
    if kind == "Label" and "libNtve_gf_SetDialogItemColor" not in baseline:
        allowed.discard("libNtve_gf_SetDialogItemColor")
    if kind == "Label":
        allowed -= {"libNtve_gf_SetDialogItemImage", "libNtve_gf_SetDialogItemImage2"}
    if kind != "Button":
        allowed.discard("libNtve_gf_SetDialogItemImage2")
    # No safe getter exists for inherited overrides. Accept them only
    # when every constructor establishes an explicit all-seat baseline.
    allowed.update(set(baseline) & {"libNtve_gf_SetDialogItem" + op for op in (
        "ImageType", "Style", "RenderPriority", "DesaturationColor", "AcceptMouse", "Image2", "BackgroundVisible")})
    if makers == ["libNtve_gf_CreateDialogItemImage"]:
        # Stock image creation seeds both integers for all seats. The mod
        # records bit 2048 even for blend zero and reads the native value
        # back after applying it. Raw and template controls lack that seed.
        allowed.update({"libNtve_gf_SetDialogItemImageType", "libNtve_gf_SetDialogItemBlendMode"})
    return allowed


def retained_meter(plan):
    """Refresh loops can overwrite tooltip and value, never the source of the tint."""
    prefix = "libNtve_gf_SetDialogItem"
    range_ops = {prefix + op for op in ("CurrentValue", "MinimumValue", "MaximumValue")}
    seeded = range_ops | {prefix + "TintColor"}
    geometry = {"DialogControlSetPosition", "DialogControlSetSize"}
    return (plan.kind == "ProgressBar" and plan.makers == ("DialogControlCreate",)
            and not plan.events and not plan.escapes and seeded <= plan.baseline
            and seeded | geometry <= plan.writes <= seeded | geometry | {prefix + "Tooltip"})


# A raw progress bar has no implicit range contract. Every seat must
# receive all three numeric values before publishing the control.
METER_RANGE = frozenset("libNtve_gf_SetDialogItem"+op for op in (
    "MinimumValue", "MaximumValue", "CurrentValue"))
METER_SETUP = METER_RANGE | {"DialogControlSetPosition", "DialogControlSetSize"}
METER_ALLOWED = METER_SETUP | {"DialogControlSetVisible", "DialogControlSetEnabled"}


def projected_meter(plan):
    return (plan.kind=="ProgressBar" and "[" not in plan.path
            and plan.makers==("DialogControlCreate",) and not plan.events and not plan.escapes
            and METER_RANGE <= plan.baseline and METER_SETUP <= plan.writes <= METER_ALLOWED)
