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
