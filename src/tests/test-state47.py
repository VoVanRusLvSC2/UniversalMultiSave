"""Recovery and emission regressions for conditional state in UMS 0.47."""

from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.compiler.frames import frame_io
from ums_scenario.compiler.locals import shared_slots
from ums_scenario.compiler.parked import constant_extents, idle_calls
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.waits import wait_worker


def compile_actions(actions, pre=""):
    return wait_worker("gt_T", pre+"\n// Actions\nif (!runActions) {return true;}\n"+actions+"\nreturn true;", 1)


worker,count,types = compile_actions("""
UnitWaitUntilIdle(GetUnit(Foo(1,2)), IsIdle());
Credit();
UnitGroupWaitUntilIdle(QueryGroup(), NextCount(), false);
Wait(1,c_timeGame);
""")
assert count == 3 and types == {"unit":1,"unitgroup":1,"bool":1,"int":1}
for name in ("GetUnit","Foo","IsIdle","Credit","QueryGroup","NextCount"):
    assert worker.count(name+"(")==1,name
assert worker.count("UnitGroupWaitUntilIdle(")==2
assert worker.count("UnitWaitUntilIdle(")==2
assert "uwIdleunit=null;" in worker and "uwIdleunitgroup=null;" in worker
assert "uwIdleunit=uwDataunit1[uwSlot]" in worker
assert idle_calls('Print("UnitWaitUntilIdle(u,true)");',"")[1]==[]
try:
    idle_calls("UnitWaitUntilIdle(Next(),true);","unit uwIdleunit;")
except ValueError:
    pass
else:
    raise AssertionError("reserved idle variable")
print("PASS AST idle wait parameters are evaluated once, typed, rebound and cleared")

assert constant_extents("const int n = 3;\nint[n+1][k] v;","const int k=2;").endswith("int[4][2] v;")
assert constant_extents("unit[Next()] v;","")=="unit[Next()] v;"
actions="\n".join(f"local{i}=Next();\nWait(1,c_timeGame);\nUse(local{i});" for i in range(24))
worker,n,widths=compile_actions(actions,"\n".join(f"int local{i};" for i in range(24)))
assert n==24 and widths=={"int":1},widths
for i in range(24):
    assert f"uwDataint1[uwSlot]=local{i};" in worker
assert worker.count("Next();")==24
worker,n,widths=compile_actions(actions.replace("Use(local23);","Use(local23); Use(local0);"),
                               "\n".join(f"int local{i};" for i in range(24)))
assert widths=={"int":2}
print("PASS constant extents and frame interference across 24 suspension points")

actions = """
libNtve_gf_CreateModelAtPoint("Model",PositionOf(NextUnit()));
lv_a=libNtve_gf_ActorLastCreated();
Wait(1,c_timeGame);
ActorSend(lv_a,"Destroy Immediate");
"""
worker,n,widths=compile_actions(actions,"actor lv_a;")
assert worker.count("NextUnit()")==1
assert worker.count("libNtve_gf_CreateModelAtPoint(")==2
assert widths=={"actor":1,"point":1,"string":1}
runtime=frame_io({1:("gt_T",worker,n,widths)},0)
assert 'ActorSend(uwDataactor1[i],"Destroy Immediate")' in runtime
assert 'uwDataactor1Saved[i]=UMS_LoadBool(k)' in runtime
assert "@actor" not in runtime
for extra in ("Publish(lv_a);", "if (HasReward(lv_a)) { Reward(); }","other=lv_a;"):
    try:
        compile_actions(actions+extra,"actor lv_a;")
    except ValueError as exc:
        assert "live actor" in str(exc), exc
    else:
        raise AssertionError("escaping visual was recreated")
print("PASS private visual constructor, no duplicate gameplay, rejected actor escape")

root=ET.fromstring("<TriggerData/>")
with TemporaryDirectory() as folder:
    path=Path(folder)
    (path/"Objects").write_text('<Objects><ObjectDoodad Id="3"/><ObjectUnit Id="2"/></Objects>')
    src="""bank[4] gv_profile;
doodad gv_prop;
void Begin(){
 BankLoad("Public",1);
 BankLoad(ComputeBankName(),1);
 BankLoad("UMS12other",1);
 gv_prop=DoodadFromId(3);
 gv_prop=DoodadFromId(2);
}"""
    state=scan_scripts(root,src,{},path)
    assert state.identities=={"bank":["Public"],"doodad":[3]},state.identities
    code,report=generate(src,[],[],expanded=True,scripts=state)
    assert 'BankLoad("Public",player)' in code
    assert "BankSave(" not in code and "BankLoad(UMS_Load" not in code
    assert "UMS47_bankValid(k,gv_profile[" in code and "UMS47_doodadValid(k)" in code
    assert 'if (name=="") { return 1+1; }' in code
    assert "UMS47_bankKey(current)==1+1 && BankPlayer(current)==UMS_GetMappedPlayer(owner)" in code
    assert "DoodadFromId(3)" in code and "DoodadFromId(2)" not in code
    assert not index(code)["errors"],index(code)["errors"][:2]
print("PASS bank allowlist, placed doodad ID validation and array preflight")

files={"ui":"""int gv_hud;
int gv_button;
void Build() {
 DialogCreate(1,1,1,1,1,false);
 gv_hud=DialogLastCreated();
 DialogControlCreate(gv_hud,c_triggerControlTypeButton);
 gv_button=DialogControlLastCreated();
}
void Remove(int target) {
 DialogControlDestroy(target);
 DialogDestroy(ResolveOnce());
}"""}
state=scan_scripts(root,"",files)
assert state.observed_widgets=={"gv_hud":"Dialog","gv_button":"Control"}, state.observed_widgets
assert files["ui"].count("ResolveOnce()")==1
assert "UMSL47_DialogDestroy(ResolveOnce())" in files["ui"]
assert not index(files["ui"])["errors"]
assert state.hints["gv_button"]=="Control"
print("PASS transient UI lifetimes observed at allocation and destruction via alias")


from ums_scenario.compiler.entry import entry_bridge, entry_values

pre = """
int init_i;
int init_j;
unitgroup[2][3] lv_groups;
int lv_reward;
// Variable Initialization
for(init_i=0;init_i<2;init_i+=1){
    for(init_j=0;init_j<3;init_j+=1){
        lv_groups[init_i][init_j]=UnitGroupEmpty();
    }
}
lv_reward = NextReward();
"""
worker,count,types = compile_actions("""
Wait(0.5,c_timeGame);
Use(lv_groups[1][2],lv_reward);
""",pre)
worker,call = entry_bridge(worker,1)
assert types == {"unitgroup":6,"int":1},types
assert "NextReward(" not in worker+call and "UnitGroupEmpty(" not in call
assert "uwEntry1_5=lv_groups[1][2]; uwEntry1_6=lv_reward; UMSW_Run1();" in call
assert worker.count("unitgroup uwEntry")==6 and "lv_groups[0][0]=uwEntry1;" in worker
for shape in ("[n]","[65]"):
    try:
        entry_values("gt_E",1,"int "+shape+" lv_v;","lv_v[0]=Next();","Use(lv_v[0]);")
    except ValueError:
        continue
    raise AssertionError(shape)
print("PASS AST nested initializers transfer typed elements before launch without replay")


from ums_scenario.compiler.frames import frame_io

for mode in ("c_timeGame","c_timeReal"):
    worker, count, types = compile_actions("Wait(4.0,"+mode+");\nShow(GameGetMissionTime());")
    script = frame_io({1:("gt_T",worker,count,types)},0,independent_clock=True)
    assert script.count("GameGetMissionTime()")==1 and "Show(GameGetMissionTime())" in script
    assert "uwDeadline[i]=UMSW_GameNow()+delay;" in script
    assert "left-=UMSW_GameNow();" in script and "TimerPause(uwGameClock,false)" in script
    assert script.count('TriggerCreate("UMSW_Thaw")')==1
print("PASS paused mission display does not control game-wait deadlines or change authored clock reads")


pre = "timer lv_t;\n// Variable Initialization\nlv_t=TimerCreate();"
act = "TimerStart(lv_t,RandomInt(5,20),false,c_timeGame);\nWait(1,c_timeGame);\nUse(TimerGetRemaining(lv_t));"
worker,count,types = compile_actions(act,pre)
assert types == {"timer":1},types
worker,invoke = entry_bridge(worker,1)
runtime = frame_io({1:("gt_T",worker,count,types)},0,independent_clock=True)
assert "uwEntry1=lv_t;" in invoke and runtime.count("RandomInt(")==1
assert "uwDatatimer1[i]=UMSW_LoadPrivateTimer(k);" in runtime
assert "UMSW_HoldTimers(false);" in runtime and "UMSW_HoldTimers(true);" in runtime
for unsafe in (act.replace("false","true"),act+"\nExpose(lv_t);",act.replace("Remaining","Elapsed")):
    try:
        compile_actions(unsafe,pre)
    except ValueError:
        continue
    raise AssertionError("escaped or periodic timer")
print("PASS private countdown duration evaluated once, remaining time persisted, escaped handles rejected")


from ums_scenario.compiler.entry import guarded_entry, dispatch_entry
from ums_scenario.analysis.call_graph import functions
from ums_scenario.frontend.recovery_ast import verify_worker

callback = """bool gt_Use_Func(bool testConds,bool runActions) {
    int lv_roll;
    lv_roll = RandomInt(1,10);
    if (testConds) {
        if (lv_roll<2) {return false;}
    }
    // Actions
    if (!runActions) {return true;}
    Wait(1,c_timeGame);
    Reward(lv_roll);
    return true;
}"""
body,parts=guarded_entry(list(functions(callback))[0])
worker,n,counts=wait_worker("gt_Use",body,1)
code=dispatch_entry(worker,1,parts)
verify_worker(code)
assert counts=={"int":1}
assert code.count("RandomInt(")==1 and code.index("uwHead[1]")<code.index("RandomInt(")<code.index("lv_roll<2")
assert code.index("lv_roll<2")<code.index("uwEntry1=lv_roll;")
no_check=callback[:callback.index("    if (testConds)")] + callback[callback.index("    // Actions"):]
body,parts=guarded_entry(list(functions(no_check))[0])
assert body.count("// Actions")==1
wait_worker("gt_Use",body,1)
print("PASS fresh callbacks run initialization before conditions and resumed callbacks skip both")


visual = """
libNtve_gf_CreateModelAtPoint("A",NextPoint());
ActorSend(libNtve_gf_ActorLastCreated(),libNtve_gf_SetHeight(NextHeight()));
lv_model[1]=libNtve_gf_ActorLastCreated();
Wait(1,c_timeGame);
ActorSend(lv_model[1],"Destroy");
libNtve_gf_CreateModelWithPointFacing("B",OtherPoint());
lv_model[1]=libNtve_gf_ActorLastCreated();
Wait(2,c_timeGame);
libNtve_gf_KillModel(lv_model[1]);
"""
worker,n,widths=compile_actions(visual,"actor[2] lv_model;")
assert n==2 and widths["actor"]==1 and widths["int"]==1,widths
assert worker.count("NextHeight()")==worker.count("NextPoint()")==worker.count("OtherPoint()")==1
assert worker.count("uwModel47_kind")>=6 and worker.count("ActorSend(libNtve_gf_ActorLastCreated(),uwModel47_msg")==2
verify_worker(worker)
try:
    compile_actions(visual+"Expose(lv_model[0]);","actor[2] lv_model;")
except ValueError:
    pass
else:
    raise AssertionError("array alias was not rejected")
print("PASS indexed actor, repeated producers and evaluated visual messages have distinct frame recipes")


pre = "int[17] lv_cells;"
worker,n,widths = compile_actions("lv_cells[0]=1;\n"+"Wait(0.1,c_timeGame);\n"*30+"Use(lv_cells[0]);",pre)
assert n==30 and widths=={"int":17}, widths
assert worker.count("void UMSW_Store1_")==2 and worker.count("UMSW_Store1_0(uwSlot,")==30
assert worker.count("uwDataint17[i]=a4;")==1 and "uwDataint17[uwSlot]=lv_cells[16];" not in worker
verify_worker(worker)
print("PASS wide frame writes share typed helpers across 30 waits and 17 slots")

play = """
SoundPlay(SoundLink("Cue",-1),PlayerGroupAll(),100.0,0.0);
lv_sound=SoundLastPlayed();
Wait(1,c_timeGame);
SoundStop(lv_sound,FadeSetting());
"""
worker,n,widths=compile_actions(play,"sound lv_sound;")
assert widths=={"sound":1},widths
runtime=frame_io({1:("gt_T",worker,n,widths)},0)
assert "UMSX_ReplayedSound(UMS_LoadInt(k))" in runtime
assert "UMSW_StopSound(lv_sound," in worker and worker.count("FadeSetting()")==1
for action in (play+"Expose(lv_sound);",play.replace("SoundPlay(","SoundPlayAtPoint(")):
    try:
        compile_actions(action,"sound lv_sound;")
    except ValueError:
        continue
    raise AssertionError("an untracked sound handle escaped the worker")
print("PASS AST stop-only sound locals rebind after sparse audio replay and preserve argument evaluation")


from ums_scenario.compiler.recursive import RecursiveEntries
from ums_scenario.waits import flatten_calls, helper_graph, extra_entries
source="""const int Count=2;
void Visit(int n, int stage) {
    int[Count+1] lv_index;
    lv_index[2]=stage;
    Wait(0.1,c_timeGame);
    if (n>0) { Visit(n-1,Next(lv_index[2])); }
    Use(lv_index[2]);
}"""
graph=helper_graph(source)
pool=RecursiveEntries(2,source,False,wait_worker)
flat,_=pool.expand("// Actions\nif (!runActions) {return true;}\nVisit(3,Initial()); return true;",graph)
assert flat.count("Next(")==flat.count("Initial(")==1
assert flat.index("uwArg1024_1=")<flat.index("TriggerExecute(uwMap[1024]")
workers={1:("gt_T",*wait_worker("gt_T",flat,1,source))}
install,callbacks=extra_entries(workers,pool.entries.values(),[])
runtime=frame_io(workers,0,install=install)
assert runtime.index("int uwArg1024_0;") < runtime.index("bool UMSW_Run1(")
assert runtime.count("int uwArg1024_1;")==1 and "UMSW_Call" in runtime
print("PASS recursive argument handoff precedes synchronous join and constant-dimension helper spills")

spatial=play.replace("SoundPlay(","SoundPlayAtPoint(").replace("100.0,0.0","ChooseLocation(),Height(),100.0,0.0")
worker,n,widths=compile_actions(spatial,"sound lv_sound;")
assert widths=={"sound":1} and worker.count("ChooseLocation()")==worker.count("Height()")==1
assert "UMSX_SoundPlayAtPoint(" in worker and "UMSW_StopSound(" in worker
actor_actions="""
libNtve_gf_CreateModelAtPoint("Model",Origin());
ActorSend(libNtve_gf_ActorLastCreated(),"AnimSetTimeScale BSD 0.250000");
libNtve_gf_MakeModelFaceAngle(libNtve_gf_ActorLastCreated(),Facing());
lv_model=libNtve_gf_ActorLastCreated();
Wait(1,c_timeGame);
ActorSend(lv_model,"Destroy");
"""
worker,n,widths=compile_actions(actor_actions,"actor lv_model;")
assert worker.count("Facing()")==worker.count("Origin()")==1
assert worker.count("libNtve_gf_MakeModelFaceAngle(")==2 and widths["fixed"]==1
from ums_scenario.waits import helper_graph
graph=helper_graph("", """
int EventReader(){return EventPlayer();}
void Wrapper(){EventReader();Wait(1,c_timeGame);}
void Outer(){Wrapper();}
""")
assert {"EventReader","Wrapper","Outer"}<=graph.contextual
print("PASS spatial sound, actor facing and event context propagation across pure helpers")

from ums_scenario.compiler.visual_waits import pin_portrait_controls
portrait_actions="""
PortraitWaitForLoad(PortraitGetTriggerControl(DialogControlLastCreated()));
if (enabled) {
ActorSend(ActorFromDialogControl(DialogControlLastCreated()), "DialogControlLastCreated()");
}
lv_id=DialogLastCreated();
DialogCreate(100,100,c_anchorCenter,0,0,false);
lv_new=DialogLastCreated();
"""
pinned,decl=pin_portrait_controls(portrait_actions,"")
assert "lv_id=uwPortrait47D" in pinned and "lv_new=DialogLastCreated();" in pinned
assert '"DialogControlLastCreated()"' in pinned and decl.count("int ")==2
worker,n,widths=compile_actions(portrait_actions,"int lv_id;"+chr(10)+"int lv_new;")
assert n==1 and widths["int"]>=2 and worker.count("PortraitWaitForLoad(PortraitGetTriggerControl(uwPortrait47C")==2
assert worker.count("=DialogControlLastCreated();")==1
print("PASS AST portrait barriers preserve parent and child without rewriting strings or future creations")

from ums_scenario.compiler.entry import entry_only_timer
from ums_scenario.compiler.expressions import first_result
direct_timer_actions="""
if (gv_scene.lv_timer == EventTimer()) {
Wait(1.0,c_timeGame);
Next();
}
"""
assert entry_only_timer(direct_timer_actions)
assert not entry_only_timer("Wait(1.0,c_timeGame);"+chr(10)+direct_timer_actions)
assert not entry_only_timer("while (true) {"+chr(10)+direct_timer_actions+"}")
worker,n,widths=compile_actions(direct_timer_actions,"")
assert n==1 and worker.count("EventTimer()")==1
helpers={"AwaitValue":("int","","")}
assert first_result("gv_scene.buttons[slot]=AwaitValue();",helpers,"tmp",{"slot"})[-1]=="gv_scene.buttons[slot]=tmp;"
for bad in ("gv_scene.buttons[gv_Index]","gv_scene.buttons[Pick()]","gv_scene.buttons[slot++]"):
    try:
        first_result(bad+"=AwaitValue();",helpers,"tmp",{"slot"})
    except ValueError:
        continue
    raise AssertionError("an unstable lvalue crossed a suspension")
print("PASS event reads only in fresh prefix and frame-private assignment indices")

from ums_scenario.frontend.recovery_ast import index as widget_index
identity=widget_index("""
void Setup() {
    DialogCreate(1,2,3,4,5,true);
    tmp = DialogLastCreated();
    gv_panels[slot] = DialogLastCreated();
    DialogControlCreate(tmp,1);
    libNtve_gf_SetDialogItemTooltip(DialogControlLastCreated(),StringExternal("Key"),PlayerGroupAll());
    gv_button = DialogControlLastCreated();
    DialogCreate(1,2,3,4,5,true);
    tmp[CreateDialog()] = DialogLastCreated();
    gv_unsafe = DialogLastCreated();
}
""")["widgets"]
known={field for field,_,_ in identity["registrations"]}
assert {"gv_panels[]","gv_button"}<=known and "gv_unsafe" not in known,identity
print("PASS AST follows UI aliases and localization, stops on computed destinations")
def observes_button(between, declarations=""):
    text=declarations+"void Setup(){DialogControlCreate(2,1);"+between+"gv_button=DialogControlLastCreated();}"
    return any(key=="gv_button" for key,_,_ in widget_index(text)["widgets"]["registrations"])
assert observes_button("DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);")
assert not observes_button("DialogControlSetFake();")
assert not observes_button("DialogControlSetVisible(1);")
assert not observes_button("DialogSetEffect(1);","void DialogSetEffect(int n){DialogControlCreate(n,1);}")
assert not observes_button("DialogControlSetVisible(1,PlayerGroupAll(),true);",
    "void DialogControlSetVisible(int id,playergroup g,bool b){DialogControlCreate(id,1);}")
print("PASS LastCreated cannot cross opaque setters, arity mismatches or custom allocations")

bank_actions="""
lv_seat=1;
BankSave(gv_options[lv_seat]);
BankWait(gv_options[lv_seat]);
Done();
"""
worker,n,widths=compile_actions(bank_actions,"int lv_seat;")
assert n==1 and widths["int"]==1 and worker.count("BankSave(")==1
assert worker.count("BankWait(")==2 and "gv_options[lv_seat]!=null" in worker
reload_actions=bank_actions.replace("BankSave","BankReload").replace("[lv_seat]","[(lv_seat - 1)].lv_bank")
joined,n,widths=compile_actions(reload_actions,"int lv_seat;")
assert n==1 and widths["int"]==1 and joined.count("BankReload(")==1 and joined.count("BankWait(")==2
for invalid in (reload_actions.replace("lv_seat - 1","Next() - 1"),
                reload_actions.replace("lv_seat - 1","gv_other - 1"),
                bank_actions.replace("BankSave","Other"),bank_actions.replace("lv_seat]","Next()]"),
                bank_actions.replace("BankWait(gv_options","BankWait(gv_another")):
    try:
        compile_actions(invalid,"int lv_seat;")
    except ValueError as exc:
        assert "BankWait" in str(exc),exc
        continue
    raise AssertionError("unproven BankWait was accepted")
print("PASS AST joins exact bank cell without replaying writes, rejects ambiguous expressions")

audio_actions="""SoundPlayOnUnit(song,group,host,0.0,100.0,0.0);
Award();
SoundWait(SoundLastPlayed(),0.0,c_soundOffsetEnd);
Done();
"""
worker,n,widths=compile_actions(audio_actions,"")
assert n==1 and widths["waitsound"]==1 and worker.count("Award();")==1
assert worker.count("SoundLastPlayed()")==1 and worker.count("SoundWait(uwCue47,")==2
assert "uwCue47=null;" in worker and "sound uwCue47;" in worker
print("PASS AST binds non-adjacent sound once and rejoins the rebound instance")

from ums_scenario.fields import window_templates
sequence="""void Test(){
    TimerStart(gv_clocks[EventPlayer()], 30.0, false, c_timeGame);
    TimerWindowCreate(TimerLastStarted(), StringExternal("Clock"), true, false);
    gv_windows[EventPlayer()] = TimerWindowLastCreated();
}
"""
templates=window_templates(sequence)
assert "gv_clocks[i0]" in templates["gv_windows[]"] and "EventPlayer" not in templates["gv_windows[]"],templates
assert not window_templates(sequence.replace("    TimerWindowCreate","    Effect();\\n    TimerWindowCreate"))
assert not window_templates(sequence.replace("EventPlayer()", "Next()"))
print("PASS timer window origin follows adjacent timer in same block and remaps event index")

actors="""libNtve_gf_CreateModelAtPoint("Water", PointFromId(3));
ActorSend(libNtve_gf_ActorLastCreated(),"HostSiteOpsSet ::Host Offset");
lv_refs[NextIndex()] = libNtve_gf_ActorLastCreated();
Wait(1.0,c_timeGame);
if (lv_refs[0] != null) {
    libNtve_gf_KillModel(lv_refs[0]);
}
"""
worker,n,widths=compile_actions(actors,"actor[3] lv_refs;")
assert n==1 and widths["actor"]==3 and worker.count("NextIndex()")==1
assert "Cells[2]" in worker and "Cells[0]" in worker
print("PASS indexed actor factory captures computed destination only once and keeps per-element parameters")

bounds="""IntLoopBegin(StartOnce(), EndOnce());
for ( ; !IntLoopDone() ; IntLoopStep() ) {
    Wait(1.0,c_timeGame);
    Observe(IntLoopCurrent());
}
IntLoopEnd();
"""
worker,n,widths=compile_actions(bounds,"")
assert n==1 and worker.count("StartOnce()")==worker.count("EndOnce()")==1
assert "IntLoopBegin(uwLoop[uwSlot],uwBound47End" in worker
print("PASS dynamic integer loop evaluates bounds once and resumes at saved native cursor")

from ums_scenario.compiler.parked import bank_aliases
origin='void Open(){BankLoad("Profile",lv_i); gv_profiles[lv_i]=BankLastCreated();}'
reads='lv_b = gv_profiles[lp_player];\nWait(1.0,c_timeGame);\nUse(BankSectionExists(lv_b,"XP"));'
assert 'BankSectionExists(gv_profiles[lp_player]' in bank_aliases(reads,"bank lv_b;",origin)
for unsafe in [reads.replace("Wait(","lp_player+=1; Wait("),reads+" BankSave(lv_b);"]:
    assert bank_aliases(unsafe,"bank lv_b;",origin)==unsafe
assert bank_aliases(reads,"bank lv_b;",origin+origin.replace("Open","Open2"))==reads
print("PASS AST borrows read-only player bank aliases with unique initialization and stable index")

panel="""DialogCreate(200, 200, c_anchorCenter, 0, 0, true);
gv_menu.lv_panel = UMSL47_DialogLastCreated();
DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
if (ChooseOnce()) {
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),200,200,c_anchorTopLeft,0,0,StringExternal("a"),"A",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
}
Wait(5.0,c_timeGame);
DialogSetPosition(DialogLastCreated(),c_anchorTop,20,40);
DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),150,150);
Wait(1.0,c_timeGame);
"""
worker,n,widths=compile_actions(panel,"")
assert n==2 and worker.count("ChooseOnce()")==1
stamped_panel=panel.replace("UMSL47_DialogLastCreated()",
    'UMSL47_Claim("A0123456789abcdef",false,UMSL47_DialogLastCreated())')
stamped_replay=compile_actions(stamped_panel,"")[0]
assert stamped_replay.count("UMSL47_Claim(")==2
assert 'UMSL47_Owns("A0123456789abcdef",false,gv_menu.lv_panel) &&' in stamped_replay
assert worker.count("DialogCreate(")==2 and "uwPanel47Phase>1" in worker
assert worker.count("DialogControlSetSize(")==2 and "uwPanel47Image==1" in worker
assert "uwPanel47Phase" not in compile_actions(panel.replace('"A"', 'RandomIcon()'),"")[0]
print("PASS suspended transient panels replay the selected image and only prior layout changes")

death="""libNtve_gf_CreateModelAtPoint("Actor", PointFromId(3));
lv_actor = libNtve_gf_ActorLastCreated();
ActorSend(lv_actor,libNtve_gf_SetHeight(NextHeight()));
libNtve_gf_PlayAnimation(lv_actor,c_animNameDefault,"Death",0,c_animTimeDefault);
Wait(2.0,c_timeGame);
ActorSend(lv_actor,"Destroy Immediate");
"""
worker,n,widths=compile_actions(death,"actor lv_actor;")
assert n==1 and worker.count("NextHeight()")==1 and worker.count("libNtve_gf_PlayAnimation(")==2
assert worker.count("Destroy Immediate")==1
print("PASS actor post-creation property captured once, animation recreated without replaying destruction")

from ums_scenario.rewind import persistent_arrays
markers="""int[3] gv_markers;
void Place(){
    libNtve_gf_CreatePingFacingAngle(PlayerGroupAll(),"Flag",Target(),Tint(),524287.0,45.0);
    PingSetUnit(PingLastCreated(),EventUnit());
    gv_markers[UnitGetOwner(EventUnit())] = PingLastCreated();
}
"""
gap="""int j;
    gv_stage = 1;
    gv_member[1] = UnitLastCreated();
    for (j=1; j<=3; j+=1) { scores[j]=0; }
    """
separated=markers.replace("    gv_markers[", "    "+gap.replace("int j;", "")+"gv_markers[").replace("void Place(){","void Place(){ int j;")
assert persistent_arrays(separated)==persistent_arrays(markers)
assert not persistent_arrays(separated.replace("scores[j]=0","scores[j]=Unknown()"))
assert not persistent_arrays(separated.replace("j<=3","j<=Unknown()"))
recipes=persistent_arrays(markers)
assert len(recipes)==3 and "Target()" not in str(recipes)
assert not persistent_arrays(markers.replace("PingSetUnit","UnknownFactory"))
assert not persistent_arrays(markers.replace("524287.0","0.25"))
assert not persistent_arrays(markers+"void Reset(){gv_markers[2]=Other();}")
print("PASS AST marker array proves shared persistent constructor and rejects unknown, expiring or mixed factories")

from ums_scenario.analysis.actor_owners import observe_actors
from ums_scenario.analysis.globals import ScriptState
visual=ScriptState(rows=[("gv_actor[i0]","actor",[("i0",4)]),("gv_other","actor",[])])
files={"map.galaxy":"""include "TriggerLibs/NativeLib"
actor[4] gv_actor;
actor gv_other;
void Spawn(){
    libNtve_gf_CreateModelAtPoint("m",PointFromId(1));
    ActorSend(libNtve_gf_ActorLastCreated(),"SetScale 2.0");
    gv_actor[Index()] = libNtve_gf_ActorLastCreated();
    gv_other=ThirdParty();
}
"""}
initial=dict(files)
runtime=observe_actors(files,'void Later(){ActorSend(gv_actor[1],"Destroy");}',visual)
assert visual.actor_owners=={"gv_actor[]"} and "UMSV47_ActorSend" in runtime
assert files["map.galaxy"].count("Index()")==1
assert 'UMSV47_libNtve_gf_CreateModelAtPoint("m"' in files["map.galaxy"]
print("PASS AST binds actor constructors across messages and rejects unknown producers")

visual.roots={"gv_actor","gv_other"}
adapter,report=generate(initial["map.galaxy"],[],[],expanded=True,scripts=visual)
assert "UMSV47_Save(k,gv_actor[i0]);" in adapter
assert "gv_actor[i0]=UMSV47_Load(k);" in adapter
assert "UMSV47_Save(k,gv_other)" not in adapter
mixed=ScriptState(rows=visual.rows)
observe_actors(initial,'void Later(){gv_actor[1]=ThirdParty();}',mixed)
assert not mixed.actor_owners and "UMSV47_" not in initial["map.galaxy"]
print("PASS generated actor save and restore cover the same approved owners across lifted workers")

from ums_scenario.analysis.vision_registry import observe_vision
from ums_scenario.templates import Lifecycle
from ums_scenario.frontend.recovery_ast import verify_worker
scope=Lifecycle()
sight=ScriptState(rows=[("gv_r[i0][i1]","revealer",[("i0",2),("i1",3)])])
files={"foo":"""include "TriggerLibs/NativeLib"
revealer[2][3] gv_r;
void Give() {
    // VisRevealerCreate(0,Fake())
    string label="VisRevealerDestroy(test)";
    gv_r[1][2]=VisRevealerCreate(Player(),RegionCircle(Point(2,3),4.0));
}
"""}
helpers, owners=observe_vision(files,"void Later(){ VisRevealerEnable(gv_r[1][2],false); }","",sight,(6,19),scope)
assert "gv_r[][]" in owners and scope.capture and scope.restore
assert "UMSR47_VisRevealerCreate(Player(),UMSR47_RegionCircle(" in files["foo"]
assert '// VisRevealerCreate(0,Fake())' in files["foo"]
assert '"VisRevealerDestroy(test)"' in files["foo"]
assert "UMSR47_VisRevealerEnable(gv_r[1][2],false)" in helpers
assert "gv_r[i0][i1]=umsr47Live[slot]" in helpers
verify_worker(files["foo"]+"\n"+helpers)
print("PASS AST revealer constructors across workers, placed regions, sparse multidimensional aliases")

from ums_scenario.rewind import worker_ping_drops
from ums_scenario.analysis.vision import presentation_owners
cursor="UnitGetOwner(EventUnitTargetUnit())"
script="int[2] gv_flags; void A(){PingDestroy(gv_flags["+cursor+"]);}"
worker=script.replace("EventUnitTargetUnit()","uwEventUnitTargetUnit")
slots=["gv_flags[0]","gv_flags[1]"]
out=worker_ping_drops(worker,slots)
assert "gv_flags[]" in presentation_owners(script,out,"",slots)
assert "gv_flags[]" not in presentation_owners(script,worker,"",slots)
out=worker_ping_drops('void Worker(){/* 🐞 */ PingDestroy(gv_flags[Next(indices[I()])]);}',slots)
assert out.count("Next(")==1 and "UMSR47_Drop_gv_flags(Next(indices[I()]));" in out
print("PASS dynamic marker releases use the suspended event context and evaluate array cursors once")

from ums_scenario.compiler.sound import sound_references
charge="""if ((lv_voice == null)) {
SoundPlayAtPoint(SoundLink("Charge",1),PlayerGroupActive(),Where(),1.0,1.0,1.0);
lv_voice = SoundLastPlayed();
}
Wait(1.0,c_timeGame);
SoundStop(lv_voice,false);
lv_voice = null;"""
flags=[]
replay, tracked=sound_references(charge,"sound lv_voice;",flags)
assert tracked=={"lv_voice"} and flags==["uwSoundSet47_lv_voice"]
assert replay.count("uwSoundSet47_lv_voice=(lv_voice!=null);")==2
assert "!uwSoundSet47_lv_voice" in replay and "UMSW_StopSound" in replay
assert not sound_references(charge+"\nEscape(lv_voice);","sound lv_voice;",[])[1]
print("PASS sound presence remains independent from the lifetime of a replayed voice")

def branched_model(branch):
    scope=ScriptState(rows=[("gv_model","actor",[])])
    files={"local":'include "TriggerLibs/NativeLib"\nactor gv_model;\nvoid Create(){\n'+branch+
           '\ngv_model=libNtve_gf_ActorLastCreated();\n}'}
    observe_actors(files,"",scope)
    return files["local"], scope.actor_owners


left='if (x) {libNtve_gf_CreateActorAtPoint("A",Point(1,2));}'
right=' else {libNtve_gf_CreateModelAtPoint("B",Point(3,4));}'
program,keys=branched_model(left+right)
assert keys=={"gv_model"} and 'UMSV47_libNtve_gf_CreateActorAtPoint("A"' in program
assert 'UMSV47_libNtve_gf_CreateModelAtPoint("B"' in program
assert not branched_model(left)[1] and not branched_model(left+right+"Opaque();")[1]
print("PASS branch-specific visual recipes require an origin on every path")

conditional="""if ((lv_player == 1)) {
libNtve_gf_CreateModelAtPoint("A",PointFromId(1));
}
if ((lv_player == 2)) {
libNtve_gf_CreateModelAtPoint("B",PointFromId(2));
}
lv_model[lv_player] = libNtve_gf_ActorLastCreated();
Wait(8.0,c_timeGame);
libNtve_gf_KillModel(lv_model[lv_player]);"""
worker,n,widths=compile_actions(conditional,"actor[3] lv_model;\nint lv_player;")
assert n==1 and widths["actor"]==3 and worker.count("PointFromId(2)")==1
assert "Cells[2]!=null" in worker
print("PASS conditional model factories capture the chosen point and skip absent visual slots")

panels={"menu":"""int gv_hud;
int gv_panel;
int gv_label;
int gv_empty;
int gv_nonempty;
void Build() {
gv_empty=c_invalidDialogControlId;
gv_nonempty=c_invalidDialogControlId;
gv_nonempty=Unknown();
DialogCreate(1,1,1,1,1,false);
gv_hud=DialogLastCreated();
DialogControlCreate(gv_hud,c_triggerControlTypePanel);
gv_panel=DialogControlLastCreated();
DialogControlCreateInPanelFromTemplate(gv_panel,c_triggerControlTypeLabel,"Label");
DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),20,40);
gv_label=DialogControlLastCreated();
}
void Drop(){
DialogControlDestroy(gv_panel);
}"""}
panel_state=scan_scripts(root,"",panels)
assert panel_state.observed_widgets["gv_label"]=="Control"
assert panel_state.vacant_widgets=={"gv_empty":"Control"},panel_state.vacant_widgets
assert "UMSL47_DialogControlCreateInPanelFromTemplate(gv_panel" in panels["menu"]
verify_worker(panels["menu"])
print("PASS nested panel ownership and untouched UI sentinels exclude unknown writes")

from ums_scenario.frontend.storage import storage
from ums_scenario.source import fields
storage_sample="""const int gv_players=2;
typedef int[(gv_players+1)*2] Stat;
struct Record { Stat[4] value; revealer[5] observers; };
Record[gv_players+1] gv_teams;
int[UnknownSize] gv_unknown;
void Skip(){int gv_local;}
"""
rows=list(fields(storage_sample))
assert storage(storage_sample) is not None
assert rows==[
    ("gv_teams[i0].value[i1][i2]","int",[("i0","3"),("i1","4"),("i2","6")]),
    ("gv_teams[i0].observers[i1]","revealer",[("i0","3"),("i1","5")]),
    ("gv_unknown","DynamicArray",[])]
assert list(fields("int[2147483647+1] gv_overflow;"))==[("gv_overflow","DynamicArray",[])]
print("PASS AST resolves constant expressions, aliases and record arrays without losing unknown dimensions")


from ums_scenario.compiler.retain import guard_retained
from ums_scenario.frontend.recovery_ast import dialog_group
from ums_scenario.fields import window_templates

guard = guard_retained("""void Draw() {
    // DialogDestroy(gv_ignored);
    DialogDestroy(gv_items[Next()].menu);
}""","Dialog",1)
assert "if (handleId>0)" in guard and guard.count("Next()")==1
assert "// DialogDestroy(gv_ignored);" in guard and "UMSL47_HideDialog(gv_items[Next()].menu)" in guard
verify_worker(guard)
print("PASS invalid initial dialog ids never reach the generated visibility setter")

popup_decls = "Popup group;\nfixed alpha;\nint p;\ntext title;"
popup_body = """group.view = c_invalidDialogId;
DialogCreate(300,90,c_anchorCenter,0,0,true);
group.view = DialogLastCreated();
libNtve_gf_CreateDialogItemLabel(group.view,300,90,c_anchorCenter,0,0,title,Color(100,100,100),false,2.0);
group.line = DialogControlLastCreated();
DialogSetVisible(group.view,PlayerGroupSingle(p),true);
libNtve_gf_SetDialogItemBlendMode(group.line,c_triggerBlendModeAdd,PlayerGroupSingle(p));
Wait(0.1,c_timeGame);
libNtve_gf_SetDialogItemBlendMode(group.line,c_triggerBlendModeNormal,PlayerGroupSingle(p));
Wait(5.0,c_timeGame);
alpha = 1.0;
for (; alpha<100.0; alpha+=10.0) {
    DialogSetTransparency(group.view,alpha);
    Wait(0.125,c_timeGame);
}
DialogDestroy(group.view);
Reward(p);
return true;"""
plan = dialog_group(popup_decls,popup_body)
assert plan["dialogs"]==["group.view"] and ["text","title"] in plan["inputs"]
assert "Reward" not in str(plan)
for modified in (
    popup_body.replace("DialogSetVisible", "Reward(p);\nDialogSetVisible"),
    popup_body.replace("group.view,PlayerGroup", "gv_shared,PlayerGroup"),
    popup_body.replace("alpha+=10.0","p+=1"),
    popup_body.replace("Reward(p)", "Expose(group.view)"),
):
    assert not dialog_group(popup_decls,modified)
print("PASS ephemeral popup constructors exclude shared widgets, changed inputs and game rewards")

window = """TimerWindowCreate(gv_count, StringExternal("First"), true, false);
gv_clock = TimerWindowLastCreated();
TimerWindowSetAnchor(gv_clock, c_anchorCenter, 0, 0);
"""
second = window.replace("First","Second")
assert window_templates(window+second)["gv_clock"]
assert not window_templates(window+second.replace("gv_count","gv_other"))["gv_clock"]
assert not window_templates(window+second.replace("c_anchorCenter","c_anchorLeft"))["gv_clock"]
print("PASS localized timer titles may vary while their timer and layout remain identical")


from ums_scenario.compiler.models import borrowed_actors
actor_steps="""item = UnitLastCreated();
model = libNtve_gf_MainActorofUnit(UnitLastCreated());
ActorSend(model, "AnimPlay Stand");
Wait(2.0,c_timeGame);
ActorSend(model, libNtve_gf_SetOpacity(0.7,0.5));"""
actor_defs="unit item;\nactor model;"
body, models, declarations, cells, resume = borrowed_actors(actor_steps,actor_defs)
assert models == [("model", "item")]
assert "int uwBorrowed47_0;" in declarations
assert ("unit", "item") in cells and ("int", "uwBorrowed47_0") in cells
assert len(models)==1 and body.count("uwBorrowed47_0=")==3
assert "libNtve_gf_MainActorofUnit(item)" in "\n".join(resume)
assert "Destroy" not in "\n".join(resume)
for mutation in ("item=Other();","ActorSend(model,RandomAnimation());","Escape(model);"):
    assert not borrowed_actors(actor_steps+"\n"+mutation,actor_defs)[1]
print("PASS borrowed actors follow the restored unit and never enter private model cleanup")


external = "struct Record { int v; }; Record[libTest_gv_count+1][3] gv_entries;"
assert list(fields(external,{"libTest_gv_count":2})) == [
    ("gv_entries[i0][i1].v","int",[("i0","3"),("i1","3")])]
assert list(fields(external))[0][1]=="DynamicArray"
assert list(fields("const int libTest_gv_count=4;\n"+external,{"libTest_gv_count":2}))[0][1]=="DynamicArray"
print("PASS external dimension constants stay scoped to the current compilation")

from ums_scenario.compiler.entry import entry_values
rects=set()
bind=entry_values("gt_Example",3,"region area;", "area=RegionRect(Next(),2.0,3.0,4.0);",
                  "Wait(1.0,c_timeGame);\nUse(RegionRandomPoint(area));",rectangles=rects)
assert rects=={"area"} and bind=="area=uwEntry3;"
try:
    entry_values("gt_Example",3,"region area;", "area=RegionRect(Next(),2.0,3.0,4.0);",
                 "Wait(1.0,c_timeGame);\nUse(area);",rectangles=set())
except ValueError:
    pass
else:
    raise AssertionError("an escaping region requires identity")
print("PASS entry rectangles capture realized geometry once and reject escaped references")


from ums_scenario.frontend.recovery_ast import check_binding_order
for bad in ("void Test(){if(umsr47Lost){return;}}\nbool umsr47Lost;",
            "void Test(){UMSL47_HideDialog(1);}\nvoid UMSL47_HideDialog(int id){}"):
    try:
        check_binding_order({"generated.galaxy":bad})
    except ValueError as exc:
        assert "before declaration" in str(exc)
    else:
        raise AssertionError("late generated declaration reached packaging")
assert "DeclarationOrder" in check_binding_order({
    "test":'void UMSL47_HideDialog(int id);\nvoid Test(){UMSL47_HideDialog(1);}\nvoid UMSL47_HideDialog(int id){}'})
print("PASS generated globals and helpers precede their callers, prototypes accepted")

# LastCreated can cross an array slot search only if every loop iteration
# preserves it. A conditional control must be observed inside its own branch.
from types import SimpleNamespace
from ums_scenario.analysis.widget_lifetime import observe_widgets

ui_flow = """
int[5] gv_slots;
int gv_message;
void Make(int i) {
    DialogCreate(1,2,3,4,5,false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    while(i<5) {
        if(gv_slots[i]==c_invalidDialogId) {
            gv_slots[i]=DialogLastCreated();
            break;
        }
        i+=1;
    }
    // 🛰
    if(i==1) { libNtve_gf_CreateDialogItemLabel(1,10,20,1,0,0,StringToText("L"),Color(1,2,3),false,0.0); }
    else { if(i==2) { libNtve_gf_CreateDialogItemButton(2,10,20,1,0,0,StringToText(""),StringToText("B"),""); } }
    gv_message=DialogControlLastCreated();
    DialogDestroy(gv_slots[0]);
}
"""
def watch_ui_flow(source):
    files={"sample":source}
    from ums_scenario.analysis.globals import ScriptState
    state=ScriptState()
    observe_widgets("",files,state)
    return state.observed_widgets, files["sample"].split("// 🛰")[-1]

fields_ui, emitted_ui=watch_ui_flow(ui_flow)
assert fields_ui=={"gv_slots[]":"Dialog","gv_message":"Control"}, fields_ui
assert emitted_ui.count(",true,UMSL47_DialogControlLastCreated());")==2, emitted_ui
assert "gv_message=DialogControlLastCreated();" in emitted_ui
for opaque in ("Wait(1.0,0);","Other();","DialogDestroy(1);","DialogCreate(1,2,3,4,5,false);"):
    assert "gv_slots[]" not in watch_ui_flow(ui_flow.replace("i+=1;",opaque+"i+=1;"))[0]
assert "gv_message" not in watch_ui_flow(ui_flow.replace("libNtve_gf_CreateDialogItemButton", "Other"))[0]
assert "gv_message" not in watch_ui_flow(ui_flow.replace('2,10,20,1,0,0,StringToText(""),StringToText("B"),""', "2"))[0]
print("PASS AST slot search, conditional registration, stale handle and opaque call rejection")

voice_worker,_,_=compile_actions(charge,"sound lv_voice;")
assert "UMSW_Park(1,1,uwDelay,gt_T)" in voice_worker and "uwDelay,uwSoundSet" not in voice_worker
dynamic_actor="""libNtve_gf_CreateUnitsWithDefaultFacing(1,"Zone",0,1,Point(0,0));
model=libNtve_gf_MainActorofUnit(UnitLastCreated());
Wait(1.0,c_timeGame);
ActorSend(model,libNtve_gf_SetScale(scale*1.05,scale,1.0,0.0));
Wait(2.0,c_timeGame);"""
zone,_,widths=compile_actions(dynamic_actor,"actor model;\nfixed scale;")
assert widths["unit"]==widths["string"]==1
assert zone.count("UnitLastCreated()")==zone.count("libNtve_gf_SetScale(")==1
assert "libNtve_gf_MainActorofUnit(uwHost47_0)" in zone
from ums_scenario.frontend.recovery_ast import check_binding_order
large="void First(){UMS47_Late();}\n/*"+(";"*400001)+"*/\nvoid Middle(){}\nvoid UMS47_Late(){}"
try:
    check_binding_order({"test":large})
except ValueError as exc:
    assert "line 4" in str(exc), exc
else:
    raise AssertionError("cross-chunk forward call was not detected")
print("PASS preserved trigger identity, unit actor computed message and cross-chunk order")

bool_source="""bool Pick(int i) {
    if (i<1) { return false; }
    Wait(0.5,c_timeGame);
    return true;
}"""
bool_graph=helper_graph(bool_source)
bool_pool=RecursiveEntries(2,bool_source,False,wait_worker)
split_bool,_=bool_pool._expand("bool chosen;\n// Actions\nif (!runActions) {return true;}\nchosen = Pick(Initial());\nApply(chosen);\nreturn true;",bool_graph,True)
bool_workers={1:("gt_T",*wait_worker("gt_T",split_bool,1,bool_source))}
bool_install,_=extra_entries(bool_workers,bool_pool.entries.values(),[])
bool_program=frame_io(bool_workers,0,install=bool_install)
assert bool_program.count("Initial()")==1
assert "uwReturnBool[uwSlot]" in bool_program and "UMSW_ReturnBool(uwParent," in bool_program
assert "child==1024" in bool_program and "uwReturnBool[i]=UMS_LoadInt" in bool_program
print("PASS partitioned boolean helper returns to the parked parent and survives rejoin")

contextual_source="""void SetLabel(int p) { Label(p,EventPlayer()); }
bool SelectOption(int n) {
    SetLabel(n);
    Wait(0.5,c_timeGame);
    Credit(EventPlayer());
    return true;
}"""
ctx=helper_graph(contextual_source)
ctx_pool=RecursiveEntries(2,contextual_source,False,wait_worker)
ctx_root,_=ctx_pool._expand("bool ok;\n// Actions\nif (!runActions) {return true;}\nok=SelectOption(2);\nreturn true;",ctx,True)
assert ctx_root.count("EventPlayer()")==1
ctx_worker=ctx_pool.entries["SelectOption"][2]
assert "EventPlayer()" not in ctx_worker and "SetLabel(" not in ctx_worker
assert "uwEventPlayer=uwArg1024_99" in ctx_worker
assert "uwDataplayer" in ctx_worker
assert "Label(" in ctx_worker and "Credit(" in ctx_worker
print("PASS branch partition carries event player through nested non-waiting helpers")

conditional_life=ScriptState(rows=[("gv_fx","actor",[])])
files={"source":'include "TriggerLibs/NativeLib"\nactor gv_fx;\nvoid Make(bool x){\n'+left+
       '\ngv_fx=libNtve_gf_ActorLastCreated();\n}'}
observe_actors(files,"",conditional_life)
assert conditional_life.conditional_actors=={"gv_fx"} and not conditional_life.actor_owners
assert "UMSV47_libNtve_gf_CreateActorAtPoint" in files["source"]
print("PASS live conditional actor provenance distinct from unconditional coverage")


panel_actions="""DialogCreate(500,500,c_anchorCenter,0,0,true);
gv_hud=UMSL47_DialogLastCreated();
DialogSetImageVisible(gv_hud,false);
libNtve_gf_CreateDialogItemImage(DialogLastCreated(),20,20,c_anchorCenter,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
gv_icons[2]=UMSL47_DialogControlLastCreated();
TriggerExecute(gt_Animate,true,false);
Wait(0.5,c_timeGame);
libNtve_gf_CreateDialogItemImage(DialogLastCreated(),24,24,c_anchorCenter,0,0,StringToText(""),"glow.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
lv_glow=DialogControlLastCreated();
SoundPlay(SoundLink("Cue",-1),PlayerGroupAll(),100.0,0.0);
Wait(0.5,c_timeGame);
DialogControlFadeTransparency(lv_glow,PlayerGroupAll(),0.5,100.0);
UMSL47_DialogDestroy(gv_hud);"""
stamped = panel_actions.replace("UMSL47_DialogLastCreated()",
    'UMSL47_Claim("A0123456789abcdef",false,UMSL47_DialogLastCreated())').replace(
    "UMSL47_DialogControlLastCreated()",
    'UMSL47_Claim("Aabcdef0123456789"+"_"+IntToString(2),true,UMSL47_DialogControlLastCreated())')
rebuilt,_,_=compile_actions(stamped,"int lv_glow;")
assert rebuilt.count("uwSequenceOwner48=gv_hud;")==2
assert rebuilt.count("UMSL47_Claim(")==4
assert rebuilt.count('UMSW_ResumeFade50("Aabcdef0123456789"+"_"+IntToString(2),gv_icons[2],gv_hud,1,uwSlot);')==1
assert 'UMSL47_Owns("A0123456789abcdef",false,gv_hud) &&' in rebuilt
companion = "\n".join(stamped.splitlines()[3:5]).replace("DialogLastCreated()", "gv_hud")
companion += "\nWait(0.5,c_timeGame);\nwhile (true) { Wait(0.5,c_timeGame); }"
paint, _, _ = compile_actions(companion, "")
assert "uwSequenceOwner48" not in paint
assert paint.count("uwPinnedChild50_0=gv_icons[2];")==2
assert paint.count("UMSW_PinChild50(")>=2
assert paint.count("UMSW_ResumeFade50(")==1
for broken in (stamped.replace("IntToString(2)", "IntToString(1)"),
               stamped.replace("IntToString(2)", "IntToString(Next())"),
               stamped.replace('"A0123456789abcdef"', 'Other()')):
    assert "uwSequenceOwner48=gv_hud;" not in compile_actions(broken,"int lv_glow;")[0]
print("PASS phased UI replay preserves ownership stamps and rejects changed or computed coordinates")
worker,count,types=compile_actions(panel_actions,"int lv_glow;")
assert worker.count("uwSequenceOwner48=gv_hud;")==2
assert worker.count("CreateDialogItemImage(uwSequenceOwner48,24,24")==1
assert worker.count("CreateDialogItemImage(gv_hud,24,24")==1
assert "uwSequenceOwner48=uwData" not in worker
assert worker.count("TriggerExecute(gt_Animate")==1 and worker.count('SoundLink("Cue"')==1
assert worker.count("gv_hud=UMSL47_DialogLastCreated()")==2 and 'if (uwPc>=2)' in worker
assert "lv_glow=uwData" not in worker and "[uwSlot]=lv_glow;" not in worker
assert worker.count("lv_glow=UMSL47_DialogControlLastCreated();")==2
assert worker.count("UMSW_ResumeLocal50(")==1
assert "UMS47.Sequence." not in compile_actions(panel_actions.replace("500,500","Width(),500"),"int lv_glow;")[0]
runtime=frame_io({1:("gt_T",worker,count,types)},0)
assert "uwPending[i] && !(uwOwner[i]==1)" in runtime
print("PASS restore literal parent panel and rebind locals before resuming the companion, no event or sound replay")

colors,_=generate("color[8001] gv_colors;",[],[],expanded=True)
assert "ColorGetComponent(umsPreviousColor47,3)" in colors and "p%30==0 ||" in colors
assert "gv_colors[i0]=umsPreviousColor47;" in colors and colors.count("umsPreviousColor47=gv_colors[i0];")==2
print("PASS large RGBA arrays preserve alpha changes and start each independent mask with a literal")


from ums_scenario.analysis.actor_batches import observe_batches
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.templates import Lifecycle
decor_source="""// Astral code point \U0001F332
actor[3][64] trees;
int[3] current;
actor Spawn(string model, fixed x) {
    actor a;
    libNtve_gf_CreateActorAtPoint(model, Point(x, 2.0));
    a=libNtve_gf_ActorLastCreated();
    return a;
}
void Register(int z,actor a) {
    trees[z][current[z]]=a;
    current[z]+=1;
}
void Populate() {
    actor item;
    item=Spawn("Pine", 1.0);
    Register(2,item);
}
"""
def batch_plan(src):
    state=ScriptState()
    state.rows=[("trees[i0][i1]","actor",[("i0","3"),("i1","64")]),("current[i0]","int",[("i0","3")])]
    files={"zone":src}
    lifecycle=Lifecycle()
    module,owners=observe_batches(files,"","",state,lifecycle)
    if owners:
        assert "Recipe[2][current[2]-1]=1;" in files["zone"]
        assert all((lifecycle.before_load,lifecycle.restore,lifecycle.capture))
        assert not index(module)["errors"]
    return owners
assert "trees[][]" in batch_plan(decor_source)
for extra in ("void Reset(){current[2]=0;}", "void Spend(){current[2]+=1;}",
              "void libNtve_gf_CreateActorAtPoint(string s,point x){}"):
    assert not batch_plan(decor_source+extra)
assert batch_plan(decor_source+"int Count(){return current[2];}")
from ums_scenario.analysis.actor_owners import observe_actors
actor_lib='include "TriggerLibs/NativeLib"\nactor gv_item; void Setup(){gv_item=ActorFromDoodad(DoodadFromId(275));}'
for other, supported in [('void Second(){ActorSend (gv_item,"Destroy");}',False),
                          ('// ActorSend(gv_item,"Destroy");',True)]:
    state=ScriptState(rows=[("gv_item","actor",[])])
    actor_files={"a":actor_lib,"b":other}
    observe_actors(actor_files,"",state)
    assert ("gv_item" in state.actor_owners)==supported
    assert (actor_files["a"]!=actor_lib)==supported
    assert actor_files["b"]==other
for old,new in (("return a;", "Credit(); return a;"),("Register(2,item);","Register(2,item); Credit();"),
                ('"Pine"','RandomModel()'),("current[z]+=1;", "current[z]+=2;")):
    assert not batch_plan(decor_source.replace(old,new))
print("PASS deterministic visual batches require a pure constructor, literal inputs and append-only storage")


from ums_scenario.rewind import objective_pings
from ums_scenario.analysis.actor_owners import observe_map_actors
campaign_marker="""void Setup(point p,bool mode,text tip) {
    libVCMI_gf_CreateObjectivePing(mode,p,tip);
    PingSetColor(PingLastCreated(),Color(70,0,0));
}
void Make() {
    Setup(PointFromId(42),true,GetCaption());
    gv_info.goal[1] = PingLastCreated();
}
"""
snippet,markers=objective_pings(campaign_marker,Lifecycle())
assert markers==["gv_info.goal[1]"] and '"PingObjective"' in snippet and 'GetCaption' not in snippet
assert 'UMS_PingState(' in snippet and 'libVCMI_gf_CreateObjectivePing' not in snippet
assert 'PingLastCreated' not in snippet and 'UMS_LoadPoint(' in snippet
assert not objective_pings(campaign_marker.replace("PingSetColor","Reward(); PingSetColor"),Lifecycle())[1]
assert not objective_pings(campaign_marker.replace(",true,",",Select(),"),Lifecycle())[1]
print("PASS campaign objective through an argument-reordering helper, no reward or text getter replay")

placed_visual="""// Global Structures
struct Sheet {
    actor[2] model;
};
// Global Variables
Sheet gv_info;
void Setup() {
    libNtve_gf_AttachModelToActor(ActorFromDoodad(DoodadFromId(275)), "Frame", "Origin");
    gv_info.model[0] = libNtve_gf_ActorLastCreated();
    ActorSend(gv_info.model[0], "SetTeamColor 0,0,255 0,0,255");
}
"""
view=ScriptState()
hooked,_=observe_map_actors({},placed_visual,"",placed_visual,view)
assert "gv_info.model[]" in view.actor_owners
assert 'UMSV47_libNtve_gf_AttachModelToActor(275,' in hooked
assert not index(hooked)["errors"]
unknown=placed_visual.replace("275","Next()")
assert observe_map_actors({},unknown,"",unknown,ScriptState())[0]==unknown
print("PASS GUI record with stable placed actor host and dynamic parent rejection")

# A replayed actor must have exactly one owner even if the script also
# matches the general dynamic actor observer. A projection of one array
# slot alone cannot suppress the observer for another slot.
replayed = """// Global Structures
struct Visuals { actor[2] models; };
// Global Variables
Visuals gv_fx;
void Create() {
    libNtve_gf_CreateActorAtPoint("Flare",Point(1,2));
    gv_fx.models[0]=libNtve_gf_ActorLastCreated();
    libNtve_gf_CreateActorAtPoint("Flare",Point(3,4));
    gv_fx.models[1]=libNtve_gf_ActorLastCreated();
}
void Stop() {
    ActorSend(gv_fx.models[0],"Destroy");
    gv_fx.models[0]=null;
    ActorSend(gv_fx.models[1],"Destroy");
    gv_fx.models[1]=null;
}
"""
def replay_plan(recipe):
    actor_state = ScriptState()
    code, _ = observe_map_actors({},replayed,"",replayed,actor_state,recipe)
    return code, actor_state.actor_owners
assert replay_plan(replayed) == (replayed, set())
for recipe in ("", replayed.replace("gv_fx.models[1]","gv_other.models[1]")):
    rewritten, owned = replay_plan(recipe)
    assert "UMSV47_libNtve_gf_CreateActorAtPoint" in rewritten and owned == {"gv_fx.models[]"}
print("PASS static actor ownership suppresses duplicate journals only for complete families")


from ums_scenario.analysis.ownership import trigger_ids
from ums_scenario.analysis.records import compatible
import xml.etree.ElementTree as ET
preset=ET.fromstring('<Element><VariableType><Type Value="preset"/><TypeElement Type="Preset" Library="Ntve" Id="C5797A54"/></VariableType></Element>')
assert compatible(("color","","tint"),preset,{})
assert not compatible(("int","","tint"),preset,{})
opaque="gt_abcdefghijklmnop"
source=f"""trigger {opaque};
void Init() {{
    {opaque}=TriggerCreate("{opaque}_Func");
}}
"""
tree=ET.fromstring("<TriggerData/>")
rev="12345678"*3
assert not trigger_ids(tree,source)
assert trigger_ids(tree,source,revision=rev)=={opaque:"script:"+rev+"/"+opaque}
assert not trigger_ids(tree,source+"void Stop(){ TriggerDestroy("+opaque+"); }",revision=rev)
assert not trigger_ids(tree,source.replace("_Func","_Other"),revision=rev)
from ums_scenario.frontend.recovery_ast import _analysis
from ums_scenario.native import core

with TemporaryDirectory() as folder:
    directory = Path(folder)
    xml = ('<TriggerData><Root><Item Type="Trigger" Id="A"/></Root>'
           '<Element Type="Trigger" Id="A"/></TriggerData>')
    def resolve(extra=""):
        edits, pins = core.editor_bindings(_analysis(), directory, xml, source, source+"\n"+extra, rev)
        assert not edits
        return pins
    assert resolve() == {opaque: "script:"+rev+"/"+opaque}
    labels = directory/"frFR.SC2Data"/"LocalizedData"
    labels.mkdir(parents=True)
    (labels/"TriggerStrings.txt").write_text("Trigger/Name/A=abcdefghijklmnop", encoding="utf-8-sig")
    assert resolve() == {opaque: "A"}
    assert not resolve("void Stop(){ TriggerDestroy("+opaque+"); }")
    assert not resolve("void Replace(){ "+opaque+"=other; }")
_, review = generate("trigger gt_UMSStart; trigger gt_UMSShop; trigger gt_umsReward;", [], [])
assert "gt_UMSStart" not in review and "gt_UMSShop" in review and "gt_umsReward" in review, review
print("PASS editor bindings across locales, revision fallback and destructive sibling includes")
print("PASS native preset base type and single-owner trigger identity limited to a map revision")

named_actor="""    actor[2] lv_pending;
    doodad lv_lift;
    int lv_i;
    // Actions
    if (!runActions) {return true;}
    lv_lift=DoodadFromId(1234567890);
    ActorSend(ActorFromDoodad(DoodadFromId(1234567890)), "AttachModelOffset Ship {} {Origin 0} 0,1,2");
    lv_pending[0]=ActorFromActor(ActorFromDoodad(DoodadFromId(1234567890)), "ShipBody");
    lv_i=0;
    ActorSend(lv_pending[lv_i], "SetTeamColor 255,0,0 255,0,0");
    Wait(0.5,c_timeGame);
    ActorSend(ActorFromDoodad(lv_lift), "SetOpacity 1");
    ActorSend(lv_pending[lv_i], "Destroy Immediate");
    Wait(0.5,c_timeGame);
    return true;"""
worker,count,types=wait_worker("gt_T",named_actor,1)
assert count==2 and types["doodad"]==1 and types["actor"]==1
assert worker.count("AttachModelOffset")==2 and worker.count("ActorFromActor")==2
assert "libNtve_gf_ActorLastCreated" not in worker and "[lv_i]=0;" in worker
runtime=frame_io({1:("gt_T",worker,count,types)},0,doodads=[1234567890])
assert "UMSW47_doodadValid" in runtime and not index(runtime)["errors"]
for rejected in [named_actor.replace("Ship {}","SomethingElse {}").replace("AttachModelOffset","Award"),
                 named_actor.replace("1234567890","Next()"),named_actor.replace("ShipBody\"", "ShipBody\"+Next()")]:
    try:
        wait_worker("gt_T",rejected,1)
    except ValueError:
        continue
    raise AssertionError("indirect actor constructor replayed")
print("PASS named offsets, team color, destroy tombstone and 10-digit placed doodad frame")

borrowed=placed_visual.replace('    libNtve_gf_AttachModelToActor(ActorFromDoodad(DoodadFromId(275)), "Frame", "Origin");','').replace("libNtve_gf_ActorLastCreated()", "ActorFromDoodad(DoodadFromId(275))")
view=ScriptState()
hooked,_=observe_map_actors({},borrowed,"",borrowed,view)
assert "gv_info.model[]" in view.actor_owners and "UMSV47_ActorFromDoodad(275)" in hooked
assert not index(hooked)["errors"]
print("PASS borrowed references preserve actor identity without claiming the placed object")

from ums_scenario.fields import layout_recipes
stock_source="""int[4] lib2_gv_panel;
void Bind(int lp_n) {
    DialogControlHookupStandard(c_triggerControlTypeImage, ("UI/Frame" + IntToString(lp_n) + "/Border"));
    lib2_gv_panel[lp_n]=DialogControlLastCreated();
    DialogControlSetPositionRelative(Other(),PlayerGroupAll(),c_anchorLeft,lib2_gv_panel[lp_n],c_anchorLeft,1,1);
}"""
assert layout_recipes(stock_source)=={"lib2_gv_panel[i0]":[[["*"],"c_triggerControlTypeImage",'("UI/Frame"+IntToString(i0)+"/Border")']]}
for bad in ["Other()","lp_m","lp_n+1"]:
    assert not layout_recipes(stock_source.replace("IntToString(lp_n)",f"IntToString({bad})"))
assert not layout_recipes(stock_source+"void Drop(){DialogControlDestroy(lib2_gv_panel[0]);}")
for invalid in [
    "void Drop(){DialogControlSetCustom(lib2_gv_panel[0]);}",
    "void Drop(){libNtve_gf_SetDialogItemCustom(lib2_gv_panel[0]);}",
    "void Drop(){DialogControlSetVisible(lib2_gv_panel[0]);}",
    "void DialogControlSetPositionRelative(int a,playergroup g,int b,int c,int d,int x,int y){DialogControlDestroy(c);}",
    "string IntToString(int x){return Other();}",
    "int DialogControlLastCreated(){return 42;}",
]:
    assert not layout_recipes(stock_source+invalid), invalid
print("PASS stock bindings require exact SDK calls and exclude user-defined lookalikes")
print("PASS indexed stock layout replay uses only its own subscript, accepts relative anchors and rejects getters")

movie_wait="""    // Actions
    if (!runActions) {return true;}
    WaitForCutsceneToEnd(CutsceneGetTriggerControl(gv_film[EventPlayer()]));
    UnitKill(gv_target);
    return true;"""
worker,count,types=wait_worker("gt_T",movie_wait,1,"",True)
assert count==1 and worker.count("CutsceneGetTriggerControl(")==1
assert worker.index("uwMovieId=CutsceneGetTriggerControl(")<worker.index("UMSW_Park(")
assert "WaitForCutsceneToEnd(uwMovieId)" in worker and not index(worker)["errors"]
print("PASS single evaluation of a nested cutscene control waiting on the event player")


from ums_scenario.analysis.records import unused_members, global_ids
from ums_scenario.frontend.storage import storage
from pathlib import Path
import tempfile
import xml.etree.ElementTree as ET
record_source = """struct gs_Layer { actor[4] lv_handles; playergroup[3] lv_abcdefghijklmnop; };
struct gs_State { gs_Layer[2] lv_layers; };
gs_State gv_root;
void Init() { gv_root.lv_layers[0].lv_abcdefghijklmnop[1] = PlayerGroupEmpty(); }
"""
rows = storage(record_source)
leaf = "gv_root.lv_layers[i0].lv_handles[i1]"
anon = "gv_root.lv_layers[i0].lv_abcdefghijklmnop[i1]"
assert unused_members(record_source, rows) == {leaf}
for use in ["Use(gv_root)", "Use(gv_root.lv_layers[1])",
            "Use(gv_root.lv_layers[1].lv_handles[0])",
            "gv_root.lv_layers[0] = gv_root.lv_layers[1]"]:
    assert not unused_members(record_source + "void Go() { " + use + "; }", rows)
with tempfile.TemporaryDirectory() as folder:
    xml = ET.fromstring("<TriggerData/>")
    assert not global_ids(Path(folder),xml,record_source)[0]
    assert global_ids(Path(folder),xml,record_source,"a"*24)[0]=={anon:"script:"+"a"*24+"/"+anon}
print("PASS nested record identity per revision and unused actor proof with whole-record escapes")


from ums_scenario.analysis.widget_lifetime import observe_widgets
from ums_scenario.analysis.globals import ScriptState
wrappers = """int lib2_gv_panel;
int[5] lib2_gv_face;
trigger auto_lib2_gf_Show_Trigger;
void Init() {
    lib2_gv_panel = c_invalidDialogId;
    lib2_gv_face[0] = c_invalidDialogControlId;
    PortraitGetTriggerControl(lib2_gv_face[1]);
}
void lib2_gf_Show() {
    auto_lib2_gf_Show_Trigger=TriggerCreate("auto_lib2_gf_Show_TriggerFunc");
    TriggerExecute(auto_lib2_gf_Show_Trigger,false,false);
}
bool auto_lib2_gf_Show_TriggerFunc(bool testConds,bool runActions) {
    DialogCreate(1,1,1,1,1,false);
    lib2_gv_panel = DialogLastCreated();
    DialogDestroy(lib2_gv_panel);
    return true;
}
"""
widgets = ScriptState()
observe_widgets(wrappers,{},widgets)
assert widgets.vacant_widgets=={"lib2_gv_face[]":"Control"}
assert widgets.dormant_widgets=={"lib2_gv_panel":("Dialog","lib2_gf_Show")}
for body in ["lib2_gf_Show();", "TriggerCreate(GetName());",
             'TriggerCreate("auto_lib2_gf_Show_TriggerFunc");',
             "Use(lib2_gv_panel);", "ref=lib2_gf_Show;", "lib2_gv_panel=2;"]:
    widgets = ScriptState()
    observe_widgets(wrappers + "void Go() {"+body+"}",{},widgets)
    assert not widgets.dormant_widgets,body
for body in ["lib2_gv_face[2]=DialogControlLastCreated();", "Use(lib2_gv_face);", "Use(lib2_gv_face[2]);"]:
    widgets = ScriptState()
    observe_widgets(wrappers + "void Go() {"+body+"}",{},widgets)
    assert not widgets.vacant_widgets,body
print("PASS embedded default-only widgets, wrapper references and opaque array escapes")


from ums_scenario.analysis.external_state import reference_targets,verified_record
from ums_scenario.fields import generate
refs_source="""trigger gt_Ready;
region lib1_gv_area;
trigger lib1_gv_action;
void Assign(bool mode) {
    lib1_gv_area=null;
    if (mode) { lib1_gv_area=RegionFromId(14); }
    else { lib1_gv_area=RegionFromId(2); }
    lib1_gv_action=gt_Ready;
}
"""
kinds={"lib1_gv_area":"region","lib1_gv_action":"trigger"}
with tempfile.TemporaryDirectory() as folder:
    folder=Path(folder)
    (folder/"Regions").write_text('<regions><region id="14"/><region id="2"/></regions>')
    ids=reference_targets(refs_source,kinds,folder)
    assert ids=={"lib1_gv_area":(2,14),"lib1_gv_action":("gt_Ready",)}
    for expr in ("GetArea()", "RegionFromId(500)", "RegionFromId(Pick())"):
        assert "lib1_gv_area" not in reference_targets(refs_source.replace("RegionFromId(14)",expr),kinds,folder)
    state=ScriptState(roots=set(kinds),rows=[(n,t,[]) for n,t in kinds.items()],static_refs=ids)
    adapter,_=generate(refs_source,[],[],expanded=True,scripts=state)
    assert "lib1_gv_action=gt_Ready;" in adapter and "lib1_gv_area=RegionFromId(14);" in adapter
    assert "lib1_gv_area=null;" in adapter and "Invalid region target" in adapter
    assert not index(adapter)["errors"]
record=[["lv_rank","int",[],1],["lv_wins_team","int",[],2]]
assert verified_record(record,[("rank","preset"),("wins_(team)","int")])
assert not verified_record(record,[("rank","dialog"),("wins_(team)","int")])
assert not verified_record(record,[("wins_team","int"),("rank","int")])
print("PASS external record and reference identities, stale regions and mismatched UI properties rejected")


from ums_scenario.analysis.identities import declared_banks
with tempfile.TemporaryDirectory() as folder:
    folder=Path(folder)
    (folder/"BankList.xml").write_text('<BankList><Bank Name="Campaign1" Player="1"/>'
        '<Bank Name="Campaign1" Player="2"/><Bank Name="Campaign1BAK" Player="1"/>'
        '<Bank Name="UMS12Other"/><Bank Name=".."/><Bank Name="path/file"/></BankList>')
    assert declared_banks(folder)=={"Campaign1","Campaign1BAK"}
    (folder/"BankList.xml").write_text("<BankList>")
    assert not declared_banks(folder)
print("PASS external bank keys from a map-owned preload manifest only")


stock_record="""struct gs_Stock { int lv_frame; };
gs_Stock lib9_gv_ui;
void Init() {
    lib9_gv_ui.lv_frame=DialogControlHookupStandard(c_triggerControlTypeImage,"UIContainer/Fade");
    DialogControlFadeTransparency(lib9_gv_ui.lv_frame,PlayerGroupAll(),3.0,100.0);
}
"""
assert layout_recipes(stock_record)=={"lib9_gv_ui.lv_frame":[[[],"c_triggerControlTypeImage",'"UIContainer/Fade"']]}
for body in ["lib9_gv_ui=other;", "Pass(lib9_gv_ui);", "DialogControlDestroy(lib9_gv_ui.lv_frame);",
             "lib9_gv_ui.lv_frame=GetOther();"]:
    assert not layout_recipes(stock_record+"void Drop() {"+body+"}"),body
print("PASS direct layout hookups in external record fields and whole-record escape proof")


dormant=ScriptState(roots={"lib2_gv_panel"}, rows=[("lib2_gv_panel","int",[])],
                    hints={"lib2_gv_panel":"Dialog"}, dormant_widgets={"lib2_gv_panel":("Dialog","lib2_gf_Show")})
code,_=generate(wrappers,[],[],expanded=True,scripts=dormant)
assert code.count("Unexpected library widget")==2
guard=next(i for i,line in enumerate(code.splitlines()) if "UMS_LoadInt(k)!=c_invalidDialogId" in line)
assert code.splitlines()[guard-1].strip().startswith('k="A')
assert "return false;" in code.splitlines()[guard]
print("PASS preflight reads the dormant-widget key in a boolean callback")


from ums_scenario.frontend.recovery_ast import verify_worker
verify_worker('void X() {return;} bool Y() { /* return; */ return true; }')
for signature,action in (("bool","return;"),("void","return 1;"),("int","return;")):
    try:
        verify_worker(signature+" Test() { if (true) { "+action+" } }")
    except ValueError as exc:
        assert "Test line" in str(exc)
    else:
        raise AssertionError("Mismatched return accepted")
print("PASS AST rejects missing and extraneous return values inside nested control flow")

from ums_scenario.presentation import observe_actions, presentation_token
for arg in ["lp_target", "arbitraryName", "obj.slot", "table[0]", "getter()"]:
    assert presentation_token("libNtve_gf_PlayAnimation", [f"ActorFromDoodad({arg})", "c_animNameDefault"]) is None
recipes = {}
cmd = 'libNtve_gf_PlayAnimation(ActorFromDoodad(target), c_animNameDefault, "Cover Start", c_a | c_b, 0.0);'
tracked = observe_actions(cmd,recipes,{},{},doodads=[2,2,7])
assert tracked.count(cmd)==1 and tracked.count("UMSX_Observe")==2
assert len(recipes)==2 and all("target" not in recipe for recipe in recipes.values())
assert all(any(f"DoodadFromId({i})" in line for line in recipes.values()) for i in [2,7])
assert observe_actions(cmd.replace("target","GetTarget()"),{},{},{},doodads=[2])==cmd.replace("target","GetTarget()")
print("PASS callbacks use placed identities without replaying local references or getters")

from ums_scenario.frontend.recovery_ast import _worker_parser
check_vision=_worker_parser()[0].get("umsPlayerVision")
src="""revealer[4] beams;
void Init(int n) {
    VisRevealerCreate(n,RegionFromId(14));
    beams[n]=VisRevealerLastCreated();
}
void Event(int p) { VisRevealerEnable(beams[p],false); }
"""
assert check_vision(src,"beams")==14
for broken in [src.replace("beams[n]","beams[1]"),src.replace("beams[n]","Other(); beams[n]"),
               src.replace("RegionFromId(14)","RegionFromId(n)"),src+"void Bad(){ Escape(beams[1]); }"]:
    assert check_vision(broken,"beams")==0
scope=Lifecycle()
sight=ScriptState(rows=[("beams[i0]","revealer",[("i0",4)])],external_vision={"beams":14})
files={"foo":'include "TriggerLibs/NativeLib"\n'+src}
helpers, owners=observe_vision(files,"","",sight,(14,),scope)
assert "UMSR47_Adopt(beams[p],p,RegionFromId(14))" in files["foo"]
assert scope.capture[-2:]==["UMSR47_ExternalVision();","UMSR47_SaveVision();"]
assert "beams[i0]=umsr47Live[slot]" in helpers
verify_worker(files["foo"]+"\n"+helpers)
print("PASS external vision ownership requires a matching creator, player index and placed region")

# A player-specific transient panel must replay for the captured audience.
# Its setup can select a different player or grant rewards on the next turn.
audience_panel="""lv_viewers=PlayerGroupEmpty();
PlayerGroupAdd(lv_viewers,gv_current);
gv_ready=true;
"""+panel_actions.replace("DialogSetImageVisible(gv_hud,false);",
    "DialogSetImageVisible(gv_hud,false);\nDialogSetVisible(gv_hud,lv_viewers,true);")
personal,count,types=compile_actions(audience_panel,"int lv_glow;\nplayergroup lv_viewers;")
assert "// Restore literal panel owner" in personal
# The audience is a player group. Suspension must keep the trigger as its owner.
assert personal.count("uwDelay,gt_T);") == 2 and "uwDelay,lv_viewers);" not in personal
assert personal.count("DialogSetVisible(gv_hud,lv_viewers,true)")==2
assert personal.count("PlayerGroupAdd(")==1 and personal.count('SoundLink("Cue"')==1
assert personal.index("lv_viewers=uwDataplayergroup")<personal.index("DialogSetVisible(gv_hud,lv_viewers,true)")
assert personal.count("gv_ready=true;")==1
for bad in ("UnknownGroup()", "gv_other"):
    altered=audience_panel.replace("gv_hud,lv_viewers,true","gv_hud,"+bad+",true")
    assert "// Restore literal panel owner" not in compile_actions(altered,"int lv_glow;\nplayergroup lv_viewers;")[0]
print("PASS panel reuses frame audience without repeating player selection, sounds or setup effects")

# The implicit item in a waiting handler may have been replaced by a
# companion worker. Pin it to the constructor in both execution paths.
sequence = panel_actions.replace(
    "DialogControlFadeTransparency(lv_glow,PlayerGroupAll(),0.5,100.0);",
    "DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.5,100.0);")
worker,_,_=compile_actions(sequence,"int lv_glow;")
assert worker.count("uwSequenceItem50=DialogControlLastCreated();")==2,worker
assert worker.count("DialogControlFadeTransparency(uwSequenceItem50,")==2,worker
assert "uwSequenceItem50=uwData" not in worker
assert "DialogControlFadeTransparency(DialogControlLastCreated()," not in worker
print("PASS post-wait control references follow freshly created items on live and resumed paths")

from ums_scenario.frontend.recovery_ast import _analysis
worker=_analysis()
cleanup="""// 🔆 тело
include "TriggerLibs/NativeLib"
actor pending;
trigger h;
bool Drop_TriggerFunc(bool testConds,bool runActions){
    actor item = pending;
    Wait(1.0,c_timeGame);
    ActorSend(item,"Destroy Immediate");
    return true;
}
void Drop(actor a) {
    pending = a;
    h=TriggerCreate("Drop_TriggerFunc");
    TriggerExecute(h,false,false);
}
void Create(){
    libNtve_gf_CreateModelAtPoint("foo", Location());
    Drop(libNtve_gf_ActorLastCreated());
}"""
model="""actor Spawn(point pos, fixed duration){
    string msg;
    msg="";
    libNtve_gf_CreateModelWithPointFacing("foo",pos,0);
    msg="SetScale 1";
    ActorSend(libNtve_gf_ActorLastCreated(),msg);
    Delay(libNtve_gf_ActorLastCreated(),duration);
    return libNtve_gf_ActorLastCreated();
}"""
timed,update=worker.visual_factories(model,{"Delay"},[cleanup])
# A script-only map stores the authored program in an include. Timing
# still sees all definitions, without treating its own reads as escapes.
assert worker.visual_factories("", {"Delay"}, [cleanup, model]) == (timed, update)

assert timed == {"Spawn": (["point", "fixed"], 1)}
assert update is not None
file, transformed, retired = update
assert (file, retired) == (0, ["pending"])
assert transformed.count('UMSW47_ModelAtPoint("foo", Location())') == 1
assert transformed.count('UMSW47_CleanupOwner(pending)') == 1
assert transformed.startswith('// 🔆 тело\ninclude "TriggerLibs/NativeLib"')
assert worker.visual_factories(model, set(), [transformed]) == ({}, None)
assert worker.visual_factories("void Read(){Use(pending);}", set(), [cleanup]) == ({}, None)
assert worker.visual_factories("", set(), [cleanup, "void Read(){Use(pending);}"]) == ({}, None)
assert worker.visual_factories("", set(), [cleanup, cleanup]) == ({}, None)
assert worker.visual_factories("", set(), [cleanup.replace("include ", "// include ")]) == ({}, None)
print("PASS native actor cleanup and duration bindings preserve Unicode ranges and reject escaped parameters")
