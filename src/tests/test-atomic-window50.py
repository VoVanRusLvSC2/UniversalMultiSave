from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners

source = """
trigger gt_Init;
int gv_panel;
struct Example { int lv_score; };
Example gv_info;
int gv_second;
int gv_first;
void Build () {
    // Automatic Variable Declarations
    // Implementation
    DialogCreate(900, 150, c_anchorTop, 50, 0, true);
    DialogSetImageVisible(DialogLastCreated(), false);
    gv_panel = DialogLastCreated();
    DialogSetVisible(DialogLastCreated(), PlayerGroupAll(), true);
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(), 150, 40, c_anchorTop, -50, 25, StringExternal("Title"), ColorWithAlpha(0,0,0,0), false, 2.0);
    gv_first = DialogControlLastCreated();
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(), "Status", PlayerGroupAll());
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(), 200, 50, c_anchorCenter, 0, 40, IntToText(gv_info.lv_score), ColorWithAlpha(0,0,0,0), false, 2.0);
    gv_second = DialogControlLastCreated();
    DialogControlSetPositionRelative(gv_second, PlayerGroupAll(), c_anchorTop, gv_first, c_anchorTop, 0, 35);
    libNtve_gf_SetDialogItemStyle(gv_second, "StatusNumber", PlayerGroupAll());
}
bool Boot(bool testIt,bool runIt){
    if (!runIt) {return true;}
    Wait(0.1,c_timeGame);
    Build();
    return true;
}
void InitTrigger(){
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitMap(){InitTrigger();}
"""
code,report=generate(source,(),(),expanded=True)

def verify(text):
    stream = list(tokens(text))
    verify_live_owners(stream,pairs(stream),report.splitlines())

assert "AtomicWindow50\tDialog\tgv_panel\tgv_first,gv_second" in report
verify(code)
for old,new in (("if (!UMSF50_FamilySlot(", "if (!Missing("),
                ("!UMSF50_FamilySlot(", "!UMSF50_Family Slot("),
                ("gv_first=c_invalidDialogControlId;", "gv_first=0;"),
                ('record>0 &&', 'record>=0 &&'),
                ('gv_panel>0) { UMSX_Retire', 'gv_panel>1) { UMSX_Retire')):
    broken=code.replace(old,new)
    assert broken!=code
    try:
        verify(broken)
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS complete family and explicit vacancy verified in generated Galaxy")
for changed in (source.replace("Build();","Build(); Build();"),
                source.replace("gv_first = Dialog","Wait(1.0,c_timeGame); gv_first = Dialog"),
                source.replace("Build();","Build(); DialogDestroy(DialogLastCreated());"),
                source.replace("gv_second = Dialog","Unknown(); gv_second = Dialog"),
                source.replace("Build();","Build(); Read();")+"void Read(){Unknown(DialogLastCreated());}",
                source.replace("Build();","Build(); Unknown();"),
                source+"void Again(){Build();}"):
    assert changed!=source
    assert "AtomicWindow50\t" not in generate(changed,(),(),expanded=True)[1]
print("PASS ambiguous creation, borrowed cursors and yielding helpers rejected")
