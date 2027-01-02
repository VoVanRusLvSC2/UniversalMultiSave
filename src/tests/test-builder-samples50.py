"""Only sampled stock constructors can certify a late tint on a builder array."""
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners

source = """
int gv_frame;
int[3] gv_banner;
void Build(int slot){
    DialogCreate(200,20,c_anchorCenter,0,0,false);
    gv_frame=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),100,20,c_anchorCenter,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_banner[slot]=DialogControlLastCreated();
}
void Alert(){
    libNtve_gf_SetDialogItemTintColor(gv_banner[1],Color(100,0,0),PlayerGroupAll());
}
"""
code,report=generate(source,[],[],expanded=True)

assert "Supported\tControl\tgv_banner[i0]" in report
assert "StockSample49\tControl\tgv_banner[i0]\tImage\t524288" in report
assert code.index("UMSF49_SampleLive(k,") < code.index("UMSX_Control(k,gv_banner[i0],true)")

def verify(script):
    stream=list(tokens(script))
    verify_live_owners(stream,pairs(stream),report.splitlines())

verify(code)
for token in ("UMSF49_SampleLive(k,", "UMSF49_SampleRecord(k,0,",
              "UMSF49_SampleRecord(k,gv_banner", "c_triggerControlPropertyTintColor,p"):
    damaged=code.replace(token,"Missing(",1) if token.endswith(",") else code.replace(token,"Changed",1)
    assert damaged != code
    try:
        verify(damaged)
    except ValueError:
        continue
    raise AssertionError(token)

for action in ("Foreign(gv_banner[1]);", "libNtve_gf_SetDialogItemStyle(gv_banner[1],1,PlayerGroupAll());"):
    altered=source.replace("void Alert(){","void Alert(){"+action)
    _, review=generate(altered,[],[],expanded=True)
    assert "StockSample49" not in review
    assert "Supported\tControl\tgv_banner[i0]" not in review
print("PASS projected tint proof, packed runtime, three phases and unknown effects")

# Stock buttons can change their image mode after the checkpoint. The
# constructor-provided mode is not necessarily the enum's zero member.
button = source.replace(
    next(line for line in source.splitlines() if 'CreateDialogItemImage' in line),
    '    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),100,20,c_anchorCenter,0,0,StringToText(""),StringToText(""),"");'
).replace('SetDialogItemTintColor(gv_banner[1],Color(100,0,0)', 'SetDialogItemImageType(gv_banner[1],c_triggerImageTypeEndCap')
code,report=generate(button,[],[],expanded=True)
assert "StockSample49\tControl\tgv_banner[i0]\tButton\t1024" in report
verify(code)
for stage in ("p","q"):
    operation="DialogControlGetPropertyAsInt(id,c_triggerControlPropertyImageType,"+stage+")"
    assert operation in code
    try:
        verify(code.replace(operation,"0"))
    except ValueError:
        continue
    raise AssertionError("Missing image mode read "+stage)
raw=button.replace(next(line for line in button.splitlines() if 'CreateDialogItemButton' in line),
                   '    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);')
assert "StockSample49" not in generate(raw,[],[],expanded=True)[1]
print("PASS stock button mode capture and remapped reads, raw factory excluded")

# A direct child is initialized on the active seats only. It needs a
# separate capture guard before the first typed property read.
active=source.replace("int[3] gv_banner","int gv_banner").replace("gv_banner[slot]","gv_banner").replace(
    "gv_banner[1]","gv_banner").replace("SetDialogItemTintColor","SetDialogItemDesaturationColor")
seed="libNtve_gf_SetDialogItemDesaturationColor(gv_banner,Color(100,100,100),PlayerGroupActive());"
active=active.replace("gv_banner=DialogControlLastCreated();","gv_banner=DialogControlLastCreated();"+seed)
code,report=generate(active,[],[],expanded=True)
assert "StockSample49\tControl\tgv_banner\tImage\t32768" in report,report
assert "Supported\tControl\tgv_banner\t" in report
verify(code)
for args in ("k,gv_banner,0","k,0,1","k,gv_banner,2"):
    token="UMSF66_ActiveImage("+args+")"
    assert token in code,token
    try:
        verify(code.replace(token,"true"))
    except ValueError:
        continue
    raise AssertionError(token)
for bad in (active.replace(seed,""),active.replace(seed,"if(enabled){"+seed+"}"),
            active.replace("PlayerGroupActive()","PlayerGroupSingle(2)"),
            active.replace(seed,seed+"Foreign(gv_banner);")):
    assert "StockSample49\tControl\tgv_banner\t" not in generate(bad,[],[],expanded=True)[1]
print("PASS direct stock image requires a typed active group seed and all three binding checks")
