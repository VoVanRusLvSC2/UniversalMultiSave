"""One wizard tree per map. Compare the standalone XML path, including comments."""
from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from ums_scenario.installation import add_start


def prepare(folder, document, memory):
    folder.mkdir()
    for name in ("MapInfo", "DocumentInfo", "ComponentList.SC2Components"):
        (folder/name).write_text("<Doc/>",encoding="utf-8")
    (folder/"MapScript.galaxy").write_text("void InitMap () {}",encoding="utf-8")
    xml = folder/"Triggers"
    if document:
        xml.write_bytes(document)
    value = add_start(folder,"QA","Test & 3",in_memory=memory)
    if not memory:
        assert value is None
        parser = ET.XMLParser(target=ET.TreeBuilder(insert_comments=True))
        value = ET.parse(xml,parser=parser).getroot()
    elif document and b"<Root" in document:
        assert xml.read_bytes()==document
        assert b"<!--keep-->" in ET.tostring(value)
    return ET.tostring(value), (folder/"MapScript.galaxy").read_bytes()


for sample in (None, b"<TriggerData/>", b"<TriggerData><!--empty--></TriggerData>",
               b"<TriggerData><!--keep--><Root/><Element Id='12345678'/></TriggerData>"):
    with TemporaryDirectory() as work:
        root = Path(work)
        assert prepare(root/"legacy",sample,False)==prepare(root/"wizard",sample,True)
print("PASS wizard and standalone XML, script-only input, empty trees and comments")

from ums_scenario.frontend.recovery_ast import entry_span
from ums_scenario.analysis.call_graph import functions

for source in (
    '// 🚀\nvoid InitMap(){if(true){ F("}"); }} // }',
    'void InitMap(){string s="🚀";} /* } */',
    'void InitMap();\nvoid InitMap () { }',
    'void Other(){}\nvoid InitMap(){/* } */}\nvoid After(){}',
):
    init, = [f for f in functions(source) if f.name=="InitMap"]
    assert entry_span(source)==(init.start, init.body_start, init.body_end),source
for source in ('void Other(){}','void InitMap(){} void InitMap(){}','void InitMap(){'):
    assert entry_span(source) is None
print("PASS single initializer ranges, prototypes, comments, Unicode and conservative fallback")
