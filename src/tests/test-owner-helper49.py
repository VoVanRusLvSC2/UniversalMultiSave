"""Window identity can survive writes to unrelated data without replaying them."""
from ums_scenario.frontend.recovery_ast import index


def owner(statement):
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
    sites = index(source)["widgets"]["widgetOwners"]
    return next(parent for field,kind,parent in sites if field=="gv_button")


assert owner('BankValueSetFromInt(b,"a","b",1); BankSave(b);').startswith("#")
for unsafe in ('BankSave(b,0);','BankSave(Unknown());','Wait(1,0);',
               'DialogCreate(50,50,c_anchorTop,0,0,false); Wait(1,0);','Store(b);'):
    assert owner(unsafe)=="?", unsafe
print("PASS owner tracing across nested bank calls and unknown effects")
