"""Only proven SDK reads can sit inside setters before the new handle is published."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.catalog.dialog_effects import handoff_read_arities

# An SDK update can keep the number of operands but change a type.
assert not handoff_read_arities({"CatalogFieldValueGet":["string","int","int","string","int"]})
assert not handoff_read_arities({"UnitBehaviorGet":["string","int","int"]})
assert not handoff_read_arities({"FixedToInt":["fixed","fixed"],"PlayerGroupActive":["int"]})


source = """
int gv_image;
int gv_window;
unit gv_unit;
void Init(){
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_window=DialogLastCreated();
    DialogControlCreate(gv_window,c_triggerControlTypeImage);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupActive(),FixedToInt(2.0),100);
    libNtve_gf_SetDialogItemTooltip(DialogControlLastCreated(),
        StringExternal(CatalogFieldValueGet(c_gameCatalogBehavior,UnitBehaviorGet(gv_unit,0),"Name",1)),
        PlayerGroupAll());
    gv_image=DialogControlLastCreated();
}
"""


def controls(text):
    return [row for row in index(text)["widgets"]["widgetOwners"] if row[0]=="gv_image"]


assert controls(source)==[["gv_image","Control","gv_window"]], controls(source)
for bad in (
    source.replace("void Init()", "void Init(int PlayerGroupActive)"),
    source.replace("void Init(){", "void Init(){int UnitBehaviorGet;"),
    source.replace("gv_unit,0", "OtherUnit(),0"),
    source.replace("gv_unit,0", "gv_unit,Unknown()"),
    source.replace("PlayerGroupActive()", "PlayerGroupActive(1)"),
    source.replace("FixedToInt(2.0)", "RandomInt(0,1)"),
    source.replace("FixedToInt(2.0)", "FixedToInt()"),
    source.replace("gv_unit,0", "gv_unit"),
    source.replace("UnitBehaviorGet", "MyUnitBehaviorGet"),
    "playergroup PlayerGroupActive(){return PlayerGroupAll();}\n"+source,
    "int FixedToInt(fixed x){return 1;}\n"+source,
):
    assert not controls(bad), bad

# For an array both identity and the mapping to the parent slot matter.
indexed = (source.replace("int gv_image;", "int[8] gv_image;")
           .replace("int gv_window;", "int[4] gv_window;")
           .replace("Init(){","Init(int slot){")
           .replace("gv_window=", "gv_window[slot]=")
           .replace("Create(gv_window,", "Create(gv_window[slot],")
           .replace("gv_image=", "gv_image[slot]="))


def axis(text):
    return ["gv_image[]","gv_window[]",[0]] in index(text)["widgets"]["ownerIndices"]


assert axis(indexed)
for bad in (
    indexed.replace("gv_image[slot]=", "slot+=1;gv_image[slot]="),
    indexed.replace("gv_image[slot]=", "gv_image[1]="),
    indexed.replace("FixedToInt(2.0)", "ReadSlot(slot)").replace(
        "void Init", "int ReadSlot(int i){return i;} void Init"),
    indexed.replace("Init(int slot)", "Init()").replace("void Init", "int slot;void Init"),
    indexed.replace("PlayerGroupActive()", "UnknownGroup()"),
    indexed.replace("gv_image[slot]=", "slot=DialogControlLastCreated();gv_image[slot]="),
):
    assert not axis(bad), bad

# Scalar bank reads can be nested in authored formatters. Both direct
# operands and the formatter body must preserve the allocation cursor.
bank_source = 'bank gv_b; int ReadPrice(int i){return BankValueGetAsInt(gv_b,"p",IntToString(i));}\n'+source
price = bank_source.replace("FixedToInt(2.0)", "ReadPrice(3)")
assert controls(price)==controls(source)
assert controls(price.replace("ReadPrice(3)",'BankValueGetAsInt(gv_b,"p",IntToString(1))'))==controls(source)
assert not handoff_read_arities({"BankValueGetAsInt":["int","int","string","string"]})
for bad in (
    price.replace("IntToString(i)", "IntToString(Unknown())"),
    price.replace("IntToString(i)", "IntToString(i,i)"),
    price.replace("BankValueGetAsInt", "BankValueRestoreUnit"),
    price.replace("gv_b,\"p\",", "gv_b,"),
    price.replace("ReadPrice(3)", "ReadPrice(Unknown())"),
    "int BankValueGetAsInt(bank b,string s,string k){return 1;}\n"+price,
):
    assert not controls(bad), bad
