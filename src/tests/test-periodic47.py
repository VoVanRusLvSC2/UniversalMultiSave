"""Exercise the actual periodic-event rewrite above the old 96-clock ceiling."""
import xml.etree.ElementTree as ET
from ums_scenario.events import bind_attack_clocks
from ums_scenario.frontend.recovery_ast import verify_worker

def fixture(statements):
    root=ET.Element("TriggerData")
    group=ET.SubElement(root,"Root")
    source=[]
    for i,stmt in enumerate(statements):
        name=f"gt_Clock{i}"
        ET.SubElement(group,"Item",Type="Trigger",Id=str(i))
        node=ET.SubElement(root,"Element",Type="Trigger",Id=str(i))
        ET.SubElement(node,"Identifier").text=f"Clock{i}"
        ET.SubElement(node,"Event",Type="FunctionCall",Id=f"a{i}")
        call=ET.SubElement(root,"Element",Type="FunctionCall",Id=f"a{i}")
        ET.SubElement(call,"FunctionDef",Library="Ntve",Id="6D565EB4")
        source.append(f"""trigger {name};
bool {name}_Func (bool testConds, bool runActions) {{
    return true;
}}
void {name}_Init () {{
    // 🟢 comment before event
    {stmt.replace("TARGET",name)}
}}
""")
    return root,"".join(source)

event="TriggerAddEventTimePeriodic(TARGET, 15.0, c_timeGame);"
root,code=fixture([event]*160)
new,clocks,report=bind_attack_clocks(root,code)
assert not root.findall(".//Event") and new.count("🟢")==160
assert "TriggerAddEventTimePeriodic" not in new and "clock budget" not in report
assert clocks.count("UMSA_Clock(gt_Clock")==160
verify_worker(new+clocks)
for stmt in ["if (go) { "+event+" }",event+event,"if (stop) { return; } "+event,
             event.replace("15.0","RandomFixed(1.0,2.0)"),event.replace("c_timeGame","ClockType()")]:
    root,code=fixture([stmt])
    new,clocks,report=bind_attack_clocks(root,code)
    assert new==code and root.findall(".//Event") and not clocks and "NativePeriodicClock" in report
print("PASS 160 periodic registrations, UTF-16 spans, conditional and duplicate events preserved")

root,code=fixture([event.replace("Periodic(", "Periodic (")])
code=code.replace("return true;", "CheckClock(); return true;")
code+="void CheckClock(){ Wrapper(); } void Wrapper(){ EventTimer (); CheckClock(); }"
assert not bind_attack_clocks(root,code)[1] and root.findall(".//Event")
code=code.replace("EventTimer ();", 'Log("EventTimer ()");')
edited,clocks,_=bind_attack_clocks(root,code)
assert "UMSA_Clock(gt_Clock" in clocks and "TriggerAddEventTimePeriodic" not in edited
assert 'Log("EventTimer ()");' in edited
print("PASS cyclic timer readers, whitespace, and quoted event names through Recovery call edges")

root,code=fixture([event+" TriggerAddEventUnitRegion(TARGET, null, RegionFromId(7), true);"])
node=root.find("Element[@Type='Trigger']")
node.insert(1,ET.Element("Event",Type="FunctionCall",Id="enter"))
ET.SubElement(node,"Event",Type="FunctionCall",Id="leave")
code=code.replace("RegionFromId(7), true);","RegionFromId(7), true); TriggerAddEventUnitRegion(gt_Clock0, null, RegionFromId(7), false);")
edited,clocks,_=bind_attack_clocks(root,code)
assert [n.get("Id") for n in node.findall("Event")]==["enter","leave"]
assert edited.count("TriggerAddEventUnitRegion")==2 and "TriggerAddEventTimePeriodic" not in edited
assert clocks.count("UMSA_Clock(gt_Clock")==1
root,code=fixture([event])
node=root.find("Element[@Type='Trigger']")
node.append(ET.fromstring(ET.tostring(node.find("Event"))))
assert not bind_attack_clocks(root,code)[1] and len(node.findall("Event"))==2
print("PASS independent region listeners preserved, ambiguous periodic references kept native")

root=ET.fromstring("<TriggerData><Root/></TriggerData>")
_,body=fixture(['TARGET=TriggerCreate("TARGET_Func"); '+event])
body+="void Setup(){gt_Clock0_Init();} void Entry(){Setup();}"
for expr in ("Setup();Setup();","if (x) { Setup(); }","Store(Setup); Setup();",""):
    variant=body.replace("Setup();}",expr+"}")
    assert not bind_attack_clocks(root,variant,script_entry="Entry")[1]
assert not bind_attack_clocks(root,body.replace('"gt_Clock0_Func"','"Other"'),script_entry="Entry")[1]
edited,clocks,_=bind_attack_clocks(root,body,script_entry="Entry")
assert "TriggerAddEventTimePeriodic" not in edited and clocks.count("UMSA_Clock(gt_Clock")==1
print("PASS source-only startup, trigger ownership, duplicate and conditional callers")

for period,clock,reason in (("0.0","c_timeGame","zero period"),
                            ("NextPeriod()","c_timeGame","computed period"),
                            ("1.0","ClockType()","dynamic clock type")):
    root,code=fixture([event.replace("15.0",period).replace("c_timeGame",clock)])
    new,clocks,report=bind_attack_clocks(root,code)
    assert new==code and not clocks and reason in report and ", line " in report,report
    assert "NextPeriod()" not in report
print("PASS native clock diagnostics include cause and location without expression contents")


def check_binding_sites():
    from ums_scenario.events import bind_events
    xml=ET.fromstring("<T><Element Type='FunctionCall'><ScriptCode/></Element></T>")
    element=xml.find("Element/ScriptCode")
    text="TriggerAddEventTimer(gt_Expired, gv_wave);"
    element.text="// 🟢 header\n"+text+" // trailing"
    header="""trigger gt_Expired;
bool gt_Expired_Func(bool testConds,bool runActions) {return true;}
void Setup() {
    // 🟢 TriggerAddEventTimer(gt_Expired, gv_wave);
    Log("TriggerAddEventTimer(gt_Expired, gv_wave);");
"""
    multiline="TriggerAddEventTimer (\n gt_Expired,\n gv_wave\n );"
    code=header+multiline+"\n}"
    edited,bindings,report=bind_events(xml,code)
    assert edited==header+"UMSE_1Bind(true);\n}" and "BoundEvent" in report
    assert element.text=="// 🟢 header\nUMSE_1Bind(true); // trailing"
    assert "TriggerAddEventTimer(UMSE_1Proxy,gv_wave);" in bindings
    element.text=text
    for extra in [text, "TriggerAddEventTimer (gt_Expired,gv_wave);"]:
        duplicate=header+multiline+extra+"\n}"
        result=bind_events(xml,duplicate)
        assert result[0]==duplicate and not result[1] and element.text==text
    shadow="void TriggerAddEventTimer(trigger t,timer value){}\n"+code
    assert bind_events(xml,shadow)[0]==shadow and element.text==text
    element.text="// "+text
    assert bind_events(xml,code)[0]==code


check_binding_sites()
print("PASS AST binding spans, Unicode, XML trivia, multiline calls, ambiguity and shadowing")

xml,code=fixture([event+" // preserve this comment;"])
assert "// preserve this comment;" in bind_attack_clocks(xml,code)[0]

period="RandomInt(RandomInt(15, 20), RandomInt(30, 45))"
root,code=fixture([event.replace("15.0",period)])
fn=root.find("Element[@Type='FunctionCall']")
for pid in ("period","clock"):
    ET.SubElement(fn,"Parameter",Type="Param",Id=pid)
edited,clocks,report=bind_attack_clocks(root,code)
assert edited.count(period)==1 and period not in clocks and "computed" in report
assert "TriggerAddEventTimer(gt_Clock0, UMSA_PrepareClock(0, " in edited
assert fn.find("FunctionDef").get("Id")=="00000049" and len(fn.findall("Parameter"))==1
assert root.find("Element[@Type='Param']/ScriptCode").text.strip()==f"UMSA_PrepareClock(0, {period})"
assert "timer[1] uaPendingClock;" in clocks
verify_worker(clocks+edited)
print("PASS computed interval evaluated once at native registration with matching GUI timer event")

elapsed=event.replace("TimePeriodic","TimeElapsed")
root,code=fixture([elapsed])
root.find(".//FunctionDef").set("Id","BF7A3439")
edited,clocks,report=bind_attack_clocks(root,code)
assert "UMSA_Once(gt_Clock0" in clocks and "ElapsedClock" in report,(clocks,report)
assert "TriggerAddEventTimeElapsed" not in edited and not root.findall(".//Event")
verify_worker(edited+clocks)
for bad in [elapsed.replace("15.0","0.0"),elapsed.replace("15.0","Compute()"),elapsed.replace("c_timeGame","ClockType()"),"if(go){"+elapsed+"}"]:
    root,code=fixture([bad])
    root.find(".//FunctionDef").set("Id","BF7A3439")
    assert not bind_attack_clocks(root,code)[1] and root.findall(".//Event")
print("PASS single game-time elapsed listeners have a private non-repeating clock, ambiguous deadlines remain native")

root,code=fixture([elapsed.replace("15.0","Scale(20.0)")])
call=root.find("./Element[@Type='FunctionCall']")
call.find("FunctionDef").set("Id","BF7A3439")
for i in ("1","2"):
    ET.SubElement(call,"Parameter",Type="Param",Id=i)
edited,clocks,report=bind_attack_clocks(root,code)
assert edited.count("Scale(20.0)")==1 and "Scale(" not in clocks
assert "UMSA_RunOnce(gt_Clock0" in clocks and "UMSA_PrepareClock(0, Scale(20.0))" in edited
assert "ElapsedClock" in report and call.find("FunctionDef").get("Id")=="00000049"
verify_worker(clocks+edited)
print("PASS computed game-time deadlines preserve evaluation once in the original registration")

for stmt, uid in [(event,"6D565EB4"),(elapsed,"BF7A3439")]:
    for value in ["15.0","Period()"]:
        root,code=fixture([stmt.replace("15.0",value).replace("c_timeGame","c_timeReal")])
        fn=root.find("./Element[@Type='FunctionCall']")
        fn.find("FunctionDef").set("Id",uid)
        for i in ("1","2"):
            ET.SubElement(fn,"Parameter",Type="Param",Id=i)
        edited,clocks,report=bind_attack_clocks(root,code)
        assert "ClockDomain" in report and ",c_timeReal);" in clocks
        assert "TriggerAddEventTimePeriodic" not in edited and "TriggerAddEventTimeElapsed" not in edited
        if value=="Period()":
            assert edited.count(value)==1 and value not in clocks
        verify_worker(edited+clocks)
print("PASS periodic and one-shot timers retain real time for literal and computed intervals")

# Both sources use scalar positions after an astral comment. The clock
# also exercises the masked block-comment view used by Recovery.
root, source = fixture(["/* \U0001f7e2 timer */ " + event])
changed, clocks, report = bind_attack_clocks(root, source)
assert "/* \U0001f7e2 timer */" in changed
assert "TriggerAddEventTimePeriodic" not in changed
assert "UMSA_Clock(gt_Clock0" in clocks
verify_worker(changed + clocks)

from ums_scenario.events import _binding_sites

prefix = "// \U0001f7e2\n"
timer = "TriggerAddEventTimer(gt_Expired, gv_wave);"
between = " // \U0001f680\n /* \U0001f7e2 */ "
click = "TriggerAddEventDialogControl(gt_Click, 1, gv_ok, c_triggerControlEventTypeClick);"
snippet = prefix + timer + between + click + " // author"
sites = _binding_sites(snippet, True)
assert [snippet[a:b] for a, b, _ in sites] == [timer, click]
assert [key[0] for _, _, key in sites] == ["Timer", "DialogControl"]
print("PASS multiple astral characters, block comments and adjacent event registrations")
