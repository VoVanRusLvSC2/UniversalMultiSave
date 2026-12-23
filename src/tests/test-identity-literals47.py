"""Identity discovery must honor Galaxy nodes and the placed-object manifest."""
from pathlib import Path
from tempfile import TemporaryDirectory
from ums_scenario.analysis.identities import identities

source = """
doodad placed = DoodadFromId(14);
bank profile = BankLoad(("Profile"), 1);
void test(int id, string name) {
    // BankLoad("Comment", 3);
    DoodadFromId(/* placed */ ((17)));
    DoodadFromId(9 + 1);
    DoodadFromId(18);
    DoodadFromId(id);
    BankLoad(/* first */ (("Profile_2")), id);
    BankLoad("Prefix" + name, id);
    BankLoad("UMS12Reserved", id);
    BankLoad("bad/name", id);
}
void UMS_Internal() { BankLoad("Private", 1); DoodadFromId(10); }
"""
with TemporaryDirectory() as tmp:
    root = Path(tmp)
    (root/"Objects").write_text('<Objects><ObjectDoodad Id="14"/><ObjectDoodad Id="17"/><ObjectDoodad Id="10"/></Objects>')
    assert identities([source],root)=={"bank":["Profile","Profile_2"],"doodad":[14,17]}
    assert identities([source+"}"],root)=={}
    assert identities([source],None)=={"bank":["Profile","Profile_2"]}
print("PASS direct literal identities in AST initializers and nested parentheses, rejecting expressions and undeclared objects")

from ums_scenario.compiler.frames import wait_schema
for joins in (True,False):
    handlers={1:("X","",1,{"doodad":1})}
    a=wait_schema(handlers,joins,[14,17])
    assert a==wait_schema(handlers,joins,(14,17))
    assert a!=wait_schema(handlers,joins,[10,14,17])
    assert a!=wait_schema(handlers,joins,[17,14])
    other={1:("X","",1,{"int":1})}
    assert wait_schema(other,joins)==wait_schema(other,joins,[14,17])
print("PASS wait schema binds placed doodad ordinals only for frames storing those handles")

constants = """
const string profile = ("MyProfile");
const int placed = 17;
string mutableName = "Mutable";
void Read(int player) {
    BankLoad(profile, player);
    BankLoad(mutableName, player);
    DoodadFromId((placed));
}
"""
with TemporaryDirectory() as tmp:
    root = Path(tmp)
    (root/"Objects").write_text('<Objects><ObjectDoodad Id="17"/></Objects>')
    assert identities([constants],root)=={"doodad":[17],"bank":["MyProfile"]}
    shadow=constants.replace("int player","int player, int placed, string profile")
    assert identities([shadow],root)=={}
    assert identities([constants.replace("const int placed", "int placed")],root)=={"bank":["MyProfile"]}
print("PASS typed literal constants resolve with no shadowing, dynamic names remain excluded")
