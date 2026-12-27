"""Origin proofs must include every writer, including addressable parent records."""
from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate

code="""
struct Slot { region area; };
Slot[2] gv_slots;
void Apply(region r){ gv_slots[0].area=r; }
void Pass(region r){Apply(r);}
void InitMap(){
 Pass(RegionFromId(7));
 Apply(null);
 gv_slots[1].area=RegionFromName("A");
 RegionSetCenter(gv_slots[1].area,Point(1.0,2.0));
}
"""

with TemporaryDirectory() as tmp:
    path=Path(tmp)
    (path/"Regions").write_text('<Regions><region id="1"><name value="A"/></region><region id="7"/></Regions>')
    def discover(text,extra=None):
        return scan_scripts(ET.fromstring("<TriggerData/>"),text,extra or {},path)
    linked=code.replace("Slot[2] gv_slots;", "Slot[2] gv_slots; region gv_current;").replace(
        " Pass(RegionFromId(7));"," gv_current=RegionFromId(7); Apply(gv_current);")
    linked=linked.replace("void Pass(region r){Apply(r);}","")
    linked+="void Read(region x){RegionGetCenter(x);} void Visit(){Read(gv_current);}"
    fields={"gv_current","gv_slots[].area"}
    stock=linked.replace("RegionGetCenter(x);","libNtve_gf_WidthOfRegion(x);")
    assert fields<=discover(stock).placed_origins
    assert fields.isdisjoint(discover(stock.replace("WidthOfRegion(x)","WidthOfRegion(x,x)")).placed_origins)
    override={"Side.galaxy":"fixed libNtve_gf_WidthOfRegion(region r){Store(r);return 1.0;}"}
    assert fields.isdisjoint(discover(stock,override).placed_origins)
    linked_state=discover(linked)
    assert fields<=linked_state.placed_origins,linked_state.placed_origins
    output,report=generate(linked,[],[],expanded=True,scripts=linked_state)
    for name in ("gv_current","gv_slots[i0].area"):
        assert "Supported\tregion\t"+name+"\tManifest-only" in report
        assert "UMSF47_RegionKey("+name+")!=UMS_LoadInt(k)" in output
    for bad in (
        linked+"void Change(){gv_slots[1]=Other();}",
        linked+"void Change(){gv_current=Other();}",
        linked+"void Change(){Apply(RegionFromId(9));}",
        linked+'void F(){Register("Apply");}',
        linked.replace("RegionGetCenter(x);","Other(x);"),
        linked.replace("RegionGetCenter(x);","RegionAddRegion(x,gv_current);"),
        linked.replace("RegionGetCenter(x);","x=Other();"),
        linked+"point RegionGetCenter(region x){return null;}",
    ):
        assert fields.isdisjoint(discover(bad).placed_origins),bad
    for name in ("gv_slots","gv_current","Apply","Read"):
        assert fields.isdisjoint(discover(linked,{"Side.galaxy":f"void Side(){{Alter({name});}}"}).placed_origins)
    # A callback borrows the handle through a published argument slot.
    # Clearing the original array entry must not erase the worker's input.
    handoff = """
struct Wave { region area; };
Wave[3] gv_waves;
region gv_arg;
void Start(region src){gv_arg=src;}
void Apply(int i){
    gv_waves[i].area=RegionFromId(7);
    Start(gv_waves[i].area);
    gv_waves[i].area=null;
}
bool Run(bool check,bool execute) {
    region selected=gv_arg;
    unitgroup items;
    items=UnitGroup(null,2,selected,filter,0);
    Wait(0.5,c_timeGame);
    Consume(items);
    return true;
}
"""
    family = {"gv_waves[].area","gv_arg"}
    assert family <= discover(handoff).placed_origins
    assert family <= discover(handoff.replace("    items=", "    if(selected==null){return false;}\n    items=")).placed_origins
    for extra in ("selected=RegionFromId(1);", "Store(selected);", "RegionAddRegion(selected,gv_arg);",
                  "RegionSetCenter(selected,Point(1,1));", "gv_arg=Make();"):
        altered = handoff.replace("Consume(items);", extra)
        assert not family.intersection(discover(altered).placed_origins),extra
    assert not family.intersection(discover(handoff,{"dep":"void Side(){gv_arg=null;}"}).placed_origins)
    assert not family.intersection(discover(handoff.replace("    Start(gv_waves", "    Start(RegionFromId(81)); Start(gv_waves")).placed_origins)
    state=discover(code)
    key="gv_slots[].area"
    assert key in state.placed_origins,state.placed_origins
    output,report=generate(code,[],[],expanded=True,scripts=state)
    assert "Supported\tregion\tgv_slots[i0].area" in report,report
    for token in ["UMS_LoadInt(k)>0 && UMS47_regionValid(k)",
                  "UMSF47_RegionKey(gv_slots[i0].area)==0",
                  "UMSF47_RegionKey(gv_slots[i0].area)!=UMS_LoadInt(k)"]:
        assert token in output,token
    missing=discover(code.replace('"A"', '"Absent"'))
    assert key not in missing.placed_origins
    from ums_scenario.compiler.regions import region_diagnostics
    from ums_scenario.frontend.recovery_ast import index
    expr=code.replace('"A"', '(("Absent"))')
    note=region_diagnostics("map.galaxy",expr,index(expr),state.region_ids,state.region_names)
    assert note.count("RegionLookupUnproven")==1 and "Absent" in note and "InitMap" in note,note
    dynamic=discover(code.replace('"A"','ChooseLabel()'))
    assert key in dynamic.placed_origins and any("RegionNameComputed" in w for w in dynamic.warnings)
    dynamic_code,_=generate(code.replace('"A"','ChooseLabel()'),[],[],expanded=True,scripts=dynamic)
    assert "UMSF47_RegionKey(gv_slots[i0].area)!=UMS_LoadInt(k)" in dynamic_code
    shadow=discover(code,{"Side.galaxy":"region RegionFromName(string name){return null;}"})
    assert key not in shadow.placed_origins
    for bad in [
        code.replace("(7)", "(9)"),
        code.replace("(7)", "(GetId())"),
        code.replace("Apply(r);","r=MakeArea();Apply(r);"),
        code.replace("Apply(r);","(r)=MakeArea();Apply(r);"),
        code+"void F(){Pass(RegionCircle(Point(0,0),1));}",
        code+"void F(){gv_slots[0]=Other();}",
        code+"void F(){Swap(gv_slots);}",
        code+"void F(){gv_slots[0].area=Other();}",
        code+'void F(){Register("Apply");}',
        code+"region RegionFromId(int i){return null;}",
        code+"void F(){Pass(Other());}",
    ]:
        assert key not in discover(bad).placed_origins,bad
    assert key not in discover(code,{"Side.galaxy":"void F(){Apply(Make());}"}).placed_origins
    assert key not in discover(code,{"Side.galaxy":"void F(){gv_slots[0].area=Make();}"}).placed_origins
    (path/"Regions").write_text('<Regions><region id="1"><name value="A"/></region><region id="7"><name value="a"/></region></Regions>')
    duplicate=discover(code)
    assert key not in duplicate.placed_origins
print("PASS placed region paths through helpers, explicit null, aliases, parent replacement and include boundaries")
