from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index, verify_worker
from ums_scenario.presentation import binding_key
source="""struct Clock { int panel; int label; int seconds; };
Clock gv_clock;
void InitGlobals(){
    gv_clock.panel=c_invalidDialogId;
    gv_clock.label=c_invalidDialogControlId;
}
void Show(int secs, bool automatic) {
    gv_clock.seconds=secs;
    DialogCreate(70,50,c_anchorTop,0,0,true);
    gv_clock.panel=DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),60,40,c_anchorTop,0,0,TextTimeFormat(StringToText("<sec2/>"),secs),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Bold",PlayerGroupAll());
    gv_clock.label=DialogControlLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    if(automatic){Count();}
    if(gv_clock.seconds<10){
        libNtve_gf_SetDialogItemColor(gv_clock.label,Color(100,0,0),PlayerGroupAll());
        libNtve_gf_SetDialogItemStyle(gv_clock.label,"Urgent",PlayerGroupAll());
    }
}
void Count(){
    libNtve_gf_SetDialogItemText(gv_clock.label,TextTimeFormat(StringToText("<sec2/>"),gv_clock.seconds),PlayerGroupAll());
}
void Close(){UMSL47_HideDialog(gv_clock.panel);}
void UMSL47_HideDialog(int handleId) {
    if (handleId>0) { DialogSetVisible(handleId,PlayerGroupAll(),false); }
}
"""

key=binding_key("gv_clock.label","Control")
owner=binding_key("gv_clock.panel","Dialog")

def helpers(code):
    for name in ("Child"+key,"UI"+owner):
        body=code.split("void UMSX_"+name+"() {",1)[1]
        yield body.split("gv_clock.label=DialogControlLastCreated();",1)[0]

code,report=generate(source,[],[],expanded=True)
verify_worker(code)
assert not index(code)["errors"]
assert "ChildRebind\tControl\tgv_clock.label" in report
for body in helpers(code):
    assert "TextTimeFormat" not in body and "secs" not in body and "Count(" not in body
    assert 'StringToText("")' in body and '"Bold"' in body
assert 'UMSX_Control(k,gv_clock.label,true)' in code
assert 'UMSX_Control(k,gv_clock.label,false)' in code
for old,new in (("secs),Color","Next()),Color"),
                ("secs),Color","gv_clock.seconds),Color"),
                ("int secs","fixed secs"),
                ("false,2.0","true,2.0"),
                ("gv_clock.label=DialogControlLastCreated","Wait(1,c_timeGame);gv_clock.label=DialogControlLastCreated"),
                ('StringToText("<sec2/>")','DynamicText()')):
    changed=source.replace(old,new)
    assert changed!=source
    assert "ChildRebind\tControl\tgv_clock.label" not in generate(changed,[],[],expanded=True)[1],new
print("PASS record clock uses the saved caption without a caller frame or repeated effects")
