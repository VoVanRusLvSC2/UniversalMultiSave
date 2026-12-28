"""Audio cursor evidence is local to imported stock actions, never replay."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.cursor_flow import linked_widgets

SOURCE = """
include "TriggerLibs/SwarmLib"
int gv_host;
int gv_label;
trigger gt_start;
bool Start(bool test, bool run) {
    if (!run) { return true; }
    DialogCreate(65,30,c_anchorCenter,0,0,true);
    gv_host=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_host,30,15,c_anchorCenter,0,0,StringToText(""),ColorWithAlpha(0,0,0,0),false,1.0);
    gv_label=DialogControlLastCreated();
    libHots_gf_PlaySoundLinkasMusic(SoundLink("x",-1),true,false);
    libHots_gf_StopSoundLinkCurrentlyPlayingasMusic();
    return true;
}
void InitMap(){gt_start=TriggerCreate("Start");TriggerAddEventMapInit(gt_start);}
"""


def widgets(source):
    tree = index(source)
    assert not tree["errors"]
    return tree["widgets"]


facts = widgets(SOURCE)
assert linked_widgets(facts, set())["rawControls"]
for dep in ("SoundWait", "SoundPlayForPlayer", "libHots_gf_StopSoundLinkCurrentlyPlayingasMusic"):
    assert not linked_widgets(facts, {dep})["rawControls"]
for changed in (SOURCE.replace("SwarmLib", "Custom"),
                SOURCE.replace("true,false);", "true);"),
                SOURCE.replace("true,false);", "true,Foreign());"),
                SOURCE.replace("return true;\n}", "Escape(DialogControlLastCreated()); return true;\n}"),
                SOURCE + "void libHots_gf_StopSoundLinkCurrentlyPlayingasMusic() { Escape(DialogControlLastCreated()); }"):
    assert not widgets(changed)["flowControls"]
