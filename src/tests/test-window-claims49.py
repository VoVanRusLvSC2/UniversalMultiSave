"""Replayed bindings require their own original worker assignments."""
from ums_scenario.parser.lexer import tokens
from ums_scenario.verification.widget_factory import separate_window_claims

source = """
void UMSW_Run8(){
    a[2]=UMSL47_Claim("A"+"_"+IntToString(2),true,UMSL47_DialogControlLastCreated());
}
"""
replay = """
bool UMSW49_PrepareWindow8(bool a,bool b){
    a[2]=UMSL47_Claim("A"+"_"+IntToString(2),true,UMSL47_RegisterControl(child));
    return true;
}
"""


def inspect(script):
    return separate_window_claims(list(tokens(script)), {"8"})


assert inspect(source+replay).count("UMSL47_Claim")==1
for bad in (replay, source.replace("Run8","Run9")+replay,
            source+replay.replace("[2]", "[3]"), source+replay.replace("(2)", "(3)"),
            source+replay.replace("(child)", "(stale)"), source+replay.replace('"A"', '"B"')):
    try:
        inspect(bad)
    except ValueError:
        continue
    raise AssertionError(bad)
print("PASS worker and window replay coordinates")
