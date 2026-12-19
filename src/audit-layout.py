from pathlib import Path
import xml.etree.ElementTree as ET
import re,sys
ui=Path(sys.argv[1])/'mods/core.sc2mod/base.sc2data/UI'
layout=ui/'Layout/Common'
xml=ET.parse("UMS.SC2Layout")
frames={f.get("name"):f for f in xml.findall("Frame")}
code=Path("Interface.galaxy").read_text("utf8")
assert "DialogControlCreate(" not in code and "DialogControlSetPosition(" not in code
refs=0
for part in code.split('root=ums_panel(')[1:]:
    name=part.split('"')[1]
    for typ,child in re.findall(r'DialogControlHookup\(root,c_triggerControlType(\w+),"(\w+)"\)',part):
        assert frames[name].find(f'Frame[@type="{typ}"][@name="{child}"]') is not None, (typ,child)
        refs+=1
assert refs==30,refs
core={p.stem:ET.parse(p) for p in (layout/'StandardTemplates.SC2Layout',layout/'StandardBattlenetTemplates.SC2Layout')}
stock=''.join(f.read_text('utf-8-sig') for f in [layout/'StandardTemplates.SC2Layout',layout/'StandardFilePanel.SC2Layout',layout.parent/'UI/GameMenuDialog.SC2Layout'])
for e in xml.iter():
    if e.get('template') or e.get('val','').startswith('$root/'):
        f,n=(e.get('template') or e.get('val')[6:]).split('/')
        assert core[f].find(f"Frame[@name='{n}']") is not None,n
    if e.get('val','').startswith(('@UI/','@@','##')):
        assert e.get('val') in stock,e.attrib
print('Core template references, textures and',refs,'hookups verified')
for path in ('UniversalMultiSave.SC2Mod',):
    p=Path(path)
    d=p/'Base.SC2Data/UI/Layout'
    assert (d/'UMS.SC2Layout').read_bytes()==Path('UMS.SC2Layout').read_bytes()
    assert (d/'DescIndex.version').stat().st_size==44
    assert ET.parse(d/'DescIndex.SC2Layout').find('Include[@path="UI/Layout/UMS.SC2Layout"]') is not None
    strings=(p/'enUS.SC2Data/LocalizedData/TriggerStrings.txt').read_text('utf8')
    assert not re.search('[а-яА-Я]',strings)
    # Check installation, multiplayer and test notes against the editor manual.
    sections=Path('README.md').read_text('utf8').split('\n## ')
    manual='\n'.join(part.split('\n',1)[1] for part in sections if part.startswith(('03. ','07. ','11. ')))
    note=[s.strip() for s in re.split(r'(?<=\.)\s+',manual) if re.search('[а-яА-Я]',s)]
    comments=[line.strip() for e in ET.parse(p/'Triggers').iter('Comment')
              for line in e.text.splitlines() if re.search('[а-яА-Я]',line)]
    assert note and comments==note,(note,comments)



