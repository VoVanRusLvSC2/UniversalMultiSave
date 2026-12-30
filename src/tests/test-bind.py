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
    shutil.copytree(Path(__file__).parents[1]/'UniversalMultiSave_Test.SC2Map',src)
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
# Converted projects may order declarations, GUI nodes and bodies independently.
converted = ET.fromstring(ET.tostring(root))
for element, ident in zip(converted.findall("Element"), ("Two", "One")):
    ET.SubElement(element, "Identifier").text = ident
one = fixture.index("bool gt_One")
two = fixture.index("bool gt_Two")
reordered = fixture[:one] + fixture[two:] + fixture[one:two]
changed, generated, _ = expand_waits(converted, reordered)
assert changed.index("gt_Two_Func") < changed.index("UMSW_Run2();") < changed.index("gt_One_Func") < changed.index("UMSW_Run1();")
for element, owner in zip(converted.findall("Element[@Type='Trigger']"), (2, 1)):
    action = element.find("Action").get("Id")
    assert converted.find(f"Element[@Id='{action}']/ScriptCode").text.strip() == f"UMSW_Run{owner}();"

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
    if kind == "datetime":
        assert "UMS_SaveInt(k,DateTimeToInt(gv_matrix[i0][i1].lv_datetime))" in script
        assert "gv_matrix[i0][i1].lv_datetime=IntToDateTime(UMS_LoadInt(k))" in script
        continue
    assert f'UMS_Save{suffix}(k,gv_matrix[i0][i1].lv_{kind})' in script,kind
    assert f'gv_matrix[i0][i1].lv_{kind}=UMS_Load{suffix}(k)' in script,kind
assert 'Bindings19' in script
script,report=generate("int gv_ping;\nvoid A(){gv_ping=PingLastCreated();PingDestroy(gv_ping);}",[],[])
assert 'UnsafeLifetime' in report and 'UMS_PingState' not in script and 'UMS_SaveInt(k,gv_ping)' not in script
assert 'Unsupported' in generate('revealer gv_area;',[],[])[1]
print('PASS typed nested arrays, schema guard, stale ping and unavailable revealer')

# A single GUI action must still preload each bank once for every human slot.
from scenario_bind import PLAYER_SLOTS, bank_names, register_banks

BANK_NAMES=bank_names('First_01')
assert not set(BANK_NAMES) & set(bank_names('First0X01'))
banks=ET.fromstring('<BankList><Bank Name="Campaign" Player="4"/></BankList>')
register_banks(banks,'First_01')
register_banks(banks,'First_01')
assert len(banks)==1+64*len(PLAYER_SLOTS) and banks[0].get('Name')=='Campaign'
assert {(b.get('Name'),int(b.get('Player'))) for b in banks[1:]}=={(n,i) for n in BANK_NAMES for i in PLAYER_SLOTS}
print('PASS dual bank preloads for all eligible slots')

# Keep the original GUI condition tree for a real-clock wait, guard only its return.
from scenario_bind import flatten_calls, guard_waits, helper_graph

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
for kind, factory, use in [("unit","GetSource","UnitGetPosition"),
                            ("unitgroup","UnitGroupEmpty","UnitGroupRemoveAll"),
                            ("playergroup","PlayerGroupEmpty","PlayerGroupRemoveAll")]:
    worker,n,widths=wait_worker("gt_Patrol",f"""
    {kind} lv_team;
    // Variable Initialization
    lv_team = {factory}();
    // Actions
    if (!runActions) {{ return true; }}
    while (true) {{
        Wait(RandomFixed(2.0,5.0),c_timeGame);
        {use}(lv_team);
    }}
    return true;
    """,7)
    assert n==1 and widths[kind]==1 and factory not in worker
    assert "lv_team=uwEntry7;" in worker and f"lv_team=uwData{kind}1[uwSlot];" in worker
from scenario_bind import wait_worker
for tail,expected in [
    ("lv_pod=Next(); Use(lv_pod);", "null"),
    ("if (flag) { lv_pod=Next(); } Use(lv_pod);", "lv_pod"),
    ("while (flag) { Use(lv_pod); Wait(1,c_timeGame); continue; }", "lv_pod"),
]:
    worker,n,_=wait_worker("gt_Drop", """
    unit lv_pod;
    // Actions
    if (!runActions) { return true; }
    lv_pod=Next();
    Wait(4,c_timeGame);
    UnitKill(lv_pod);
    Wait(15,c_timeGame);
    """+tail+" return true;",7)
    values=[line.strip() for line in worker.splitlines() if "uwDataunit1[uwSlot]=" in line]
    assert values == ["uwDataunit1[uwSlot]=lv_pod;"] + [f"uwDataunit1[uwSlot]={expected};"]*(n-1)
    if expected=="null":
        from ums_scenario.compiler.frames import frame_io, prior_workers, wait_schema
        frames={7:("gt_Drop",worker,n,dict(unit=1))}
        old_worker=worker.replace("uwDataunit1[uwSlot]=null;", "uwDataunit1[uwSlot]=lv_pod;")
        old_frames={7:("gt_Drop",old_worker,n,dict(unit=1))}
        assert prior_workers(frames)==old_frames
        emitted=frame_io(frames,0)
        assert f'UMS_SaveString("UW18Schema","{wait_schema(frames,False)}")' in emitted
        assert f'UMS_LoadString("UW18Schema")!="{wait_schema(old_frames,False)}"' in emitted
        unrelated={7:("gt_Drop",old_worker+"Credit();",n,dict(unit=1))}
        assert wait_schema(unrelated,False) not in emitted
large={'gf_Large':('void','','    Wait(2.0, c_timeGame);\n' * 6000)}
try: flatten_calls('// Actions\n    gf_Large();',large)
except ValueError as e: assert 'exceeds' in str(e)
else: raise AssertionError('unsafe expansion accepted')
print('PASS 81 nested value-returning helpers, one evaluation and a bounded expansion')

# A clock must replace exactly one periodic event. Keep the original time domain.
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
real_xml=ET.fromstring(ET.tostring(xml))
real_clocks=bind_attack_clocks(real_xml,sample.replace('c_timeGame','c_timeReal'))[1]
assert '180.0,c_timeReal);' in real_clocks and real_xml.find('.//Event') is None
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
from ums_scenario.analysis.residual import helper_waits

def residual(extra="", includes=()):
    code = """void gf_B() { Wait(1, c_timeGame); }
void gf_A() { gf_B(); }
void Entry() { gf_A(); }"""
    begin = code.rindex("gf_A")
    return list(helper_waits(code+extra, [(begin, begin+6, "")], {"gf_A", "gf_B"}, includes))

assert residual() == []
for extra in ('void Other(){ gf_A(); }', 'void Bind(){ ref = gf_A; }',
              'void Bind(){ TriggerCreate("gf_A"); }'):
    assert residual(extra) == [("NativeWait", 1, "gf_B", "function call stack")]
assert residual(includes=["void Local(){ gf_A(); }"])[0][0] == "NativeWait"
assert residual('/* gf_A(); */ void Other(){ Print("ignore gf_A()"); }') == []
print('PASS helper coverage distinguishes converted calls and residual native entry points')

# Preload syntax must survive editor regeneration without adding an adapter.
with TemporaryDirectory() as tmp:
    src=Path(tmp)/'Input.SC2Map'
    shutil.copytree(Path(__file__).parents[1]/'UniversalMultiSave_Test.SC2Map',src)
    out=Path(tmp)/'BankOnly.SC2Map'
    expand(src,out,banks_only=True)
    assert (out/'MapScript.galaxy').read_bytes().replace(b'\r\n',b'\n')==(src/'MapScript.galaxy').read_bytes().replace(b'\r\n',b'\n')
    assert len(ET.parse(out/'Triggers').findall(".//FunctionDef[@Id='7D278C76']"))==4*len(BANK_NAMES)
    tree=ET.parse(src/'Triggers')
    trigger=tree.find("Element[@Type='Trigger']")
    for action in trigger.findall('Action')[:-2]: trigger.remove(action)
    tree.write(src/'Triggers',encoding='utf-8')
    fresh=Path(tmp)/'Fresh.SC2Map'
    expand(src,fresh,banks_only=True)
    t=ET.parse(fresh/'Triggers')
    assert len(t.findall("Element[@Type='FunctionDef'][@Id='AB220000']/FunctionCall"))==4*len(BANK_NAMES)
    assert t.find("Element[@Type='CustomScript'][@Id='AB170000']") is None
    assert len(ET.parse(fresh/'BankList.xml').findall('Bank'))==4*len(BANK_NAMES)
    assert 'MapBanks\tUMS_Demo\tUMS12UMS0XDemoA UMS12UMS0XDemoB' in fresh.with_suffix('.tsv').read_text('utf-8-sig')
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
from scenario_bind import coverage, frame_io, observed_calls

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

unsafe=frame_io({},1,["gt_A"])
assert "TriggerActiveCount(gt_A)" in unsafe and "UMSW_Drain" not in unsafe
assert "UMSW_Validate" in unsafe and "UMSW_CheckActive" in unsafe
print("PASS unsafe waits refuse capture without replay")

# Exercise the beginner path using an actual MapInfo and minimal editor output.
import xml.etree.ElementTree as ET

from scenario_bind import player_slots
from setup_ums import default_id, prepare as pack_game
from functools import partial
prepare=partial(pack_game,packed=False)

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
    from setup_ums import author_folder
    author=author_folder(first)
    assert {p.name:p.read_bytes() for p in author.iterdir()}==original
    script=author/'MapScript.galaxy'
    script.write_text('int gv_authorUpdate = 71;\n'+script.read_text('utf8'),'utf8')
    updated=prepare(author/'ComponentList.SC2Components')
    runtime=(updated/'MapScript.galaxy').read_text('utf8')
    assert updated!=first and 'gv_authorUpdate' in runtime and default_id(src) in runtime
    assert (author/'Triggers').read_bytes()==original['Triggers'] and 'load_UMS' not in script.read_text('utf8')
    assert (first/'BankList.xml').read_bytes()==(updated/'BankList.xml').read_bytes()
    second=prepare(src,players=[5,2,2],expanded=False)
    assert first!=second and {p.name:p.read_bytes() for p in src.iterdir()}==original
    from setup_ums import remove_ums, undo_path
    import zipfile
    def map_bytes(folder):
        return {p.relative_to(folder).as_posix():p.read_bytes() for p in folder.rglob("*") if p.is_file()}
    if __import__("sys").platform=="win32":
        from setup_ums import stage_map
        from map_io.archive import has_runtime
        packed=pack_game(src)
        assert has_runtime(packed) and not has_runtime(src)
        assert packed.is_file() and packed.read_bytes()[:4]==b"MPQ\x1a"
        extracted=Path(work)/"roundtrip"
        stage_map(packed,extracted)
        assert map_bytes(extracted)==map_bytes(first)
        repacked=pack_game(first/"ComponentList.SC2Components")
        assert repacked.is_file() and first.is_dir()
        from ums_scenario.outputs import recovery
        assert recovery(repacked).read_bytes()==undo_path(first).read_bytes()
        assert not undo_path(repacked).exists() and not undo_path(packed).exists()
        assert not packed.with_suffix(".tsv").exists() and not author_folder(packed).exists()
        for i, built in enumerate((repacked, packed)):
            clean_file = remove_ums(built)
            assert not has_runtime(clean_file)
            assert clean_file.is_file() and clean_file.read_bytes()[:4] == b"MPQ\x1a"
            check = Path(work)/f"clean{i}"
            stage_map(clean_file,check)
            assert map_bytes(check)==original
        assert map_bytes(src)==original
    for game in (first,second,updated):
        assert undo_path(game).is_file()
        clean=remove_ums(game/'ComponentList.SC2Components')
        assert map_bytes(clean)==(map_bytes(author) if game==updated else original)
    (first/'TerrainEdit.dat').write_bytes(b"later edit")
    retained=remove_ums(first)
    assert map_bytes(retained)=={**original,'TerrainEdit.dat':b'later edit'}
    before=map_bytes(first)
    try: remove_ums(first,undo_path(updated))
    except ValueError: pass
    else: raise AssertionError('Mismatched undo file accepted')
    damaged=src.parent/'damaged.zip'
    with zipfile.ZipFile(undo_path(first)) as source,zipfile.ZipFile(damaged,'w') as archive:
        for info in source.infolist():
            archive.writestr(info.filename,source.read(info.filename) if info.filename=='manifest.json' else b'corrupt')
    try: remove_ums(first,damaged)
    except ValueError: pass
    else: raise AssertionError('Damaged originals accepted')
    assert map_bytes(first)==before
    (first/'Triggers').write_bytes(b'changed manually')
    try: remove_ums(first)
    except ValueError as exc: assert 'Triggers' in str(exc)
    else: raise AssertionError('Manual trigger edits overwritten')
    assert (first/'Triggers').read_bytes()==b'changed manually'
    (first/'Triggers').write_bytes(before['Triggers'])
    print("PASS reversible Expanded and Basic, independent Edit rebuilds, later assets, changed triggers and damaged backup")
    for target,slots in [(first,[1,2,3,4]),(second,[2,5])]:
        root=ET.parse(target/'Triggers')
        assert len(root.findall("Library[@Id='A55E0401']"))==1
        assert len(root.findall("Element/FunctionDef[@Library='A55E0401'][@Id='40E86460']"))==1
        assert sorted(int(b.get('Player')) for b in ET.parse(target/'BankList.xml').findall('Bank'))==sorted(slots*len(BANK_NAMES))
        assert default_id(src) in (target/'MapScript.galaxy').read_text('utf8')
        assert (target/'Base.SC2Data/UI/Layout/UMS.SC2Layout').is_file()
        assert 'UMSResumeGray' in (target/'Base.SC2Data/GameData/LightData.xml').read_text('utf8')
    skin=src.parent/'Mods'/'Campaign'/'Skin & Light.SC2Mod'
    skin.parent.mkdir(parents=True)
    skin.write_bytes(b'assets')
    (src/'DocumentInfo').write_text('<DocInfo><Dependencies><Value>bnet:Story/0.0/999,file:Mods/Story.SC2Mod</Value></Dependencies></DocInfo>','utf8')
    story=skin.parents[1]/'Story.SC2Mod'
    story.write_bytes(b'story')
    offline=prepare(src,local_mods=[skin,skin,story])
    assert [e.text for e in ET.parse(offline/'DocumentInfo').findall('Dependencies/Value')]==[
        'bnet:Story/0.0/999,file:Mods/Story.SC2Mod','file:Mods/Campaign/Skin & Light.SC2Mod']
    assert skin.read_bytes()==b'assets' and 'Skin' not in (src/'DocumentInfo').read_text('utf8')
    assert offline.with_suffix('.tsv').read_text('utf-8-sig').count('LocalMod')==2
    for bad in [src.parent/'Outside.SC2Mod',skin.parent/'UniversalMultiSave.SC2Mod']:
        bad.write_bytes(b'test')
        try: prepare(src,local_mods=[bad])
        except ValueError: pass
        else: raise AssertionError('Invalid mod link')
    print('PASS optional installed mods preserve original dependencies and reject invalid links')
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

from scenario_bind import observe_actions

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
assert generated.index('TimerWindowSetTimer(gv_window,gv_attack)') < generated.index('UMS_WindowState(k,gv_window,false)') < generated.index('TimerWindowSetImageType(gv_window,c_timerWindowImageBackground') < generated.rindex('TimerWindowSetColor(gv_window')
from ums_scenario.presentation import observed_calls
for main in ['libNtve_gf_MainActorofUnit(getUnit(5))', 'ActorFromScope(ActorScopeFromUnit(getUnit(5)), "::Main")']:
    assert observed_calls(f'libNtve_gf_TurnAllAnimationPropertiesOff({main});')=='UMSX_TurnAllAnimationPropertiesOff(getUnit(5));'
    for verb in ['PlayAnimation','ClearAnimation','SetAnimationTimeScale','SetAnimationCompletion','SetAnimationDuration','SetAnimationTime','TurnAnimationPropertiesOn','TurnAnimationPropertiesOff','TurnAnimationPropertiesOnWithBlendInOut']:
        call=f'libNtve_gf_{verb}({main}, "channel", value);'
        assert observed_calls(call)==f'UMSX_{verb}(getUnit(5), "channel", value);'
        assert observed_calls('// '+call)=='// '+call
        assert observed_calls('/* '+call+' */')=='/* '+call+' */'
        if '::Main' in main:
            other=call.replace('::Main','::Turret')
            assert observed_calls(other)==other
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
rewritten, proof=rewind_handlers("""
void Setup() {
    string comment="UnitFromId(200)";
    TriggerAddEventUnitDied (
        (gt_Stage), UnitRefFromUnit( /* target */ UnitFromId (123)));
    TriggerAddEventUnitAttacked2(gt_Stage, UnitRefFromUnit(UMS_Placed(124)), "Hit");
    TriggerAddEventUnitAttacked2(gt_Stage, UnitRefFromUnit(UnitFromId(125)), NextWeapon());
    if (enabled) { TriggerAddEventUnitDied(gt_Stage,UnitRefFromUnit(UnitFromId(126))); }
    TriggerAddEventUnitDied(gt_Retired,UnitRefFromUnit(UnitFromId(127)));
    TriggerDestroy ( (gt_Retired) );
}
""", """
void Capture() {
    UMS_RegisterTrigger ( k, (gt_Stage) );
    UMS_RegisterTrigger ( k, gt_Retired );
    // UMS_RegisterTrigger(k,gt_False);
}
""", Lifecycle())
assert 'PlacedEvents\t2' in proof and 'PlacedUnits\t5' in proof
assert 'TriggerAddEventUnitAttacked2(gt_Stage,UnitRefFromUnit(u), "Hit");' in rewritten
assert 'TriggerStop(gt_Retired)' not in rewritten and 'TriggerStop(gt_False)' not in rewritten
assert 'NextWeapon' not in rewritten
print("PASS AST rewind handles comments, literal attack filters and multiline events without replaying dynamic expressions")
generated = plan.render(galaxy("Lifecycle"))
assert generated.index("UMSR_Stop();") < generated.index("UMS_AutoRestore();") < generated.index("UMSR_Rebind();")
try:
    plan.render(galaxy("Lifecycle").replace("$before_load", ""))
except ValueError:
    pass
else:
    raise AssertionError("Incomplete lifecycle must fail generation")
print("PASS old map handlers stopped only before load and unit events restored before bounds")

from ums_scenario.analysis.call_graph import describe
from ums_scenario.films import instrument
from ums_scenario.parser.statements import canonical, parse

multiline = """
// Wait(1, c_timeGame);
void Step(
    int x
) {
    Show("Wait( ; }");
    if (x > 0) { Wait(
        4, c_timeReal
    ); Reward(x); }
}
void Next() { Step(1); }
void Cold() { /* Next(); */ }
"""
graph = describe({"Custom.galaxy": multiline})
assert {entry["name"] for entry in graph.values() if entry["canSuspend"]} == {"Step", "Next"}
assert set(helper_graph(multiline)) == {"Step", "Next"}
assert len(list(canonical(parse('if (x) { Say("}"); Wait(2,c_timeGame); }'))))==4
stmt = "libNtve_gf_SetDialogItemCutscene(control,path,players);"
assert instrument("// "+stmt+"\n"+stmt)=="// "+stmt+"\nUMS_FilmDialog(control,path,players);"
for statement in ("if (x) { Wait(\n1.0, c_timeReal); }", "do { Wait(1.0,c_timeGame); } while (x);",
                  "switch (x) { case 1: Wait(1.0,c_timeGame); break; default: Move(); break; }"):
    assert wait_worker("gt_T", "// Actions\nif (!runActions) { return true; }\n"+statement+"\nreturn true;", 1)[1]==1
print("PASS multiline Galaxy, comment/string protection, transitive calls, switch and do loops")

from ums_scenario.analysis.call_graph import custom_entries

entry_source = """
trigger pending;
bool Job(bool testConds,bool runActions) { Wait(1,c_timeGame); return true; }
void Setup() { pending = TriggerCreate("Job"); }
"""
assert list(custom_entries(entry_source,helper_graph(entry_source)))==[("pending","Job",4)]
value_calls = """
int Delayed(int n) { Wait(1,c_timeReal); return n; }
int Merge(int x, int y, int z) { Wait(2,c_timeGame); return x+y+z; }
"""
flat,sites=flatten_calls(
"int lv_x;\n// Actions\nif (!runActions) { return true; }\nlv_x=Merge(NextValue(),Delayed(Second()),Third());\nreturn true;", helper_graph(value_calls))
assert [site[0] for site in sites]==["Delayed","Merge"]
assert flat.index("NextValue()")<flat.index("Second()")<flat.index("Wait(")<flat.index("Third()")
assert wait_worker("gt_T",flat,1)[1]==2
print("PASS custom active callback guard and nested suspending argument evaluation order")

# The editor runs custom scripts in tree order. A reference to a later include
# passes raw Galaxy analysis and fails during native XML generation.
with TemporaryDirectory() as work:
    src=Path(work)/'Local.SC2Map'
    src.mkdir()
    folder=src/'Base.SC2Data'
    folder.mkdir()
    (src/'MapInfo').write_bytes(Path('UniversalMultiSave_Test.SC2Map/MapInfo').read_bytes())
    (src/'ComponentList.SC2Components').write_text('<Components/>')
    (src/'DocumentInfo').write_text('<DocInfo/>')
    (src/'Triggers').write_text('<TriggerData><Root><Item Type="CustomScript" Id="A0000011"/></Root>'
        '<Element Type="CustomScript" Id="A0000011"><ScriptCode>include "Story"</ScriptCode></Element></TriggerData>')
    (src/'MapScript.galaxy').write_text('include "Story"\nvoid InitMap () { libNtve_InitLib(); if (true) { Register(); } }')
    local=folder/'Story.galaxy'
    callback="""
trigger chapter;
bool Reward(bool test,bool run) {
    int value=5;
    if (run) { Wait(9.0,c_timeGame); Credit(value); }
    return true;
}
void Register() { chapter=TriggerCreate("Reward"); }
"""
    local.write_text(callback)
    copy=prepare(src)
    converted=(copy/'Base.SC2Data/Story.galaxy').read_text('utf8')
    assert 'return UMSW_Run2();' in converted and 'Credit(value)' not in converted
    assert 'CustomWait\t1' in copy.with_suffix('.tsv').read_text('utf8')
    assert local.read_text()==callback
    items=[x.get("Id") for x in ET.parse(copy/'Triggers').getroot().find("Root")]
    assert items.index('A0000011')<items.index('AB170000')
    # A condition-only query stays outside the worker. Never replay it at resume.
    local.write_text(callback.replace("int value=5;","if (test) { return Check(); } int value=5;"))
    checked=prepare(src)
    assert 'CustomWait' in checked.with_suffix('.tsv').read_text('utf8')
    assert 'Check()' in (checked/'Base.SC2Data/Story.galaxy').read_text('utf8')
    # A condition that itself suspends still requires a safe boundary.
    local.write_text(callback.replace("int value=5;","if (test) { Wait(1.0,c_timeGame); return Check(); } int value=5;"))
    unsafe=prepare(src)
    assert 'TriggerActiveCount(chapter)' in (unsafe/'MapScript.galaxy').read_text('utf8')
    assert 'Blocked\t' in unsafe.with_suffix('.tsv').read_text('utf8')
    assert (unsafe/'Base.SC2Data/Story.galaxy').read_text('utf8')==local.read_text()
print("PASS custom callback prologue, native include order and conditional fallback")


from ums_scenario.analysis.call_graph import NATIVE_WAITS, wait_calls

for call in NATIVE_WAITS:
    source=f"void A() {{ {call} (); }} void B() {{ A(); }}"
    assert set(helper_graph(source))=={"A","B"}
    assert list(wait_calls(f'Print("{call}()"); /* {call}() */'))==[]
for arg,blocks in [('false',False),('((false))',False),('true',True),('sync',True),('!false',True)]:
    assert bool(list(wait_calls(f'TriggerExecute(Get(t,1),true,{arg});')))==blocks
body="// Actions\nif (!runActions) { return true; }\n"
try:
    wait_worker("gt_T",body+"Wait(1,c_timeGame); BankWait(b); return true;",1)
except ValueError as exc:
    assert "BankWait" in str(exc)
else:
    raise AssertionError("opaque wait counted as resumable")
worker,_,widths=wait_worker("gt_T",body+"int prize=Next(); Wait (2,c_timeGame); Credit(prize); return true;",1)
assert widths=={"int":1} and worker.count("Next()")==1
assert worker.index("int prize;")<worker.index("UMSW_Claim") and "uwDataint1[uwSlot]=prize" in worker
assert "libX_Job" in helper_graph("", "void libX_Job(){ AnimLengthQueryWait(); }")
print("PASS native waits, conditional trigger execution and mixed opaque/resumable paths")

story="""trigger chapter;
bool Reward(bool test,bool run) {
    if (!run) { return true; }
    int value=5;
    Wait ( 9.0, c_timeGame ) ;
    Credit(value);
    return true;
}
void Register() { chapter=TriggerCreate("Reward"); }
"""
xml=ET.fromstring('<TriggerData><Root><Item Type="CustomScript" Id="ABCD1234"/></Root>'
    '<Element Type="CustomScript" Id="ABCD1234"><ScriptCode/></Element></TriggerData>')
xml.find("Element/ScriptCode").text=story
generated,workers,report=expand_waits(xml,story)
assert "CustomWait\t1" in report and "uwDataint1" in workers
script_lines=xml.findtext("Element/ScriptCode").splitlines()
assert script_lines[0]=="" and script_lines[-1]==" "*8
assert all(line.startswith(" "*12) for line in script_lines[1:-1])
assert generated.strip()=="\n".join(line[12:] for line in script_lines[1:-1]).strip()
assert "return UMSW_Run1();" in generated
assert "Credit(value)" not in generated and "Credit(value)" in workers
print("PASS GUI custom callback XML and exported Galaxy receive identical resumable delegation")

helpers=helper_graph("""
int Later(int x) { int old=x; int y=old+1; Wait(1,c_timeReal); return y; }
void Maybe(int x) { if (x==0) { return; } Wait(2,c_timeGame); }
""")
flat,_=flatten_calls(body+"Maybe(1); Credit(Later(Next()) + 2); return true;",helpers)
assert flat.count("Next()")==1 and "Credit(uwEval1 + 2)" in flat and wait_worker("gt_T",flat,1)[1]==2
for stmt in ["if (ready) { return Later(1); }","if (ready && Later(1)) { End(); }","Credit(Next(),Later(3));","while (Later(2)) { Next(); }"]:
    try:
        flatten_calls(body+stmt,helpers)
    except ValueError:
        pass
    else:
        raise AssertionError("moved a wait across a condition or side effect")
for stmt in ["do { if (x) { continue; } Wait(2,c_timeGame); } while (Next());",
             "switch (x) { case 1: case 2: Wait(1,c_timeGame); break; default: Next(); break; }",
             "while (x) { if (ready) { break; } else { Wait(1,c_timeGame); } }"]:
    assert wait_worker("gt_T",body+stmt,1)[1]==1
print("PASS initialized frames, early void exits, first-argument results, do/continue and grouped cases")

# A missing GUI label changes the Galaxy name each time the editor exports.
from ums_scenario.analysis.records import pin_fields

script = """struct gs_Story {
    bool lv_abcdefghijklmnop;
    int[3] lv_counter;
};
gs_Story gv_story;
"""
other = script.replace("abcdefghijklmnop", "ponmlkjihgfedcba")
root = ET.fromstring("""<TriggerData>
<Element Type="Structure" Id="00001100">
  <Variable Type="Variable" Id="00000001"/>
  <Variable Type="Comment" Id="00000010"/>
  <Variable Type="Variable" Id="00000002"/>
</Element>
<Element Type="Variable" Id="00000001"><VariableType><Type Value="bool"/></VariableType></Element>
<Element Type="Variable" Id="00000002"><VariableType><Type Value="int"/><ArraySize Dim="0" Value="2"/></VariableType></Element>
</TriggerData>""")
pins = pin_fields(root, script, other)
path = "gv_story.lv_abcdefghijklmnop"
assert pins == {path:"00000001"}
assert root.findtext("Element[@Id='00000001']/Identifier") == "abcdefghijklmnop"
assert pin_fields(root, script, other) == pins
adapter, report = generate(script, [], [], other, expanded=True, pins=pins)
assert f"UMS_SaveBool(k,{path});" in adapter
assert f"{path}=UMS_LoadBool(k);" in adapter and "Unstable" not in report
for changed in (other.replace("int[3]", "int[4]"), other.replace("bool ", "int "),
                other.replace("gv_story", "gv_unknown")):
    assert not pin_fields(root,script,changed)
    assert "Unstable" in generate(script,[],[],changed,expanded=True)[1]
root.find("Element[@Id='00000002']/VariableType/ArraySize").set("Value","1")
assert not pin_fields(root,script,other)
print("PASS anonymous cinematic flag pinned by GUI identity with mismatched declarations rejected")


from ums_scenario.analysis.globals import after_scripts, scan_scripts
from ums_scenario.source import clean, fields

# A name prefix cannot identify persistent state inside a function body.
assert list(fields(clean("void F() {\n int gv_fake;\n}\n int gv_real;\n")))==[("gv_real","int",[])]
root=ET.fromstring('<TriggerData><Root><Item Type="Category" Id="A"/></Root>'
    '<Element Type="Category" Id="A"><Item Type="CustomScript" Id="B"/></Element>'
    '<Element Type="CustomScript" Id="B"><ScriptCode>int crystals; const int M=3;</ScriptCode></Element></TriggerData>')
state=scan_scripts(root,'int crystals; const int M=3;',{})
assert state.rows==[("crystals","int",[])] and after_scripts(root,state.scripts)==1
source="""const int N=3;
int[N+1] loot;
int[X] hidden;
funcref<Handler> callback;
int button;
void Show() { button=DialogControlLastCreated(); }
"""
state=scan_scripts(root,'',{'local.galaxy': source})
adapter,report=generate(source,[],[],expanded=True,scripts=state)
assert 'Supported\tint\tloot[i0]' in report and 'while (i0<4)' in adapter
assert 'Unsupported\tDynamicArray\thidden' in report
assert 'Unsupported\tfuncref\tcallback' in report
assert "UMS_RegisterControl(k,button)" in adapter and "button=UMS_LoadInt" not in adapter
print("PASS custom declarations, script folder order, const extents and typed UI handles")

with TemporaryDirectory() as work:
    src=Path(work)/'Raw.SC2Map'
    src.mkdir()
    (src/'MapInfo').write_bytes(Path('UniversalMultiSave_Test.SC2Map/MapInfo').read_bytes())
    (src/'ComponentList.SC2Components').write_text('<Components/>')
    (src/'DocumentInfo').write_text('<DocInfo/>')
    raw="""include "TriggerLibs/NativeLib"
int objective;
trigger pending;
bool Work(bool test,bool run) {
    if (!run) { return true; }
    Wait(1,c_timeGame);
    objective+=1;
    return true;
}
void InitMap () {
    libNtve_InitLib();
    pending=TriggerCreate("Work");
    TriggerAddEventChatMessage(pending,c_playerAny,"-job",true);
}
"""
    (src/'MapScript.galaxy').write_text(raw)
    out=Path(work)/"Result.SC2Map"
    expand(src,out,expanded=True,strict=True)
    wizard=prepare(src)
    for result in (out,wizard):
        text=(result/'MapScript.galaxy').read_text('utf8')
        local=(result/'Base.SC2Data/UMSMapSource.galaxy').read_text("utf8")
        xml=ET.parse(result/'Triggers')
        assert xml.findtext("Element[@Id='AB260010']/InitFunc")=="umsSourceInit"
        assert (result/'Triggers.version').read_bytes()==Path('UniversalMultiSave_Test.SC2Map/Triggers.version').read_bytes()
        assert text.count("umsSourceInit();")==1 and 'objective=UMS_LoadInt(k)' in text
        assert 'libNtve_InitLib();' not in local and 'return UMSW_Run2();' in local
        assert 'CustomWait\t1' in result.with_suffix('.tsv').read_text("utf8")
    assert 'UniversalMultiSave.SC2Mod' in (out/'DocumentInfo').read_text("utf8")
    assert 'UniversalMultiSave.SC2Mod' not in (wizard/'DocumentInfo').read_text("utf8")
    assert (src/'MapScript.galaxy').read_text()==raw and not (src/'Triggers').exists()
    provider=Path(work)/'StartupLibrary.SC2Mod'
    provider.mkdir()
    (provider/'Delay.galaxy').write_text("void HoldStartup(){ Delay(); } void Delay(){ Wait(2,c_timeGame); }")
    initial=raw.replace("pending=TriggerCreate", "HoldStartup(); pending=TriggerCreate")
    (src/'MapScript.galaxy').write_text(initial)
    try: prepare(src,dependencies=[provider])
    except ValueError as exc: assert 'suspend' in str(exc), exc
    else: raise AssertionError("external initializer wait was accepted")
    assert (src/'MapScript.galaxy').read_text()==initial and not (src/'Triggers').exists()
    (src/'Base.SC2Data').mkdir()
    (src/'Base.SC2Data/Delay.galaxy').write_text("void HoldStartup(){ Wait(2,c_timeGame); }")
    (src/'MapScript.galaxy').write_text('include "Delay"\n'+raw.replace("pending=TriggerCreate", "HoldStartup(); pending=TriggerCreate"))
    try: prepare(src)
    except ValueError as exc: assert 'suspend' in str(exc)
    else: raise AssertionError("indirect wait under a script initializer was accepted")
    (src/'MapScript.galaxy').write_text(raw.replace('libNtve_InitLib();','Wait(1,c_timeGame);'))
    try: prepare(src)
    except ValueError as exc: assert 'suspend' in str(exc)
    else: raise AssertionError("an unowned initializer wait was accepted")
print("PASS script-only map conversion, preserved startup, compiler/wizard parity and unsafe init rejection")


# User resources and private libraries may hide a yield behind a local helper.
from ums_scenario.analysis.call_graph import wait_calls, functions, suspending
from ums_scenario.analysis.library_effects import LIBRARY_WAITS
from ums_scenario.analysis.dependencies import dependency_scope
from ums_scenario.compiler.timer_wait import lower_timer_waits
from ums_scenario.presentation import observed_calls

assert len(LIBRARY_WAITS)>=476
for symbol in LIBRARY_WAITS:
    assert list(wait_calls(f'{symbol}(a,b,c);'))==[(symbol,1)]
assert not list(wait_calls('libNtve_gf_TriggerExecuteByName("Task",true,false);'))
assert list(wait_calls('libNtve_gf_TriggerExecuteByName("Task",true,condition);'))
assert list(wait_calls('libVoiC_gf_CampaignPlayCutscene2(0);'))
assert not list(wait_calls('// libNtve_gf_WaitForTimer()\nPrint("libNtve_gf_WaitForTimer()");'))
timer_code="timer attack=TimerCreate();"
body="// Actions\nif (!runActions) { return true; }\nlibNtve_gf_WaitForTimer(attack,17.0,false);\nReward();\nreturn true;"
assert 'TimerGetRemaining(attack) > 17.0' in lower_timer_waits(body,timer_code)[0]
assert wait_worker('gt_Library',body,1,timer_code)[1]==1
dynamic=body.replace("17.0,false","Roll(),UseElapsed()")
lowered,n=lower_timer_waits(dynamic,timer_code)
assert n==1 and lowered.count("Roll()")==lowered.count("UseElapsed()")==1
assert lowered.index("Roll()")<lowered.index("UseElapsed()")<lowered.index("while")
assert wait_worker("gt_Dynamic",dynamic,1,timer_code)[1]==1
assert lower_timer_waits("timer attack;"+body,timer_code)[1]==0
assert lower_timer_waits(body,timer_code+"\nattack=TimerCreate();")[1]==0
assert "libShop_gf_Outer" in helper_graph("void libShop_gf_Outer(){libNtve_gf_WaitForTimer(attack,3.0,true);}")
print("PASS standard library effect index, timer thresholds and conditional execution")

@dependency_scope
def check_private(dependencies=()):
    return suspending(list(functions("void Action(){Store();}")))

with TemporaryDirectory() as work:
    src=Path(work)/'Wallet.SC2Map'
    src.mkdir()
    folder=src/'Base.SC2Data'/'Resources'
    folder.mkdir(parents=True)
    (src/'MapInfo').write_bytes(Path('UniversalMultiSave_Test.SC2Map/MapInfo').read_bytes())
    (src/'ComponentList.SC2Components').write_text('<Components/>')
    (src/'DocumentInfo').write_text('<DocInfo/>')
    (src/'MapScript.galaxy').write_text('include "Resources/Story"\nvoid InitMap () { Register(); }')
    local=folder/'Story.galaxy'
    callback="""include "Wallet"
trigger buyer;
bool Buy(bool test,bool run) {
    if (!run) { return true; }
    Deposit();
    return true;
}
void Register() { buyer=TriggerCreate("Buy"); }
"""
    local.write_text(callback)
    wallet=folder/'Wallet.galaxy'
    text='int[16] coins;\nvoid Deposit(){ Wait(1.0,c_timeGame); coins[1]+=5; }'
    wallet.write_text(text)
    copy=prepare(src)
    converted=(copy/'Base.SC2Data/Resources/Story.galaxy').read_text('utf8')
    assert "return UMSW_Run" in converted and "CustomWait\t1" in copy.with_suffix('.tsv').read_text('utf8')
    assert "coins[i0]" in copy.with_suffix('.tsv').read_text('utf8')
    assert local.read_text()==callback and wallet.read_text()==text
    private=Path(work)/'Dependency.SC2Mod'
    private.mkdir()
    (private/'Base.galaxy').write_text("void Await(){SoundWait(soundInstance,0.0);}")
    (private/'Shop.galaxy').write_text("void Store(){Await();}")
    assert check_private([private])=={"Action"} and not check_private()
    wallet.write_text("void Deposit(){ Store(); }")
    protected=prepare(src,dependencies=[private])
    assert 'TriggerActiveCount(buyer)' in (protected/'MapScript.galaxy').read_text('utf8')
    assert 'LibraryEffect\t1\tStore' in protected.with_suffix('.tsv').read_text('utf8')
    assert (private/'Shop.galaxy').read_text()=="void Store(){Await();}"
    assert not (protected/'Shop.galaxy').exists()
    (private/'Base.galaxy').write_text("void Await(){Wait(3.0,c_timeGame); Credit();}")
    staged=prepare(src,dependencies=[private])
    actual=(staged/'MapScript.galaxy').read_text('utf8')
    assert "CustomWait\t1" in staged.with_suffix('.tsv').read_text("utf8")
    assert "UMSW_Park(" in actual and actual.count("Credit();")==1
    assert (private/'Base.galaxy').read_text()=="void Await(){Wait(3.0,c_timeGame); Credit();}"
    assert not check_private()
print("PASS Resource includes, custom currency, transitive external wait and per-map isolation")


# A helper can exit through a loop without discarding the caller or overwriting another invocation.
from ums_scenario.compiler.recursive import RecursiveEntries
from ums_scenario.analysis.liveness import live_after_wait
assert "x" not in live_after_wait("Wait(1,c_timeGame); if(c){x=1;}else{x=2;} Use(x);")
assert "x" in live_after_wait("Wait(1,c_timeGame); if(c){x=1;} Use(x);")
nested = helper_graph("void Branch(){ int[2][3] x; x[1][2]=7; Wait(1.0,c_timeAI); Give(x[1][2]); }")
body = "// Actions\nif (!runActions) {return true;}\n"
flat,_ = flatten_calls(body+"Branch(); return true;", nested)
worker,n,widths=wait_worker("gt_Step",flat,1)
assert widths["int"]==6 and "AIGetTime()" in worker
ai_script=frame_io({1:("gt_Step",worker,n,widths)},0)
assert "Wait(remaining,c_timeAI)" in ai_script and "else Wait(" not in ai_script
cycle=helper_graph("void Outer(){ Wait(2,c_timeGame); if (again){ Inner(); } } void Inner(){ Outer(); }")
pool=RecursiveEntries(2,"",False,wait_worker)
folded,_=pool.expand(body+"Outer(); return true;",cycle)
assert "TriggerExecute(uwMap[1024]" in folded and len(pool.entries)==1
assert "UMSW_Call" in pool.entries["Outer"][2]
print("PASS recursive call edge, local array, branch liveness and AI clock")
worker,n,_=wait_worker("gt_Sound",body+"SoundPlay(song, users, level, 0.0); SoundWait(SoundLastPlayed(), 0.25, c_soundOffsetEnd); return true;",1)
assert n==2 and worker.count("SoundPlay(")==1 and "SoundLengthSync(song)-0.25" in worker
movie,n,_=wait_worker("gt_Story",body+"WaitForCutsceneToEnd(libMine_gv_movie); return true;",1,"",True)
assert n==1 and "libMine_gv_movie=UMS_FilmHandle(" in movie
print("PASS native sound deadline and library cutscene handle rebinding")

from ums_scenario.presentation import observed_calls
wave = 'UnitGroupIssueOrder(gv_army.lv_group, OrderTargetingPoint(AbilityCommand("attack4", 0), UnitGetPosition(UnitGroupRandomUnit(UnitGroup(null, 0), c_unitCountAlive))), c_orderQueueReplace);'
safe_wave = observed_calls(wave)
assert safe_wave.startswith("UMSX_GroupOrderAtUnit(") and safe_wave.count("UnitGroupRandomUnit(")==1
assert observed_calls("// "+wave)=="// "+wave
assert observed_calls("TriggerStop(gt_Work);")=="UMSX_TriggerStop(gt_Work);"
print("PASS generated group attack validates the random target once and observes trigger stop")

from ums_scenario.waits import expand_waits
import xml.etree.ElementTree as ET
xml=ET.fromstring('<TriggerData><Root/></TriggerData>')
path=Path('Two.galaxy')
files={path:'''trigger first;
trigger second;
bool Reward(bool test,bool run);
bool Reward(bool test,bool run) {
    if (test) { if (!Available()) { return false; } }
    if (!run) { return true; }
    Wait(9.0,c_timeGame);
    Credit(TriggerGetCurrent());
    return true;
}
void Register() { first=TriggerCreate("Reward"); second=TriggerCreate("Reward"); }
'''}
_,workers,report=expand_waits(xml,"",local_files=files)
assert "Blocked" not in report and "CustomWait" in report
assert "TriggerGetCurrent()==first" in files[path] and "TriggerGetCurrent()==second" in files[path]
assert files[path].count("Available()")==1 and "Available()" not in workers
assert "UMSW_Park(1,1,uwDelay,first)" in workers and "UMSW_Park(2,1,uwDelay,second)" in workers
print("PASS shared conditional callback with two stable handles, prototype and original trigger identity")

# Native speech waits depend on argument 11, including in custom helpers.
from ums_scenario.analysis.call_graph import wait_calls
speech = 'TransmissionSendForPlayerSelect(pg,src,1,"","",null,speaker,Caption(a,b),Seconds(),mode,true,1,false);'
assert list(wait_calls(speech)) == [("TransmissionSendForPlayerSelect",1)]
assert not list(wait_calls(speech.replace(",true,1,false",",false,1,true")))
assert list(wait_calls(speech.replace(",true,",",MayWait(),")))
assert list(wait_calls(speech.replace("PlayerSelect","Player").replace(",1,false);",",1);")))
intro = "// Actions\nif (!runActions) { return true; }\n"
worker,n,widths = wait_worker("gt_Speech",intro+speech*5+"Wait(4.0,c_timeGame); Credit(); return true;",1)
assert n==6 and worker.count("UMSW_LineTime(uwSlot,Seconds())")==5
assert worker.index("UMSW_Park(")<worker.index("TransmissionSend")<worker.index("UMSW_EndBlock(")
assert worker.count("Credit();")==1
worker,n,_ = wait_worker("gt_Speech",intro+'if (EventCutsceneBookmark()=="a") { '+speech+' } return true;',1,
                          'TriggerAddEventCutsceneBookmarkFired(gt_Speech,id,"a");',True)
assert n==1 and worker.count("UMS_FilmEvent(")==1 and "uwEventCutsceneBookmark" in worker
print("PASS blocking transmissions, selection flag, nested arguments and bookmark context")

# The wave counter is ordinary board text. No mission-specific variable names.
from ums_scenario.presentation import observed_calls
board_src = """int gv_status;
void Render() {
    BoardCreate(2,2,StringToText("Status"),Color(100,100,100));
    gv_status = BoardLastCreated();
    BoardItemSetText(gv_status,2,c_boardRowHeader,IntToText(5));
}"""
bound,_ = generate(board_src,[],[],expanded=True)
assert "UMSX_BoardSlot(gv_status)" in bound
assert bound.index("UMSX_BoardIO(false)") < bound.index("gv_status=UMSX_BoardHandle")
assert "UMSX_BoardIO(true)" in bound
tracked = observed_calls(board_src)
assert "UMSX_BoardCreate(" in tracked and "UMSX_BoardItemSetText(gv_status" in tracked
assert observed_calls(tracked) == tracked
# A button click can outlive its local dialog. Never read a destroyed
# control to persist an event comparison token.
click_source = "int gv_click;\nvoid f(){gv_click=EventDialogControl();}"
click_code, click_report = generate(click_source, [], ["gv_click"], expanded=True)
assert "EventToken" in click_report and "UMS_SaveInt(k,gv_click)" in click_code
assert "UMS_RegisterControl(k,gv_click)" not in click_code
assert "UMSX_Control(k,gv_click" not in click_code
mixed = click_source + "\nvoid g(){gv_click=DialogControlLastCreated();}"
assert "EventToken" not in generate(mixed, [], ["gv_click"], expanded=True)[1]
assert "UMSX_BoardIO(" not in generate("int gv_plain;",[],[],expanded=True)[0]
print("PASS board handles and replay order in Expanded")

# Mixed MPQ sectors occur in packed PNGs. Raw data may start with any byte.
from io import BytesIO
from types import SimpleNamespace
import struct, zlib
from sector_reference import read_entry
try:
    import mpyq
except ImportError:
    print("SKIP MPQ sectors without optional mpyq")
else:
    raw = bytes(range(255,-1,-1))*2
    tail = b"A"*512
    compressed = bytes([2])+zlib.compress(tail)
    data = struct.pack("<III",12,524,524+len(compressed))+raw+compressed
    archive = SimpleNamespace(file=BytesIO(data),header=dict(offset=0,sector_size_shift=0))
    block = SimpleNamespace(size=1024,offset=0,archived_size=len(data),flags=mpyq.MPQ_FILE_COMPRESS)
    assert read_entry(archive,b"test",block)==raw+tail
    archive.file = BytesIO(data[:-1])
    try:
        read_entry(archive,b"test",block)
    except ValueError:
        pass
    else:
        raise AssertionError("Truncated MPQ entry accepted")
    print("PASS mixed raw/compressed MPQ sectors and incomplete entry rejection")

# Every adapter can be reached from nested Galaxy, library custom script and GUI XML.
from ums_scenario.analysis.actions import ACTION_IDS, route_xml, route_libraries, adapter_id, call_audit
attach='SoundAttachUnit(GetSound(),GetHost(),3.0); // SoundAttachUnit()'
assert observed_calls(attach)=="UMSX_"+attach
audio_lib=ET.fromstring('<TriggerData><Library Id="Mine"><Element Type="CustomScript"><ScriptCode/></Element></Library></TriggerData>')
audio_lib.find(".//ScriptCode").text=attach
assert route_libraries(audio_lib,"void libMine_Custom(){"+attach+"\n}")=="void libMine_Custom(){UMSX_"+attach+"\n}"
assert audio_lib.find(".//ScriptCode").text=="UMSX_"+attach
for name, ident in ACTION_IDS.items():
    statement = f'Outer({name} /* inline */ (Next())); // {name}()'
    expected = statement.replace(name, "UMSX_"+name, 1)
    assert observed_calls(statement) == expected
    root = ET.fromstring(f'<TriggerData><Library Id="Mine"><Element Type="FunctionCall"><FunctionDef Library="Ntve" Id="{ident}"/><ScriptCode/></Element></Library></TriggerData>')
    node = root.find(".//ScriptCode")
    node.text = statement
    body = 'void libMine_Custom() { '+statement+'\n}'
    assert route_libraries(root,body) == body.replace(statement,expected)
    assert node.text == expected
    route_xml(root)
    assert root.find(".//FunctionDef").get("Id")==adapter_id(name)
script_root=ET.fromstring('<TriggerData><Element Type="CustomScript"><ScriptCode/></Element></TriggerData>')
early='void Early() { UIDisplayMessage(g, area, Text()); }'
script_root.find(".//ScriptCode").text=observed_calls(early)
foreign='void libA55E0401_Internal() { UIDisplayMessage(g, area, Text()); }'
assert route_libraries(script_root,early+foreign)==observed_calls(early)+foreign
print("PASS custom action before first GUI trigger, embedded runtime excluded")
calls={"local.galaxy":'void Helper(){ BoardDestroy(GetId()); }\nvoid Caller(){ Helper(); }'}
audit=call_audit(calls,calls)
assert "Caller -> Helper\tMapFunction" in audit and "Helper -> GetId" in audit
assert "AdapterBypass\tlocal.galaxy:1" in audit
assert "AdapterBypass" not in call_audit(calls,{"local.galaxy":observed_calls(calls["local.galaxy"])})
print("PASS nested, embedded and XML call dispatch for",len(ACTION_IDS),"adapter names")

from audit_actions import audit_calls, signatures
sdk = signatures("native void Paint(int id, string label);")
checked,unknown,errors = audit_calls(
    'int Id(){return 1;} void Run(){ Paint(Id(), "a,b"); Paint(1); Other(); }',sdk)
assert checked==3 and unknown=={"Other":1} and errors==[("Run","Paint",1,2)]
print("PASS direct call arity checks and unresolved names")

from ums_scenario.analysis.evidence import record, verify
with TemporaryDirectory() as tmp:
    root = Path(tmp)
    (root/"MapScript.galaxy").write_text('include "Sub/Helper"\n// include "ignore"')
    (root/"Sub").mkdir()
    (root/"Sub/Helper.galaxy").write_text('include "Nested"')
    nested=root/"Sub/Nested.galaxy"
    nested.write_text("void Test() {}")
    report=root/"check.tsv"
    report.write_text(record(root,"Game"),"utf8")
    assert len(verify(root,report,"Game")["files"])==3
    nested.write_text("void Test() { Wait(1,0); }")
    try:
        verify(root,report,"Game")
    except ValueError as exc:
        assert "Nested.galaxy" in str(exc)
    else:
        raise AssertionError("Changed nested include passed verification")
print("PASS stale report detection for nested include")

from ums_scenario.analysis.ownership import ownership, trigger_ids
from xml.etree import ElementTree as tree
root_id = tree.fromstring('<Root><Element Type="Trigger" Id="A"><Identifier>abcdefghijklmnop</Identifier></Element></Root>')
symbol_id = "gt_abcdefghijklmnop"
creation = f'{symbol_id} = TriggerCreate("{symbol_id}_Func");'
assert trigger_ids(root_id, creation) == {symbol_id: "A"}
assert not trigger_ids(root_id, creation * 2)
assert not trigger_ids(root_id, creation + f"TriggerDestroy({symbol_id});")
assert not trigger_ids(root_id, creation + f"{symbol_id}=other;")
root_id.append(root_id[0])
assert not trigger_ids(root_id, creation)
cache_use = "gs_R[4] gv_a; gv_a[f(i)].lv_b = BankLastCreated();"
assert ownership(cache_use, {"gv_a"})["gv_a[].lv_b"][1] == "ExternalBank"
for extra in ("Use(gv_a[i]);", "Use(gv_a[i].lv_b);", "Use(gv_a);", "gv_a[i].lv_b=null;"):
    assert not ownership(cache_use + extra, {"gv_a"})
window_uses = """
if (gv_a[udIndex[i]].lv_w == udWindow[i]) { gv_a[udIndex[i]].lv_w = id; }
gv_a[udIndex[x]].lv_w = udWindow[x];
UMSD_Destroy(gv_a[f(g(i))].lv_w);
"""
assert ownership(window_uses, {"gv_a"})["gv_a[].lv_w"][1] == "TimerRegistry"
assert not ownership(window_uses + "Other(gv_a[i].lv_w);", {"gv_a"})
assert not ownership(window_uses.replace("udWindow[x]", "Other()"), {"gv_a"})
print("PASS GUI identity, timer window ownership and write-only external bank checks")

from ums_scenario.compiler.custom import action_body
from ums_scenario.analysis.call_graph import functions as parse_callbacks
from ums_scenario.fields import generate as generate_fields
callback = """bool Handler(bool testConds, bool runActions) {
    const int limit = 6;
    int i;
    if (!runActions) {return true;}
    for(i=0;i<limit;i+=1){Wait(1.0,c_timeGame);}
    return true;
}"""
_, worker_body, _ = action_body(next(iter(parse_callbacks(callback))))
assert "limit = 6;" in worker_body
dispatch = "trigger gt_X;\ntrigger[101][41] gv_handlers;\nvoid f(){gv_handlers[1][3]=gt_X;}"
_, audit = generate_fields(dispatch, [], [], expanded=True)
assert "4141 slots, 1 AST targets, explicit nulls" in audit
try:
    generate_fields(dispatch.replace("=gt_X;", "=Factory();"), [], [], expanded=True)
except ValueError as exc:
    assert "1024 trigger" in str(exc)
else:
    raise AssertionError("Dynamic handler table incorrectly certified")
print("PASS constant loop bounds and named dispatch table ownership")

from ums_scenario.compiler.custom import action_body
from types import SimpleNamespace
bound = SimpleNamespace(kind="bool", arguments="bool testConds, bool runActions", body='''
const int limit = playerCount;
int index;
if (!runActions) { return true; }
while (true) {
    Wait(1.0, c_timeGame);
    for (index=1; index<=limit; index+=1) { Tick(index); }
}
return true;
''')

from ums_scenario.waits import wait_worker
_, loop, _ = action_body(bound)
worker, count, _ = wait_worker("gt_Loop", loop, 1, "const int playerCount=6;", {})
assert count == 1 and worker.count("playerCount") == 1
bound.body = bound.body.replace("playerCount", "NextPlayer()")
try:
    action_body(bound)
except ValueError:
    pass
else:
    raise AssertionError("executable precondition initializer moved")
print("PASS named constant loop bounds and rejected side effects")

from ums_scenario.analysis.ui_factory import worker_images
recipe = """
gv_root = DialogLastCreated();
UMSX_libNtve_gf_CreateDialogItemImage(gv_root, 64, 64, c_anchorCenter, 0, 0, StringToText(""), "icon.dds", c_triggerImageTypeNormal, false, Color(100,100,100), c_triggerBlendModeNormal);
gv_icon = DialogControlLastCreated();
DialogControlDestroy(gv_icon);
"""
patched, recipes = worker_images(recipe, "int gv_root; int gv_icon;")
assert recipes["gv_icon"][0] == "gv_root"
assert "gv_icon=c_invalidDialogControlId;" in patched
for unsafe in ["DialogDestroy(gv_root);", "gv_icon=Other();", "DialogControlDestroyAll(gv_root);"]:
    assert worker_images(recipe, unsafe) == (recipe, {})
dynamic = recipe.replace("64, 64", "RandomInt(1,3), 64")
assert worker_images(dynamic, "") == (dynamic, {})
print("PASS literal image rebind excludes destroyed parents, reassignment, dynamic arguments")


from ums_scenario.compiler.sound import sound_waits
cue = ('UMSX_SoundPlayForPlayer(SoundLink("Intro", -1), c_maxPlayers, PlayerGroupAll(), 100.0, 0.0);\n'
       'SoundWait(SoundLastPlayed(), 0.0, c_soundOffsetEnd);')
lowered = sound_waits(cue)
assert 'UMSW_Audio(SoundLink("Intro", -1),0.0);' in lowered
assert lowered.count('UMSX_SoundPlayForPlayer(') == 1
for unsafe in (cue.replace('"Intro"', 'GetLink()'), cue.replace('\n','\nChangeAudio();\n'), '/*\n'+cue+'\n*/'):
    assert sound_waits(unsafe) == unsafe
print("PASS player sound wait with literal link, dynamic and interrupted playback excluded")

body = "// Actions\nif (!runActions) {return true;}\n"
parent_code, n, widths = wait_worker("gt_First",body+"TriggerExecute(gt_Second, true, true); return true;",1,"",False)
child_code, m, sizes = wait_worker("gt_Second",body+"Wait(1,c_timeGame); return true;",2,"",False)
joined = frame_io({1:("gt_First",parent_code,n,widths),2:("gt_Second",child_code,m,sizes)},0)
assert "UMSW_Parent(gt_Second,uwSlot)" in joined and "target==uwChild[i]" in joined
print("PASS synchronous triggers bind before the runtime map is populated")

play = 'SoundPlay(SoundLink("Title", 0), PlayerGroupAll(), 100.0, 2.0);\ngv_title = SoundLastPlayed();\nSoundWait(SoundLastPlayed(), 0.25, c_soundOffsetEnd);'
worker, _, _ = wait_worker("gt_Music", body+play+"\nreturn true;",1,"",False)
assert 'SoundLengthSync(SoundLink("Title", 0))-0.25-2.0;' in worker
assert 'SoundWait(SoundLastPlayed(),0.25,c_soundOffsetEnd);' in worker
assert worker.count("gv_title = SoundLastPlayed();")==1
print("PASS sound start offset, end offset and adjacent handle assignment")

# A library header is a read-only source of map state, never a deployment payload.
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.compiler.expressions import first_result
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path
with tempfile.TemporaryDirectory() as work:
    folder=Path(work)
    mod=folder/"Mods/Example.SC2Mod/Base.SC2Data"
    mod.mkdir(parents=True)
    (folder/"DocumentInfo").write_text("<DocInfo><Dependencies><Value>file:Mods/Example.SC2Mod</Value></Dependencies></DocInfo>")
    header=mod/"LibExt_h.galaxy"
    text="const int libExt_gv_LIMIT = 4; unit[libExt_gv_LIMIT+1] libExt_gv_party; bank libExt_gv_records;"
    header.write_text(text)
    state=scan_scripts(ET.fromstring("<TriggerData/>"),'include "LibExt"\nvoid f(){UnitGetTag(libExt_gv_party[1]);}',{},folder,[folder])
    assert ("libExt_gv_party[i0]", "unit", [("i0","5")]) in state.rows, state.rows
    assert "libExt_gv_records" not in state.roots and header.read_text()==text
    assert first_result("a[2]=F(x);",{"F":["int"]},"t")==("int","t = F(x);","a[2]=t;")
    try:
        first_result("a[i++]=F(x);",{"F":["int"]},"t")
    except ValueError:
        pass
    else:
        raise AssertionError("Reordered expression with side effects")
    print("PASS external library header, bounded arrays and ordered expression lowering")

from ums_scenario.compiler.visual_waits import lower_blocking_fades, pin_scroll_controls
fade = "CinematicFade(false, 1.5, 0, Color(0,0,0), 0.0, true);"
assert lower_blocking_fades(fade) == fade.replace("true", "false") + "\nWait(1.5, c_timeGame);"
for raw in (fade.replace("true","false"), fade.replace("1.5","NextDuration()"), "// "+fade):
    assert lower_blocking_fades(raw)==raw
scroll = "while (true) {\n DialogControlSetPosition(DialogControlLastCreated(), PlayerGroupAll(), 1, 0, i);\n Wait(0.03,c_timeReal);\n}"
pinned, decl = pin_scroll_controls(scroll, "")
assert "int uwScrollControl" in decl and pinned.index("DialogControlLastCreated()") < pinned.index("while")
unsafe = scroll.replace(" Wait", " CreateNewLabel(); Wait")
assert pin_scroll_controls(unsafe, "") == (unsafe, "")
print("PASS blocking fade and stable scrolling label without replaying control creation")

from ums_scenario.presentation import index_table_names
table_call = 'DataTableSetUnit(true, MakeKey("a,b", Next()), EventUnit());'
indexed = index_table_names(table_call)
assert indexed == 'DataTableSetUnit(true, UMSX_TableKey(MakeKey("a,b", Next())), EventUnit());'
assert index_table_names(indexed)==indexed
assert index_table_names(table_call.replace("true","false"))==table_call.replace("true","false")
print("PASS global data-table name is evaluated once and local names stay private")

# A fresh thread has no native IntLoop stack. Preserve the active iteration.
from ums_scenario.compiler.frames import frame_io
loopbody="""// Actions
if (!runActions) { return true; }
IntLoopBegin(1,4);
for(;!IntLoopDone();IntLoopStep()) {
Wait(0.3,c_timeGame);
Use(IntLoopCurrent());
}
IntLoopEnd();
return true;"""
w,n,widths=wait_worker("gt_X",loopbody,1)
runtime=frame_io({1:("gt_X",w,n,widths)},0)
assert 'uwLoop[uwSlot]=IntLoopCurrent()' in runtime
assert 'IntLoopBegin(uwLoop[uwSlot],4)' in runtime
assert 'UMS_SaveInt(key+"loop",uwLoop[i])' in runtime
assert 'UMS_LoadBool(k+"hasLoop")' in runtime
from ui_strings import strings,resources
keys=lambda lang:{line.split("=",1)[0] for line in resources(lang).splitlines()}
assert len(strings)==12 and all(keys(lang)==keys("enUS") for lang in strings)
from ums_scenario.installation import game_revision
import tempfile
with tempfile.TemporaryDirectory() as work:
    folder=Path(work)
    script=folder/"MapScript.galaxy"
    script.write_text("void Test() {}")
    rev=game_revision(folder)
    (folder/"GameStrings.txt").write_text("new translation")
    assert game_revision(folder)==rev
    script.write_text("void Test() { Reward(); }")
    assert game_revision(folder)!=rev
print("PASS native integer cursor, localization parity and map revision")
