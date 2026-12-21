"""Generate the four editable 0.39 labs from the shipped demo components."""
from pathlib import Path
import argparse
import shutil
import xml.etree.ElementTree as ET
import scenario_bind as bind

SCENARIO = (Path(__file__).with_name("labs") / "Scenario.galaxy").read_text("utf8")
HELPERS = (Path(__file__).with_name("labs") / "Helpers.galaxy").read_text("utf8")
BODY = (Path(__file__).with_name("labs") / "Body.galaxy").read_text("utf8")
INSTALL = (Path(__file__).with_name("labs") / "Install.galaxy").read_text("utf8")

COMBAT = (Path(__file__).with_name("labs") / "Combat.galaxy").read_text("utf8")

def make(root,kind):
    """Emit the same lab code in GUI and runtime sources, with distinct bank names."""
    name='UMS_'+kind+'Lab'
    title='UMS '+kind+' Lab'
    out=root/(name+'.SC2Map')
    shutil.copytree(Path(__file__).with_name('UniversalMultiSave_Test.SC2Map'),out)
    lab=COMBAT
    def template(name):
        return (Path(__file__).with_name("labs")/(name+".galaxy")).read_text("utf8")
    if kind=="Stress":
        worker,n,fields=bind.wait_worker("gt_Stress",template("Worker"),1)
        runtime=bind.frame_io({1:("gt_Stress",worker,n,fields)},0)
        lab=template(kind).replace("@runtime",runtime)
    if kind=="Cinematic":
        lab=bind.film_source(False)+"\n"+template(kind)
    if kind=='Scenario':
        body,sites=bind.flatten_calls(BODY,bind.helper_graph(HELPERS))
        worker,n,fields=bind.wait_worker('gt_Lab',body,1)
        assert len(sites)==2 and n==2
        lab=SCENARIO+bind.frame_io({1:('gt_Lab',worker,n,fields)},0)+INSTALL
        layout=out/'Base.SC2Data/UI/Layout'
        layout.mkdir(parents=True,exist_ok=True)
        (layout/'DescIndex.SC2Layout').write_text('<Desc><Include path="UI/Layout/Lab.SC2Layout"/></Desc>')
        (layout/'Lab.SC2Layout').write_text('<Desc><Frame type="Button" name="Choose" template="StandardTemplates/StandardButtonTemplate"/></Desc>')
        manifest=out/'ComponentList.SC2Components'
        manifest.write_text(manifest.read_text().replace('</Components>','    <DataComponent Type="uiui">UI/Layout/DescIndex.SC2Layout</DataComponent>\n</Components>'))
    for p in (out/'Triggers',out/'MapScript.galaxy',out/'BankList.xml'):
        data=p.read_text('utf-8-sig').replace('UMS_Demo',name).replace('UMS testing grounds',title)
        for a,b in zip(bind.bank_names('UMS_Demo'),bind.bank_names(name)): data=data.replace(a,b)
        data=data.replace('DemoArmy(true); DemoScenario();','DemoArmy(true); DemoScenario(); LabInit();')
        if p.name=='Triggers':
            xml=ET.fromstring(data)
            custom=xml.find("Element[@Type='CustomScript']/ScriptCode")
            custom.text=bind.block(__import__('textwrap').dedent(custom.text).strip()+'\n'+lab)
            ET.ElementTree(xml).write(p,encoding='utf-8',xml_declaration=True)
        else: p.write_text(data.replace('bool DemoStartTrigger(',lab+'\nbool DemoStartTrigger('),'utf8')
    for p in out.glob('*.SC2Data/LocalizedData/GameStrings.txt'):
        p.write_text('DocInfo/Name='+title+'\nDocInfo/DescShort=UMS 0.39 checkpoint lab\n','utf8')

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out',type=Path)
    folder=parser.parse_args().out
    for kind in ('Scenario','Combat','Cinematic','Stress'): make(folder,kind)
