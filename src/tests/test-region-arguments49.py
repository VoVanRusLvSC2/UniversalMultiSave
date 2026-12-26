"""Asynchronous parameters retain the identity of their startup region."""
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.region_arguments import verify_arguments

sample="""
struct Slot { region first; region second; };
Slot gv_slot;
region gv_alias;
void Hold(region r){ gv_alias=r; }
void Setup(){
    gv_slot.first=RegionCircle(Point(-1.0,2.0),5.0);
    gv_slot.second=RegionCircle(Point(2.0,2.0),5.0);
}
void Read(){
    region r=gv_alias;
    RegionGetCenter(r);
    RegionRandomPoint(r);
}
void InitMap(){Setup();Hold(gv_slot.first);Hold(gv_slot.second);}
"""


def build(s,extra=None):
    state=scan_scripts(ET.fromstring("<TriggerData/>"),s,extra or {})
    return generate(s,[],[],expanded=True,scripts=state)


code,report=build(sample)
assert "RegionArgument49\tregion\tgv_alias\tHold\t2147483647\t2147483646" in report,report
for suffix in ("void Drop(){gv_alias=null;}", "void Add(){Hold(RegionEntireMap());}",
               "void Escape(){Store(gv_alias);}", 'string gv_callback="Hold";',
               "void Mutate(){RegionAddRegion(gv_alias,gv_slot.first);}"):
    assert "RegionArgument49" not in build(sample+suffix)[1]
assert "RegionArgument49" not in build(sample.replace("RegionGetCenter(r)","Store(r)"))[1]
assert "RegionArgument49" not in build(sample,{"Helpers":"void More(){Hold(null);}"})[1]


def verify(body, rows):
    stream=list(tokens(body))
    verify_arguments(stream,pairs(stream),rows.splitlines())


verify(code,report)
for before,after in [("gv_alias=null;", "gv_alias=gv_slot.first;"),
                     ("Unknown region argument","Other"),("Invalid region argument","Other")]:
    try:
        verify(code.replace(before,after),report)
    except ValueError:
        continue
    raise AssertionError(before)
print("PASS region forwarding, two startup targets, aliases, helper escapes and phase corruption")
