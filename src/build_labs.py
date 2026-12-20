"""Generate the two editable 0.34 labs from the shipped demo components."""
from pathlib import Path
import argparse
import shutil
import xml.etree.ElementTree as ET
import scenario_bind as bind

SCENARIO = """
trigger gt_Lab;
int labWindow;
int labButton;
int[2] labCount;

// Rebuild the window without registering a second click handler.
bool LabBuild(bool testConds,bool runActions) {
    playergroup all=PlayerGroupAll();
    if (!runActions || labWindow>0) { return true; }
    labWindow=DialogCreate(480,224,c_anchorCenter,0,0,true);
    labButton=DialogControlCreateFromTemplate(labWindow,c_triggerControlTypeButton,"Lab/Choose");
    DialogControlSetPosition(labButton,all,c_anchorCenter,0,0);
    DialogControlSetSize(labButton,all,388,74);
    DialogControlSetPropertyAsText(labButton,c_triggerControlPropertyText,all,StringToText("Start timed choice"));
    DialogSetVisible(labWindow,all,true);
    UMS_RegisterDialog("LabWindow",labWindow);
    UMS_RegisterControl("LabButton",labButton);
    return true;
}
// Save the array alongside the generated invocation frames.
bool LabCapture(bool testConds,bool runActions) {
    if (runActions) {
        UMS_SaveInt("LabStarted",labCount[0]);
        UMS_SaveInt("LabFinished",labCount[1]);
        UMS_SaveBool("LabOpen",labWindow>0);
    }
    return true;
}
// Remove a later window when rewinding to a closed checkpoint.
void LabDestroy() {
    UMS_RegisterDialog("LabWindow",0);
    UMS_RegisterControl("LabButton",0);
    if (labWindow>0) { DialogDestroy(labWindow); }
    labWindow=0;
    labButton=0;
}
// Restore completion counts before the delayed worker continues.
bool LabRestore(bool testConds,bool runActions) {
    if (runActions) {
        labCount[0]=UMS_LoadInt("LabStarted");
        labCount[1]=UMS_LoadInt("LabFinished");
        if (!UMS_LoadBool("LabOpen")) { LabDestroy(); }
    }
    return true;
}
"""
HELPERS = """
int gf_Countdown (int value) {
    if (value < 1) { return 0; }
    Wait(15.0, c_timeGame);
    return value;
}
int gf_Confirm (int value) {
    int answer;
    answer = gf_Countdown(value);
    Wait(4.0, c_timeReal);
    return answer;
}
"""
BODY = """
    int lv_result;
    // Actions
    if (!runActions) { return true; }
    LabDestroy();
    labCount[0]+=1;
    lv_result = gf_Confirm(labCount[0]);
    labCount[1]+=1;
    UIDisplayMessage(PlayerGroupAll(),c_messageAreaSubtitle,StringToText("Choice "+IntToString(lv_result)+" / completions "+IntToString(labCount[1])));
    return true;
"""
INSTALL = """
// Start the compiled worker through its original trigger after a restore.
bool LabClick(bool testConds,bool runActions) {
    if (testConds && (labButton<=0 || EventDialogControl()!=labButton)) { return false; }
    if (runActions) { return UMSW_Run1(); }
    return true;
}
// Install once and keep the original event bound to any button.
void LabInit() {
    trigger builder=TriggerCreate("LabBuild");
    gt_Lab=TriggerCreate("LabClick");
    TriggerAddEventDialogControl(gt_Lab,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
    TriggerAddEventChatMessage(builder,c_playerAny,"-open",true);
    UMS_RegisterDialogBuilder("LabWindow",builder);
    UMSX_Bind(16,TriggerCreate("LabCapture"));
    UMSX_Bind(19,TriggerCreate("LabRestore"));
    UMSW_Install();
    LabBuild(false,true);
}
"""

COMBAT = """
// A local controller issues orders to existing units without spawning a second army.
bool LabAttack(bool testConds,bool runActions) {
    unitgroup army;
    if (!runActions || UMS_IsLoading()) { return true; }
    army=UnitGroup("Zergling",15,RegionEntireMap(),UnitFilter(0,0,0,0),0);
    UnitGroupIssueOrder(army,OrderTargetingPoint(AbilityCommand("attack",0),Point(14,18)),c_orderQueueReplace);
    return true;
}
// Add a requested load in small batches to avoid a single long Galaxy thread.
bool LabSpawn(bool testConds,bool runActions) {
    int n;
    int i=0;
    if (!runActions || UMS_IsLoading()) { return true; }
    n=StringToInt(StringSub(EventChatMessage(false),2,5));
    while (i<n) {
        UnitCreate(10,"Zergling",0,15,Point(10+(i/10)%38,12+(i/380)*3),180.0);
        i+=10;
        Wait(0.0625,c_timeGame);
    }
    LabAttack(false,true);
    return true;
}
// Create production, combat, a fractional balance and a repeating attack clock.
void LabInit() {
    trigger spawn=TriggerCreate("LabSpawn");
    trigger attack=TriggerCreate("LabAttack");
    timer pulse=TimerCreate();
    unit barracks;
    PlayerModifyPropertyFixed(1,c_playerPropCustom,c_playerPropOperSetTo,23.5);
    PlayerModifyPropertyInt(1,c_playerPropTerrazine,c_playerPropOperSetTo,240);
    PlayerModifyPropertyInt(1,c_playerPropMinerals,c_playerPropOperSetTo,5000);
    UnitCreate(2,"SupplyDepot",0,1,Point(14,24),270.0);
    UnitCreate(1,"Barracks",0,1,Point(21,23),270.0);
    barracks=UnitLastCreated();
    UnitIssueOrder(barracks,Order(AbilityCommand("BarracksTrain",0)),c_orderQueueAddToEnd);
    UnitIssueOrder(barracks,Order(AbilityCommand("BarracksTrain",0)),c_orderQueueAddToEnd);
    UnitCreate(8,"Zergling",0,15,Point(34,24),180.0);
    TriggerAddEventTimer(attack,pulse);
    TimerStart(pulse,30.0,true,c_timeGame);
    UMS_RegisterTimerEx("Patrol",pulse,true,30.0,c_timeGame);
    TriggerAddEventChatMessage(spawn,c_playerAny,"-500",true);
    TriggerAddEventChatMessage(spawn,c_playerAny,"-1000",true);
    TriggerAddEventChatMessage(spawn,c_playerAny,"-2000",true);
    TriggerAddEventChatMessage(spawn,c_playerAny,"-4000",true);
}
"""

def make(root,kind):
    """Emit the same lab code in GUI and runtime sources, with distinct bank names."""
    name='UMS_'+kind+'Lab'
    title='UMS '+kind+' Lab'
    out=root/(name+'.SC2Map')
    shutil.copytree(Path(__file__).with_name('UniversalMultiSave_Test.SC2Map'),out)
    lab=COMBAT
    def template(name):
        return (Path(__file__).with_name("labs")/(name+".galaxy")).read_text("utf8")
    if kind=="Stress":
        worker,n,fields=bind.wait_worker("gt_Stress",template("Worker"),1)
        runtime=bind.frame_io({1:("gt_Stress",worker,n,fields)},0)
        lab=template(kind).replace("@runtime",runtime)
    if kind=="Cinematic":
        lab=bind.film_source(False)+"\n"+template(kind)
    if kind=='Scenario':
        body,sites=bind.flatten_calls(BODY,bind.helper_graph(HELPERS))
        worker,n,fields=bind.wait_worker('gt_Lab',body,1)
        assert len(sites)==2 and n==2
        lab=SCENARIO+bind.frame_io({1:('gt_Lab',worker,n,fields)},0)+INSTALL
        layout=out/'Base.SC2Data/UI/Layout'
        layout.mkdir(parents=True,exist_ok=True)
        (layout/'DescIndex.SC2Layout').write_text('<Desc><Include path="UI/Layout/Lab.SC2Layout"/></Desc>')
        (layout/'Lab.SC2Layout').write_text('<Desc><Frame type="Button" name="Choose" template="StandardTemplates/StandardButtonTemplate"/></Desc>')
        manifest=out/'ComponentList.SC2Components'
        manifest.write_text(manifest.read_text().replace('</Components>','    <DataComponent Type="uiui">UI/Layout/DescIndex.SC2Layout</DataComponent>\n</Components>'))
    for p in (out/'Triggers',out/'MapScript.galaxy',out/'BankList.xml'):
        data=p.read_text('utf-8-sig').replace('UMS_Demo',name).replace('UMS testing grounds',title)
        for a,b in zip(bind.bank_names('UMS_Demo'),bind.bank_names(name)): data=data.replace(a,b)
        data=data.replace('DemoArmy(true); DemoScenario();','DemoArmy(true); DemoScenario(); LabInit();')
        if p.name=='Triggers':
            xml=ET.fromstring(data)
            custom=xml.find("Element[@Type='CustomScript']/ScriptCode")
            custom.text=bind.block(__import__('textwrap').dedent(custom.text).strip()+'\n'+lab)
            ET.ElementTree(xml).write(p,encoding='utf-8',xml_declaration=True)
        else: p.write_text(data.replace('bool DemoStartTrigger(',lab+'\nbool DemoStartTrigger('),'utf8')
    for p in out.glob('*.SC2Data/LocalizedData/GameStrings.txt'):
        p.write_text('DocInfo/Name='+title+'\nDocInfo/DescShort=UMS 0.34 checkpoint lab\n','utf8')

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out',type=Path)
    folder=parser.parse_args().out
    for kind in ('Scenario','Combat','Cinematic','Stress'): make(folder,kind)
