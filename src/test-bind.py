"""Check the optional generator with a small exported map fixture."""
from pathlib import Path
from tempfile import TemporaryDirectory
from scenario_bind import bind, symbol

with TemporaryDirectory() as tmp:
    folder=Path(tmp)
    src=folder/'MapScript.galaxy'
    dst=folder/'Bindings.galaxy'
    fixture='''int gv_wave;
int gv_panel = c_invalidDialogId;
int gv_button = c_invalidDialogControlId;
trigger gt_Selection;
trigger gt_UMSInitialize;
'''
    src.write_text(fixture)
    bind(src,dst,[symbol('gv_panel')],[symbol('gv_button')])
    script=dst.read_text()
    assert script.count('UMS_RegisterTrigger(')==1
    assert 'gt_Selection' in script and 'gt_UMSInitialize' not in script
    assert 'UMS_RegisterDialog(' in script and 'UMS_RegisterControl(' in script
    assert 'gv_wave=UMS_LoadInt' in script
    assert 'gv_button=UMS_LoadInt' not in script
    assert src.read_text()==fixture
    try:
        bind(src,src,[],[])
    except ValueError:
        pass
    else:
        raise AssertionError('The source must never be replaced.')
    second=folder/'Second.galaxy'
    second.write_text(fixture.replace('gv_wave','gv_changed'))
    bind(src,dst,[],[],second)
    assert 'gv_wave' not in dst.read_text()
    assert 'Unstable' in dst.with_suffix('.tsv').read_text(encoding='utf-8-sig')
    print('PASS scenario binding and source preservation')

# Simulate two GUI records with identically named fields and a late UI array.
import shutil
import xml.etree.ElementTree as ET
from scenario_bind import expand, generate, instrument

code = """struct A {
    int lv_x;
};
struct B {
    int lv_x;
};
A gv_menu;
B gv_stats;
int[4] gv_buttons;
timer gv_clock;
trigger gt_Start;
// gv_stats.lv_x = DialogLastCreated();
void Build() {
    gv_menu.lv_x = DialogLastCreated();
    gv_buttons[0] = DialogControlLastCreated();
}
"""
adapter,report=generate(code,[],[])
assert 'gv_stats.lv_x=UMS_LoadInt' in adapter
assert 'gv_menu.lv_x=UMS_LoadInt' not in adapter
assert 'UMS_RegisterDialog(k,gv_menu.lv_x)' in adapter
assert 'UMS_RegisterControl(k,gv_buttons[i0])' in adapter
assert 'TimerStart(' not in adapter and 'TimerPause(' in adapter
assert 'UMS_Film' not in adapter
assert 'UnsafeLifetime' in generate(code+'DialogDestroy(gv_menu.lv_x);',[],[])[1]
assert 'Unstable' in generate(code,[],[],code.replace('int[4]','int[5]'))[1]
assert instrument('// CutsceneStop(x);\nCutsceneStop(x);')=='// CutsceneStop(x);\nUMS_FilmStop(x);'
with TemporaryDirectory() as tmp:
    src=Path(tmp)/'Input.SC2Map'
    shutil.copytree(Path(__file__).parent/'UniversalMultiSave_Test.SC2Map',src)
    out=Path(tmp)/'Output.SC2Map'
    script=src/'MapScript.galaxy'
    xml=src/'Triggers'
    tree=ET.parse(xml)
    film='CutsceneCreate("Intro.SC2Cutscene",Point(1,1),PlayerGroupAll(),true);'
    tree.find('Element/ScriptCode').text='\n            '+film+'\n        '
    tree.write(xml,encoding='utf8')
    script.write_text(script.read_text('utf8').replace('    int p=1;', '    int p=1;\n    '+film),'utf8')
    original=xml.read_bytes(),script.read_bytes()
    expand(src,out)
    assert original==(xml.read_bytes(),script.read_bytes())
    for name in ['Triggers','MapScript.galaxy']:
        data=(out/name).read_text('utf8')
        assert data.count('UMS_BindScenario();')==1
        assert 'UMS_FilmCreate("Intro.SC2Cutscene"' in data
        assert 'UMS_FilmRestore();' in data
    for target in [src,out,src/'bad.SC2Map']:
        try: expand(src,target)
        except ValueError: pass
        else: raise AssertionError('Refuse unsafe output')
print('PASS component installation, typed arrays, cutscene interception and guards')

# Simulate a map with a wait in a branch and an unsupported real-time trigger.
from scenario_bind import expand_waits
root=ET.fromstring("""<TriggerData><Root>
<Item Type="Trigger" Id="00000001"/><Item Type="Trigger" Id="00000002"/>
</Root><Element Type="Trigger" Id="00000001"><Action Id="A"/></Element>
<Element Type="Trigger" Id="00000002"><Action Id="B"/></Element></TriggerData>""")
fixture="""trigger gt_One;
trigger gt_Two;
bool gt_One_Func (bool testConds, bool runActions) {
    // Variable Declarations
    int lv_i;
    // Variable Initialization
    // Actions
    if (!runActions) {
        return true;
    }
    lv_i=2;
    if (EventPlayer()==1) {
        Wait(3.0, c_timeGame);
        Reward(lv_i);
    }
    return true;
}
bool gt_Two_Func (bool testConds, bool runActions) {
    // Actions
    if (!runActions) {
        return true;
    }
    Wait(1.0, c_timeReal);
    return true;
}
"""
patched,script,rows=expand_waits(root,fixture)
assert 'UMSW_Run1();' in patched and 'UMSW_Run2' in patched
assert 'uwReal[uwSlot]=true' in script and 'left-=TimerGetElapsed(uwClock)' in script
assert 'uwDataint1[uwSlot]=lv_i' in script
assert 'ResumableWait\t1\tgt_One' in rows and 'ResumableWait\t1\tgt_Two' in rows
assert root.find("Element[@Id='00000002']/Action").get('Id')!='B'
assert root.find("Element[@Type='FunctionCall']/ScriptCode").text.strip()=='UMSW_Run1();'
try:
    expand_waits(root,fixture.replace('trigger gt_One;',''))
except ValueError: pass
else: raise AssertionError('Refuse unmatched declarations')
print('PASS editable GUI wait conversion, native fallback and stale declaration guard')

# A replaced action can leave a chain of unused arguments. Preserve shared references.
from scenario_bind import prune_actions
tree=ET.fromstring("""<TriggerData><Root><Item Type="Trigger" Id="A"/></Root>
<Element Type="Trigger" Id="A"><Action Type="FunctionCall" Id="B"/></Element>
<Element Type="FunctionCall" Id="B"><Parameter Type="Param" Id="C"/></Element>
<Element Type="Param" Id="C"/>
<Element Type="FunctionCall" Id="D"><Parameter Type="Param" Id="C"/><Parameter Type="Param" Id="E"/></Element>
<Element Type="Param" Id="E"><FunctionCall Type="FunctionCall" Id="F"/></Element>
<Element Type="FunctionCall" Id="F"/>
</TriggerData>""")
assert prune_actions(tree)==3
assert {e.get('Id') for e in tree.findall('Element')}=={'A','B','C'}
assert prune_actions(tree)==0
print('PASS abandoned GUI nodes removed and shared parameters preserved')

# Nested movie calls need their original If/Else slot after conversion.
from scenario_bind import local_films
tree=ET.fromstring('''<TriggerData>
<Element Type="FunctionCall" Id="A">
<FunctionDef Type="FunctionDef" Library="VoiC" Id="8FBBBBAF"/>
<SubFunctionType Type="SubFuncType" Library="Ntve" Id="00000004"/>
<Parameter Type="Param" Id="B"/>
</Element>
<Element Type="Param" Id="B"><Value>Test.SC2Cutscene</Value></Element>
</TriggerData>''')
script,count=local_films(tree,'libVoiC_gf_CampaignPlayCutscene2("Test.SC2Cutscene", true, true);')
assert count==1 and script=='UMS_FilmCampaign("Test.SC2Cutscene");'
action=tree.find("Element[@Id='A']")
assert [child.tag for child in action]==['FunctionDef','SubFunctionType','ScriptCode']
assert action.find('SubFunctionType').get('Id')=='00000004'
print('PASS campaign playback keeps its GUI branch')

# Repeated array fields need independent keys and must retain their declared types.
from scenario_bind import TYPES
fixture="struct Saved {\n"+''.join(f'    {kind} lv_{kind};\n' for kind in TYPES)+"};\nSaved[2][3] gv_matrix;\n"
script,report=generate(fixture,[],[])
for kind,suffix in TYPES.items():
    assert f'UMS_Save{suffix}(k,gv_matrix[i0][i1].lv_{kind})' in script,kind
    assert f'gv_matrix[i0][i1].lv_{kind}=UMS_Load{suffix}(k)' in script,kind
assert 'Bindings19' in script
script,report=generate("int gv_ping;\nvoid A(){gv_ping=PingLastCreated();PingDestroy(gv_ping);}",[],[])
assert 'UnsafeLifetime' in report and 'UMS_PingState' not in script and 'UMS_SaveInt(k,gv_ping)' not in script
assert 'Unsupported' in generate('revealer gv_area;',[],[])[1]
print('PASS typed nested arrays, schema guard, stale ping and unavailable revealer')

# A single GUI action must still preload each bank once for every human slot.
from scenario_bind import bank_names, PLAYER_SLOTS, register_banks
BANK_NAMES=bank_names('First_01')
assert not set(BANK_NAMES) & set(bank_names('First0X01'))
banks=ET.fromstring('<BankList><Bank Name="Campaign" Player="4"/></BankList>')
register_banks(banks,'First_01')
register_banks(banks,'First_01')
assert len(banks)==31 and banks[0].get('Name')=='Campaign'
assert {(b.get('Name'),int(b.get('Player'))) for b in banks[1:]}=={(n,i) for n in BANK_NAMES for i in PLAYER_SLOTS}
print('PASS dual bank preloads for all eligible slots')

# Keep the original GUI condition tree for a real-clock wait, guard only its return.
from scenario_bind import guard_waits, helper_graph, flatten_calls
root=ET.fromstring('''<T><Element Type="Trigger"><Action Type="FunctionCall" Id="A"/></Element>
<Element Type="FunctionCall" Id="A"><FunctionDef Library="Ntve" Id="00000242"/></Element></T>''')
guarded,changed=guard_waits(root,root[0],'\n    Wait(4.0, c_timeReal);\n')
assert changed==1 and 'UMSW_Guard(4.0, c_timeReal)' in guarded
assert root[1].find('ScriptCode').text.strip()==guarded.strip()
for body in ('    gf_Loop();\n    Wait(1.0, c_timeGame);',
             '    return;\n    Wait(1.0, c_timeGame);'):
    graph=helper_graph('void gf_Loop () {\n'+body+'\n}\n')
    try: flatten_calls('// Actions\n    gf_Loop();',graph)
    except ValueError: pass
    else: raise AssertionError('unsafe helper was flattened')
print('PASS GUI guard and refusal of recursive and early-return helpers')

# Bound the generated source rather than assigning a fixed number of frames.
from scenario_bind import bind_attack_clocks, wait_worker
chain=''.join(f'int gf_H{i} (int x) {{\n    int v;\n    v = gf_H{i+1}(x);\n    return v+1;\n}}\n' for i in range(80))
chain+='int gf_H80 (int x) {\n    Wait(3.0, c_timeGame);\n    return x;\n}\n'
body='    int lv_x;\n    // Actions\n    if (!runActions) { return true; }\n    lv_x = gf_H0(NextValue());\n    Reward(lv_x);\n    return true;'
flat,sites=flatten_calls(body,helper_graph(chain))
assert len(sites)==81 and sites[-1][1]==81
assert flat.count('NextValue()')==1 and 'gf_H' not in flat and 'lv_x = uwFrame' in flat
assert wait_worker('gt_Deep',flat,1)[1]==1
large={'gf_Large':('void','','    Wait(2.0, c_timeGame);\n' * 6000)}
try: flatten_calls('// Actions\n    gf_Large();',large)
except ValueError as e: assert 'exceeds' in str(e)
else: raise AssertionError('unsafe expansion accepted')
print('PASS 81 nested value-returning helpers, one evaluation and a bounded expansion')

# A clock must replace exactly one periodic event. Keep real-time events native.
sample="""trigger gt_Wave;
void gf_Send () {
    AIAttackWaveSend(2, null);
}
bool gt_Wave_Func (bool testConds, bool runActions) {
    gf_Send();
    return true;
}
void gt_Wave_Init () {
    TriggerAddEventTimePeriodic(gt_Wave, 180.0, c_timeGame);
}
"""
xml=ET.fromstring("""<T><Root><Item Type="Trigger" Id="T"/></Root>
<Element Type="Trigger" Id="T"><Event Type="FunctionCall" Id="A"/></Element>
<Element Type="FunctionCall" Id="A"><FunctionDef Library="Ntve" Id="6D565EB4"/></Element></T>""")
assert not bind_attack_clocks(xml,sample.replace('c_timeGame','c_timeReal'))[1]
assert xml.find('.//Event') is not None
script,clocks,report=bind_attack_clocks(xml,sample)
assert xml.find('.//Event') is None and 'TriggerAddEventTimePeriodic' not in script
assert clocks.count('UMSA_Clock(gt_Wave,')==1 and 'UMS_RegisterTimerEx(' in clocks
assert 'AttackClock\t180.0' in report
print('PASS campaign wave clock through a helper and untouched real-time event')

# Do not charge a fully converted helper as another missed Wait. A second,
# native entry point must still appear in the coverage report.
from scenario_bind import expand_waits
def helper_report(extra):
    root=ET.fromstring('<T><Root><Item Type="Trigger" Id="T"/></Root><Element Type="Trigger" Id="T"/></T>')
    code="""trigger gt_One;
void gf_Callee ();
void gf_Callee () {
    Wait(2.0, c_timeGame);
}
bool gt_One_Func (bool testConds, bool runActions) {
    // Actions
    if (!runActions) { return true; }
    gf_Callee();
    return true;
}
"""
    return expand_waits(root,code+extra)[2]
assert 'InlinedCall' in helper_report('') and 'NativeWait' not in helper_report('')
assert 'NativeWait' in helper_report('void Fallback () {\n    gf_Callee();\n}\n')
print('PASS helper coverage distinguishes converted calls and residual native entry points')

# Preload syntax must survive editor regeneration without adding an adapter.
with TemporaryDirectory() as tmp:
    src=Path(tmp)/'Input.SC2Map'
    shutil.copytree(Path(__file__).parent/'UniversalMultiSave_Test.SC2Map',src)
    out=Path(tmp)/'BankOnly.SC2Map'
    expand(src,out,banks_only=True)
    assert (out/'MapScript.galaxy').read_bytes().replace(b'\r\n',b'\n')==(src/'MapScript.galaxy').read_bytes().replace(b'\r\n',b'\n')
    assert len(ET.parse(out/'Triggers').findall(".//FunctionDef[@Id='7D278C76']"))==8
    tree=ET.parse(src/'Triggers')
    trigger=tree.find("Element[@Type='Trigger']")
    for action in trigger.findall('Action')[:-2]: trigger.remove(action)
    tree.write(src/'Triggers',encoding='utf-8')
    fresh=Path(tmp)/'Fresh.SC2Map'
    expand(src,fresh,banks_only=True)
    t=ET.parse(fresh/'Triggers')
    assert len(t.findall("Element[@Type='FunctionDef'][@Id='AB220000']/FunctionCall"))==8
    assert t.find("Element[@Type='CustomScript'][@Id='AB170000']") is None
    assert len(ET.parse(fresh/'BankList.xml').findall('Bank'))==8
    assert 'MapBanks\tUMS_Demo\tUMSUMS0XDemoA UMSUMS0XDemoB' in fresh.with_suffix('.tsv').read_text('utf-8-sig')
    script=src/'MapScript.galaxy'
    script.write_text(script.read_text('utf8').replace('"UMS_Demo"','"Other"'),'utf8')
    try: expand(src,Path(tmp)/'Wrong.SC2Map',banks_only=True)
    except ValueError as exc: assert 'differs from MapScript' in str(exc)
    else: raise AssertionError('stale map ID allowed')
print('PASS bank-only setup, existing preloads and mismatched map IDs')

# Delayed libraries keep their original native UI tail. Helpers with no current
# caller are callable after conversion but can only relaunch from a saved frame.
tree=ET.fromstring("""<TriggerData><Library Id="5"><Root><Item Type="Trigger" Id="A"/></Root>
<Element Type="Trigger" Id="A"><Event Type="FunctionCall" Library="5" Id="B"/>
<Action Type="FunctionCall" Library="5" Id="C"/><Action Type="FunctionCall" Library="5" Id="D"/></Element>
<Element Type="FunctionCall" Id="B"><FunctionDef Library="Ntve" Id="00000120"/></Element>
<Element Type="FunctionCall" Id="C"><FunctionDef Library="Ntve" Id="00000242"/></Element>
<Element Type="FunctionCall" Id="D"><FunctionDef Library="Ntve" Id="00000123"/></Element>
</Library><Root><Item Type="FunctionDef" Id="F"/></Root>
<Element Type="FunctionDef" Id="F"><FlagAction/><Parameter Type="ParamDef" Id="P"/>
<FunctionCall Type="FunctionCall" Id="W"/><FunctionCall Type="FunctionCall" Id="W2"/></Element>
<Element Type="FunctionCall" Id="W"><FunctionDef Library="Ntve" Id="00000242"/></Element>
<Element Type="FunctionCall" Id="W2"><FunctionDef Library="Ntve" Id="00000242"/></Element>
</TriggerData>""")
fixture="""trigger lib5_gt_Tip;
bool lib5_gt_Tip_Func (bool testConds, bool runActions) {
    // Actions
    if (!runActions) { return true; }
    Wait(5.0, c_timeGame);
    Tip();
    return true;
}
void lib5_gt_Tip_Init () {
    lib5_gt_Tip = TriggerCreate("lib5_gt_Tip_Func");
    TriggerAddEventMapInit(lib5_gt_Tip);
}
void gf_Drop (int lp_count);
void gf_Drop (int lp_count) {
    Start();
    Wait(2.5, c_timeGame);
    Spawn(lp_count);
    Wait(1.5, c_timeGame);
    Finish();
}
"""
script,workers,report=expand_waits(tree,fixture)
assert 'LibraryInitWait\t1' in report and 'HelperWait\t2' in report
assert 'Wait(' not in script and 'TriggerAddEventMapInit' not in script and 'Tip();' in script
assert 'UMSW_Run2(lp_count);' in script and 'Spawn(uwFrame1v0)' in workers
assert 'TriggerExecute(uwMap[1],false,false)' in workers and 'TriggerExecute(uwMap[2]' not in workers
assert tree.find(".//Library/Element[@Id='D']") is not None
assert tree.find(".//Library/Element[@Id='C']") is None
print('PASS embedded library timer, preserved UI tail and dormant two-wait helper')

# The editor adds campaign includes from live GUI calls, even if an earlier worker
# now references the same library through custom code. Preserve that last GUI edge.
from scenario_bind import visual_bindings
tree=ET.fromstring("""<T>
<Root><Item Type="Trigger" Id="T"/></Root>
<Element Type="Trigger" Id="T"><Action Type="FunctionCall" Id="A"/></Element>
<Element Type="FunctionCall" Id="A"><FunctionDef Type="FunctionDef" Library="VCMI" Id="Paint"/></Element>
</T>""")
source="""trigger gt_Paint;
bool gt_Paint_Func (bool testConds, bool runActions) {
    // Actions
    if (!runActions) { return true; }
    libVCMI_gf_SendActorMessageToDoodadsInRegion("SetTintColor 0,128,255 1.0", "Lamp", RegionFromId(2));
    return true;
}
"""
patched,workers,restore,report=visual_bindings(tree,source,'',False)
actions=tree.find("Element[@Id='T']").findall("Action")
assert len(actions)==2 and actions[0].get('Id')=='A'
assert tree.find("Element[@Id='A']/FunctionDef").get('Library')=='VCMI'
assert 'UMSX_Action' not in workers and patched.count('UMSX_Observe(')==1
assert patched.index('RegionFromId')<patched.index('UMSX_Observe')<patched.rindex('return true;')
assert 'SetTintColor' in restore and 'libVCMI_gf_SendActorMessageToDoodadsInRegion' in report
print('PASS campaign GUI dependency retained beside the generated visual observer')


# A localized transmission beside a campaign call must not remove Swarm's include.
tree=ET.fromstring("""<T>
<Root><Item Type="Trigger" Id="T"/></Root>
<Element Type="Trigger" Id="T"><Action Type="FunctionCall" Id="A"/><Action Type="FunctionCall" Id="B"/></Element>
<Element Type="FunctionCall" Id="A"><FunctionDef Type="FunctionDef" Library="Ntve" Id="00B542C6"/><Parameter Id="C"/></Element>
<Element Type="FunctionCall" Id="B"><FunctionDef Type="FunctionDef" Library="SwaC" Id="Ping"/></Element>
</T>""")
source="""trigger gt_Caption;
bool gt_Caption_Func (bool testConds, bool runActions) {
    // Actions
    if (!runActions) { return true; }
    TransmissionSendForPlayerSelect(StringExternal("Param/Value/C"));
    libSwaC_gf_PingMinimapCampaign();
    return true;
}
"""
patched,workers,_,_=visual_bindings(tree,source,'',False)
assert 'UMSX_Action' not in workers and patched.count('UMSX_TransmissionSendForPlayerSelect(')==1
assert 'UMSX_TransmissionSendForPlayerSelect(' in tree.find("Element[@Id='A']/ScriptCode").text
assert tree.find("Element[@Id='T']/Action[@Id='B']") is not None
print('PASS campaign GUI dependency retained beside a localized transmission')

# Probe a custom map with a nested include and external references.
from scenario_bind import coverage, observed_calls, local_sources, restart_bind, restart_hooks, frame_io
with TemporaryDirectory() as tmp:
    source=Path(tmp)/'Input.SC2Map'
    source.mkdir()
    folder=source/'Base.SC2Data'
    folder.mkdir()
    (source/'MapScript.galaxy').write_text('include "a"\ninclude "TriggerLibs/NativeLib"\n')
    (folder/'a.galaxy').write_text('include "b"\n// include "ignore"\n')
    helper='int PauseAndReturn (int x) {\n    if (x==0) { return 1; }\n    Wait(1.0, c_timeReal);\n    return x;\n}\n'
    (folder/'b.galaxy').write_text(helper)
    (folder/'DescIndex.SC2Layout').write_text('<Desc><Include path="UI/Test.SC2Layout"/></Desc>')
    (folder/'Test.SC2Layout').write_text('<Desc><Frame name="Panel"><Frame type="Button" name="Action"/></Frame></Desc>')
    result=coverage(source)
    assert len(result['files'])==3 and result['externalIncludes']==['triggerlibs/nativelib.galaxy']
    assert result['layouts']['Base.SC2Data/Test.SC2Layout']['frames'][1]['path']=='Panel/Action'
    original='// CatalogReferenceSet("x",1,"1");\nDialogControlSetVisible(F(),P(),true);\nstring s="DialogControlSetVisible()";'
    assert observed_calls(original)==original.replace('DialogControlSetVisible(F','UMSX_DialogControlSetVisible(F')
    body='    int lv_x;\n    // Actions\n    if (!runActions) { return true; }\n    lv_x = PauseAndReturn(NextValue());\n    Reward(lv_x);\n    return true;'
    flat,sites=flatten_calls(body,helper_graph(helper))
    assert flat.count('NextValue()')==1 and 'lv_x = 1;' in flat
    compiled,n,fields=wait_worker('gt_Lab',flat,1)
    assert n==1 and 'TimerGetElapsed(uwClock)' in compiled
    print('PASS local include closure, XML paths, literal safety, early result and real-time delay')

xml=ET.fromstring('<T><Element Type="Trigger" Id="T"><Action Type="FunctionCall" Id="A"/></Element><Element Type="FunctionCall" Id="A"><ScriptCode>Wait(3.0, c_timeGame);</ScriptCode></Element></T>')
assert restart_bind(xml,xml[0],'EventPlayer();\nWait(3.0, c_timeGame);','gt_A',1)[1]==0
patched,n=restart_bind(xml,xml[0],'\nWait(3.0, c_timeGame);','gt_A',1)
assert n==1 and 'UMSW_RestartWait(1,' in patched and 'UMSW_RestartWait' in xml[1].findtext('ScriptCode')
hooks=restart_hooks(frame_io({},1),[(1,'gt_A')])
assert hooks.count('UMSW_Drain(1,gt_A);')==1 and 'UMSW_RecordRestart(1,gt_A);' in hooks
assert hooks.index('urPending[owner]=0;')<hooks.index('TriggerExecute(handler,false,false);')
print('PASS only context-free active wait owners receive a single restart path')

# Exercise the beginner path using an actual MapInfo and minimal editor output.
from setup_ums import default_id, prepare
from scenario_bind import player_slots
import xml.etree.ElementTree as ET
with TemporaryDirectory() as work:
    src=Path(work)/'Пробная карта.SC2Map'
    src.mkdir()
    try: prepare(src)
    except ValueError: pass
    else: raise AssertionError('Refused a non-map directory')
    for name,value in {
        'ComponentList.SC2Components':'<Components/>', 'DocumentInfo':'<DocInfo/>',
        'Triggers':'<TriggerData><Root/></TriggerData>',
        'MapScript.galaxy':'void InitMap () { libNtve_InitLib(); }'
    }.items(): (src/name).write_text(value,'utf8')
    (src/'MapInfo').write_bytes(Path('UniversalMultiSave_Test.SC2Map/MapInfo').read_bytes())
    original={p.name:p.read_bytes() for p in src.iterdir()}
    assert player_slots(src)==(1,2,3,4)
    first=prepare(src/'ComponentList.SC2Components')
    second=prepare(src,players=[5,2,2],expanded=False)
    assert first!=second and {p.name:p.read_bytes() for p in src.iterdir()}==original
    for target,slots in [(first,[1,2,3,4]),(second,[2,5])]:
        root=ET.parse(target/'Triggers')
        assert len(root.findall("Library[@Id='A55E0401']"))==1
        assert len(root.findall("Element/FunctionDef[@Library='A55E0401'][@Id='40E86460']"))==1
        assert sorted(int(b.get('Player')) for b in ET.parse(target/'BankList.xml').findall('Bank'))==sorted(slots*2)
        assert default_id(src) in (target/'MapScript.galaxy').read_text('utf8')
        assert (target/'Base.SC2Data/UI/Layout/UMS.SC2Layout').is_file()
        assert 'UMSResumeGray' in (target/'Base.SC2Data/GameData/LightData.xml').read_text('utf8')
    for invalid in [first,second]:
        try: prepare(invalid)
        except ValueError as exc: assert 'already present' in str(exc)
        else: raise AssertionError('Duplicate UMS installation')
    (src/'MapInfo').write_bytes(b'unknown')
    try: player_slots(src)
    except ValueError: pass
    else: raise AssertionError('Guessing player slots')
    assert player_slots(src,[1,7])==(1,7)
print('PASS installer keeps the source, embeds one GUI action, isolates human slots and rejects duplicate installs')

from scenario_bind import named_variables
with TemporaryDirectory() as work:
    src=Path(work)
    loc=src/'enUS.SC2Data/LocalizedData/TriggerStrings.txt'
    loc.parent.mkdir(parents=True)
    root=ET.fromstring('<TriggerData><Element Type="Variable" Id="00001111"/><Element Type="Variable" Id="00002222"/></TriggerData>')
    loc.write_text('Variable/Name/00001111=Wait for all button\nVariable/Name/99999999=Wait for difficult\n')
    names=named_variables(src,root)
    assert names=={'waitforallbutton'}
    code='int gv_waitforallbutton;\nint gv_waitfordifficult;\ntrigger gt_waitforallbutton;\n'
    _,review=generate(code,[],[],named=names)
    assert 'Supported\tint\tgv_waitforallbutton' in review and review.count('Unstable')==2,review
    assert generate(code,[],[],reference='',named=names)[1].count('Unstable')==3
    loc.write_text(loc.read_text()+'Variable/Name/00002222=Wait for all button\n')
    assert not named_variables(src,root)
print('PASS unique GUI labels distinguish real fields from random names without bypassing export checks')

from scenario_bind import observe_actions, window_templates
recipes,counts={},{}
lines=observe_actions("""    TerrainShowRegion(RegionEntireMap(), false);
    TerrainShowRegion(RegionFromId(35), true);
    RegionPlayableMapSet(RegionFromId(4));
    TerrainShowRegion(RegionFromId(36), true);
    TerrainShowRegion(RegionEntireMap(), true);
    TerrainShowRegion(RegionFromId(RandomInt(1,10)), false);
""",recipes,counts,{})
assert counts['TerrainShowRegion']==4 and counts['RegionPlayableMapSet']==1
assert len(recipes)==5 and all('RandomInt' not in x for x in recipes.values())
keys=[line.split('"')[1] for line in lines.splitlines() if 'UMSX_Observe(' in line]
assert keys[0]==keys[-1] and len(set(keys))==4
print('PASS overlapping terrain masks keep replay order and exclude random region choices')
fixture="""timer gv_attack;
int gv_window;
void gf_start () {
    TimerWindowCreate(gv_attack, StringToText("Attack"), true, false);
    gv_window = TimerWindowLastCreated();
    TimerWindowSetStyle(gv_window, c_timerWindowStyleVerticalTitleTime, false);
    TimerWindowSetColor(gv_window, c_timerWindowColorBackground, Color(0.0,100.0,0.0),0.0);
    TimerWindowShowBorder(gv_window, true);
}
"""
generated,_=generate(fixture,[],[],expanded=True)
assert 'TimerWindowSetTimer(gv_window,gv_attack)' in generated
assert generated.count('TimerWindowShowBorder(gv_window, true)')==2
print('PASS attack timer restores background, style and link on both reused and rebuilt windows')

# A native campaign action can be the sole reason the editor imports its library.
from ums_scenario.presentation import visual_bindings
from ums_scenario.rewind import rewind_handlers
from ums_scenario.templates import Lifecycle, galaxy

mission = ET.fromstring("""
<TriggerData>
  <Root><Item Type="Trigger" Id="A"/></Root>
  <Element Type="Trigger" Id="A"><Action Type="FunctionCall" Id="B"/></Element>
  <Element Type="FunctionCall" Id="B">
    <FunctionDef Library="Story" Type="FunctionDef" Id="C"/>
    <Parameter Type="Param" Id="D"/>
  </Element>
  <Element Type="Param" Id="D"><ValueType Type="unit"/><ValueId Id="123"/></Element>
</TriggerData>
""")
actions = """trigger gt_Stage;
bool gt_Stage_Func(bool testConds, bool runActions) {
    // Actions
    if (!runActions) { return true; }
    libStory_gf_Mark(UnitFromId(123));
    // Keep UnitFromId(456) in comments.
    return true;
}
"""
emitted, _, _, _ = visual_bindings(mission, actions, "", False)
assert "libStory_gf_Mark(UMS_Placed(123));" in emitted and "UnitFromId(456)" in emitted
assert mission.find("Element[@Id='A']/Action[@Id='B']") is not None
assert mission.find("Element[@Id='B']/FunctionDef[@Library='Story']") is not None
assert mission.find("Element[@Id='D']/FunctionCall") is not None
assert mission.find("Element/Value").text == "123"
print("PASS native campaign dependency and placed-unit argument survive the same GUI rewrite")

plan = Lifecycle()
events = "TriggerAddEventUnitDied(gt_Stage, UnitRefFromUnit(UnitFromId(123)));"
registry = "UMS_RegisterTrigger(k,gt_Stage); UMS_RegisterTrigger(k,gt_UMS); void UMSR_Stage() {}"
hooks, _ = rewind_handlers(events, registry, plan)
assert "TriggerStop(gt_Stage)" in hooks and "TriggerStop(gt_UMS)" not in hooks
assert plan.before_load == ["UMSR_Stop();"] and not plan.capture
assert plan.restore == ["UMSR_Rebind();", "UMSR_Stage();"]
generated = plan.render(galaxy("Lifecycle"))
assert generated.index("UMSR_Stop();") < generated.index("UMS_AutoRestore();") < generated.index("UMSR_Rebind();")
try:
    plan.render(galaxy("Lifecycle").replace("$before_load", ""))
except ValueError:
    pass
else:
    raise AssertionError("Incomplete lifecycle must fail generation")
print("PASS old map handlers stopped only before load and unit events restored before bounds")
