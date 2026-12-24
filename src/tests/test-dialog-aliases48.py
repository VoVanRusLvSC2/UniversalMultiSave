"""Resolve function-local window handles without copying native runtime IDs."""
from widget_vm48 import widget_vm, install
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate
source="""int[6] gv_win;
int[9] gv_item;
void Item(int kind, int owner){
    DialogControlCreate(owner,kind);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),20,40);
}
void Setup(int width){
    DialogCreate(width,20,c_anchorCenter,0,0,false);
    gv_win[1]=DialogLastCreated();
    DialogCreate(width,20,c_anchorCenter,0,0,false);
    gv_win[5]=DialogLastCreated();
}
void Build(int i){
    int local;
    local=gv_win[5];
    Item(c_triggerControlTypeButton,local);
    gv_item[i]=DialogControlLastCreated();
}
"""

def check(program, expected):
    tree = index(program)
    assert not tree["errors"]
    code, report = generate(program, [], [], expanded=True)
    links = [line.split("\t")[2:] for line in report.splitlines()
             if line.startswith("LiveOwnerCheck\t")]
    assert len(links) == len(expected) and dict(links) == expected, links
    stream = list(tokens(code))
    assert verify_live_owners(stream, pairs(stream), report.splitlines()) == len(expected)
    for child, parent in links:
        assert code.count(f"UMSF48_LiveOwner(k,{child},{parent},") == 3


expected = {"gv_item[i0]": "gv_win[5]"}
check(source, expected)
direct = source.replace("Item(c_triggerControlTypeButton,local);\n    gv_item[i]=DialogControlLastCreated();",
                        "gv_item[i]=DialogControlCreate(local,c_triggerControlTypeButton);")
assert direct != source
check(direct, expected)
check(source.replace("int local;\n    local=", "int local="), expected)
check(source.replace("int local;", "int local=c_invalidDialogId;"), expected)

# Multiple fixed windows may share a declaration. Match the exact creation
# site, never the first slot or the loop variable in the child field.
fixed = source.replace("void Setup(int width){","void Setup(int width,int i){").replace(
    "}\nvoid Build(int i){\n    int local;\n    local=gv_win[5];", "").replace(
    "Item(c_triggerControlTypeButton,local);","Item(c_triggerControlTypeButton,DialogLastCreated());")
check(fixed, expected)
check(fixed.replace("gv_win[5]=", "gv_win[2]="), {"gv_item[i0]":"gv_win[2]"})
check(fixed.replace("gv_win[1]=", "gv_win[5]="), {})
check(fixed.replace("gv_win[1]=", "gv_win[i]="), {})
check(fixed.replace("    Item(", "    Wait(1,c_timeGame); Item("), {})

# The same local name inside two different scopes must not merge two parents.
second = source[source.index("void Build"):].replace("Build", "Other").replace(
    "gv_item", "gv_other").replace("[5]", "[1]")
check(source+"int[9] gv_other;\n"+second, {**expected, "gv_other[i0]": "gv_win[1]"})
check(source+second.replace("gv_other", "gv_item"), {})

for invalid in (
    source.replace("local=gv_win[5];", "if(i>2){local=gv_win[5];}"),
    source.replace("local=gv_win[5];", "local=gv_win[i];"),
    source.replace("local=gv_win[5];", "local=gv_win[5];local+=1;"),
    source.replace("local=gv_win[5];", "local=gv_win[5];if(i>2){local=gv_win[1];}"),
    source.replace("gv_win[5]", "gv_win[6]"),
    source.replace("gv_win[1]=", "gv_win[5]="),
    source.replace("gv_win[1]=", "gv_win[width]="),
    source.replace("int local;", "int local;int[6] gv_win;"),
    source.replace("local=gv_win[5];", "local=Other();"),
):
    check(invalid, {})

# A local may also take the same LastCreated result as a named global.
scalar = source.replace("int[6] gv_win;", "int gv_win;").replace(
    "    gv_win[1]=DialogLastCreated();", "").replace("gv_win[5]","gv_win")
single = {"gv_item[i0]": "gv_win"}
check(scalar, single)
same_site = scalar.replace("void Setup(int width){","void Setup(int width,int i){ int local;").replace(
    "}\nvoid Build(int i){\n    int local;\n    local=gv_win;", "    local=DialogLastCreated();")
check("// 🪐\n"+same_site, single)
check(same_site.replace("local=DialogLastCreated();","Wait(1,c_timeGame);local=DialogLastCreated();"), {})
print("PASS scoped dialog aliases, literal window cells, Unicode, dominance and ambiguous writers")

# Exercise the generated passes across sessions, including a build with
# identical declarations but a different literal parent. Native controls
# have fresh IDs, so the guard must compare current slots, not old handles.
def passes(program):
    code, _ = generate(program, [], [], expanded=True)
    for symbol in ("UMSF48_LiveOwner", "UMS_AutoSave", "UMS_AutoPrepareFields", "UMS_AutoCheckFields"):
        start = code.index(" "+symbol+"(")
        start = code.rfind("\n", 0, start)+1
        yield code[start:code.index("\n}",start)+2]


vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
vm.eval("""
let gv_win=[0,12,0,0,0,23],gv_item=[0,42,0,0,0,0,0,0,0];
let clicks=0, applied=0;
pictures.set(42,23);
function UMS_LoadString(k){return bank.get(k)}
function UMSX_Control(key,id,save){
 if(save)bank.set(key,clicks);else {applied++;clicks=bank.get(key)}
}
function check(v){if(!v)throw Error("alias restoration")}
""")
for body in passes(source):
    install(vm, body)
vm.eval("""
clicks=7;UMS_AutoSave();clicks=10;
gv_win[5]=77;gv_item[1]=99;pictures.clear();pictures.set(99,77);
""")
for body in passes(source.replace("local=gv_win[5]", "local=gv_win[1]")):
    install(vm, body)
vm.eval("""
check(!UMS_AutoCheckFields(false,true));
check(errors.pop()[1]==="Incompatible map field layout" && applied===0);
""")
for body in passes(source.replace("local", "cache")):
    install(vm, body)
vm.eval("""
check(UMS_AutoCheckFields(false,true));
UMS_AutoPrepareFields();check(applied===1 && clicks===7);
pictures.set(99,12);clicks=10;
check(!UMS_AutoCheckFields(false,true) && errors.pop()[0]==="UMS.Block");
UMS_AutoPrepareFields();
check(errors.pop()[0]==="UMS.VerifyError" && applied===1 && clicks===10);
""")
print("PASS changed owner invalidates the schema, renamed locals and fresh handles remain compatible")
