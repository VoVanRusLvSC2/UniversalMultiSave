"""Preserve an overwritten UI handle without duplicating constructor effects."""
from ums_scenario.analysis.overwritten_controls import retain_controls

source = """// 😀
int gv_check;
void Init(){
    DialogCreate(1,2,3,4,5,false);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeCheckBox);
    gv_check=DialogControlLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeCheckBox);
    gv_check=DialogControlLastCreated();
}
"""


def retain(script, extra=""):
    files = {"panel.galaxy": script}
    retain_controls(files, extra)
    return files["panel.galaxy"]


result = retain(source)
assert retain_controls({}, source) == result
assert retain_controls({"other": source}, source) == source
key = result.split("int ")[2].split(";")[0]
assert key.startswith("gv_umsRetained48_")
assert result.replace(" int " + key + ";", "").replace(key, "gv_check") == source
assert result.rindex("gv_check=") > result.index(key + "=")
assert retain(result) == result
assert retain(source, key) == source
assert retain(source, "Read(gv_check);") == source
for effect in ("Wait(1.0,0);", "Store(gv_check);", "Other();", "if(true){return;}"):
    script = source.replace("LastCreated();", "LastCreated();" + effect, 1)
    assert retain(script) == script
for script in (source.replace("void Init(){", "void Init(){int gv_check;"),
               source.replace("DialogLastCreated(),c_triggerControlTypeButton", "gv_check,c_triggerControlTypeButton"),
               source.replace("DialogLastCreated()", "Other()")):
    assert retain(script) == script
print("PASS overwritten control has distinct storage only across independent stock constructors")

# Recover both syntax trees, then simulate stale evidence for the last
# include. The earlier edit must still be private to the compiler.
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.native import core

other = source.replace("gv_check", "gv_option").replace("Init()", "Setup()")
files = {"a.galaxy": source, "b.galaxy": other}
before = files.copy()


def stale(text):
    tree = index(text)
    if text != other:
        return tree
    (field, decl, offset), = tree["widgets"]["overwrittenClaims"]
    return dict(tree, widgets=dict(tree["widgets"], overwrittenClaims=[[field, decl, offset + 1]]))


try:
    core.retain_controls(files, "", stale)
except ValueError as exc:
    assert "gv_option" in str(exc), exc
else:
    raise AssertionError("Invalid source coordinates accepted")
assert files == before
retain_controls(files, "")
assert files["a.galaxy"] == result
assert files["b.galaxy"] == retain(other)
print("PASS stale evidence in a later include leaves every source unchanged")
