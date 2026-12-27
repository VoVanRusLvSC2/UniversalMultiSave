"""Window identity can survive writes to unrelated data without replaying them."""
from ums_scenario.frontend.recovery_ast import index


def owner(statement, declarations=''):
    source = """
int gv_host;
int gv_button;
void Store(bank b){ BODY }
void Build(){
    DialogCreate(200,100,c_anchorCenter,0,0,false);
    gv_host=DialogLastCreated();
    Store(BankLastCreated());
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_button=DialogControlLastCreated();
}
""".replace("BODY", statement)
    sites = index(declarations + source)["widgets"]["widgetOwners"]
    return next(parent for field,kind,parent in sites if field=="gv_button")


assert owner('BankValueSetFromInt(b,"a","b",1); BankSave(b);').startswith("#")
for unsafe in ('BankSave(b,0);','BankSave(Unknown());','Wait(1,0);',
               'DialogCreate(50,50,c_anchorTop,0,0,false); Wait(1,0);','Store(b);'):
    assert owner(unsafe)=="?", unsafe
print("PASS owner tracing across nested bank calls and unknown effects")


# Query arguments are visited recursively. A unit-valued bank read may
# dispatch another trigger and cannot share the scalar proof.
assert owner('BankExists("snapshot",1);').startswith("#")
assert owner('BankValueGetAsInt(b,"x",PlayerHandle(1));').startswith("#")
assert owner("PortraitSetTeamColor(PortraitLastCreated(),Color(0,0,0));").startswith("#")
assert owner("PlayerGroupLoopBegin(PlayerGroupActive());PlayerGroupLoopStep();PlayerGroupLoopEnd();").startswith("#")
for unsafe in ('BankValueGetAsUnit(b,"x","y",1,null,0.0);',
               'BankValueGetAsInt(b,"x",Opaque());',
               'BankValueGetAsInt(b,"x");', "PlayerGroupLoopStep(1);"):
    assert owner(unsafe) == "?", unsafe
assert owner("PlayerHandle(1);", "string PlayerHandle(int p){Wait(1,0);return \"\";}") == "?"
print("PASS scalar reads, player loops, portrait tint, nested calls and local shadows")
