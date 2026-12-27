"""No false null proof for opaque aliases, shadows or later writes."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate
from ums_scenario.verification.null_handles import verify_null_handles
from ums_scenario.parser.lexer import tokens, pairs

source = """
sound[4] gv_s;
region gv_r;
void Stop(int i){
    SoundStop(gv_s[i],true);
    RegionSetCenter(gv_r,null);
}
"""
code,report = generate(source,[],[],expanded=True)
assert report.count("AST invariant null.") == 2, report
assert not index(code)["errors"]
for extra in ("gv_s[0]=SoundLastPlayed();","Other(gv_s);","Other(gv_s[0]);",
              "gv_s[0]=null;","Other(gv_s[i]);"):
    facts=index(source.replace("SoundStop(",extra+"SoundStop("))
    assert facts["emptyHandles"]==[["gv_r","region"]],extra
assert not index(source+"void SoundStop(sound s,bool b){} void RegionSetCenter(region r,point p){}")["emptyHandles"]
assert not index("sound gv_s=SoundLastPlayed();")["emptyHandles"]


def check(text):
    stream=list(tokens(text))
    verify_null_handles(stream,pairs(stream),report.splitlines())


check(code)
for old in ("UMS_SaveInt(k,1);","Invalid empty handle","gv_s[i0]=null;","IntToString(i0)"):
    try:
        check(code.replace(old,"Changed",1))
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS null sound and region fields, packed preflight, reset and guard mutation")

import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
deps={"helpers":"void Play(){gv_s[1]=SoundLastPlayed();}"}
state=scan_scripts(ET.fromstring("<TriggerData/>"),source,deps)
_,linked=generate(source,[],[],expanded=True,scripts=state)
assert "Supported\tsound\tgv_s[i0]\tAST invariant null" not in linked
print("PASS included sound writer invalidates the proof without timer or dialog constructors")

# Require every reference to the exact leaf to be a null reset, and
# invalidate that result on an escape of any ancestor, in any file.
members = """
struct Leaf { region[4] zones; sound sample; int other; };
struct Branch { Leaf[2] entries; };
Branch[3] gv_tree;
void Clear(int row,int col,int slot) {
    gv_tree[row].entries[col].zones[slot]=null;
    gv_tree[row].entries[col].sample=null;
    gv_tree[row].entries[col].other=3;
}
"""
names={"gv_tree[].entries[].zones[]":"region","gv_tree[].entries[].sample":"sound"}
assert dict(index(members)["resetOnlyMembers"])==names
code,report=generate(members,[],[],expanded=True)
assert report.count("AST invariant null.")==2,report
check(code)
for unsafe in ("Pass(gv_tree);", "Pass(gv_tree[0]);", "Copy(gv_tree[0].entries);",
               "Swap(gv_tree[0].entries[1]);", "gv_tree[0]=gv_tree[1];"):
    assert not index(members+"void Mutate(){"+unsafe+"}")["resetOnlyMembers"], unsafe
for unsafe in ("Pass(gv_tree[0].entries[0].zones);", "gv_tree[0].entries[0].zones[0]=RegionFromId(1);"):
    assert index(members+"void Mutate(){"+unsafe+"}")["resetOnlyMembers"]==[["gv_tree[].entries[].sample","sound"]]
external="void Other(){Pass(gv_tree[1]);}"
state=scan_scripts(ET.fromstring("<TriggerData/>"),members,{"helpers":external})
assert "AST invariant null." not in generate(members,[],[],expanded=True,scripts=state)[1]
for extra in ({}, {"also":external}):
    state=scan_scripts(ET.fromstring("<TriggerData/>"),"",{"helpers":members,**extra})
    assert state.reset_members==({} if extra else names)
print("PASS nested reset-only handles, multidimensional marker keys and ancestor escapes")
