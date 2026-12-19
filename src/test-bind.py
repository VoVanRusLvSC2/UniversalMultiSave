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
assert 'UMSW_Run1();' in patched and 'UMSW_Run2' not in patched
assert 'Wait(1.0, c_timeReal)' in patched
assert 'uwDataint1[uwSlot]=lv_i' in script
assert 'ResumableWait\t1\tgt_One' in rows and 'NativeWait\t1\tgt_Two' in rows
assert root.find("Element[@Id='00000002']/Action").get('Id')=='B'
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
from slots import BANK_NAMES, PLAYER_SLOTS, register_banks
banks=ET.fromstring('<BankList><Bank Name="Campaign" Player="4"/></BankList>')
register_banks(banks)
register_banks(banks)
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
