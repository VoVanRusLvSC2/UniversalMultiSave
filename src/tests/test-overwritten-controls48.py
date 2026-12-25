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
