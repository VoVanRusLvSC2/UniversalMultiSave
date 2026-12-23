"""Reject omitted, swapped or merely declared UI restore functions."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import dialog_callbacks, verify

callbacks=dialog_callbacks(["DialogLifetime\tDialog\tgv_panel", "ChildRebind\tControl\tgv_button"])
a,b=sorted(callbacks)
stub=f"void {a}() {{ Run(); }} void {b}() {{ Run(); }}"
prepare="void UMS_AutoPrepareFields() { "+a+"(); "+b+"(); }"
assert not verify(stub+prepare,callbacks)
for broken in (stub, stub+stub+prepare, stub+prepare.replace(a,b),
               stub.replace("Run();","")+prepare,stub+prepare.replace("Prepare","Save"),
               stub+prepare.replace(a+"();",f'Print("{a}();"); /* {a}(); */'),
               f"void {a}();void {b}();"+prepare):
    try:
        verify(broken,callbacks)
    except ValueError:
        continue
    raise AssertionError(broken)
print("PASS packed dialog callback inventory checks stable keys, definitions and prepare references")
