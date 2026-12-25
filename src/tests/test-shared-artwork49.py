"""Named shared window with scalar stock controls and an aliased sibling."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.fields import generate

source="""
text gv_text;
int gv_host;
int gv_pic;
int gv_label;
int[17] gv_button;
void Setup() {
    playergroup group;
    int seat;
    DialogCreate(500,400,c_anchorCenter,0,0,true);
    gv_host=DialogLastCreated();
    DialogSetFullscreen(DialogLastCreated(),true);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),50,50,c_anchorBottomLeft,10,20,StringToText(""),"frame.tga",c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
    gv_pic=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),80,20,c_anchorBottomLeft,50,90,gv_text,ColorWithAlpha(0,0,0,0),false,2.0);
    gv_label=DialogControlLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    group=PlayerGroupAll();
    seat=-1;
    while(true) {
        seat=PlayerGroupNextPlayer(group,seat);
        if(seat<0) { break; }
        gv_button[seat]=DialogControlLastCreated();
    }
}
void Update() {
    DialogSetVisible(gv_host,PlayerGroupAll(),true);
    libNtve_gf_SetDialogItemText(gv_label,StringExternal("Message"),PlayerGroupAll());
}
"""
code,report=generate(source,(),(),expanded=True)
assert report.count("SharedArtwork49\t")==2
assert report.count("Supported\tControl\t")==2
def packed(text):
    stream=list(tokens(text))
    return verify_shared_ui(stream,pairs(stream),report.splitlines())
packed(code)
for fragment in ("UMSF49_ArtworkImage(k,p,false)", "UMSF49_ArtworkLabel(k,0,true)",
                 "UMSL47_ForgetControl(p);", "DialogControlDestroy(p);"):
    assert fragment in code,fragment
    try:
        packed(code.replace(fragment,"Bad();"))
    except ValueError:
        continue
    raise AssertionError(fragment)
assert code.count("void UMSL47_ForgetControl(")==1
for action in ("Alias(gv_pic);", "DialogControlDestroy(gv_pic);", "DialogDestroy(gv_host);"):
    _, unsafe=generate(source+"void Later(){"+action+"}",(),(),expanded=True)
    assert "SharedArtwork49\tControl\tgv_pic\t" not in unsafe
