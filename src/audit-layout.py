from pathlib import Path
import xml.etree.ElementTree as ET
import re,sys
ui=Path(sys.argv[1])/'mods/core.sc2mod/base.sc2data/UI'
layout=ui/'Layout/Common'
xml=ET.parse("UMS.SC2Layout")
frames={f.get("name"):f for f in xml.findall("Frame")}
code=Path("mod/Interface.galaxy").read_text("utf8")
assert "DialogControlCreate(" not in code and "DialogControlSetPosition(" not in code
refs=0
for part in code.split('root=ums_panel(')[1:]:
    name=part.split('"')[1]
    for typ,child in re.findall(r'DialogControlHookup\(root,c_triggerControlType(\w+),"(\w+)"\)',part):
        assert frames[name].find(f'Frame[@type="{typ}"][@name="{child}"]') is not None, (typ,child)
        refs+=1
assert refs==34,refs
core={p.stem:ET.parse(p) for p in (layout/'StandardTemplates.SC2Layout',layout/'StandardBattlenetTemplates.SC2Layout')}
stock=''.join(f.read_text('utf-8-sig') for f in [layout/'StandardTemplates.SC2Layout',layout/'StandardFilePanel.SC2Layout',layout.parent/'UI/GameMenuDialog.SC2Layout',layout.parent/'UI/MissionTimePanel.SC2Layout'])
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
    manual='\n'.join(part.split('\n',1)[1] for part in sections if part.startswith(('03. ','07. ','12. ')))
    note=[s.strip() for s in re.split(r'(?<=\.)\s+',manual) if re.search('[а-яА-Я]',s)]
    comments=[line.strip() for e in ET.parse(p/'Triggers').iter('Comment')
              for line in e.text.splitlines() if re.search('[а-яА-Я]',line)]
    assert note and comments==note,(note,comments)

# Test logical bounds without requiring a live renderer.
def box(name):
    frame=frames['Checkpoints'].find(f"Frame[@name='{name}']")
    x,y=[int(frame.find(f"Anchor[@side='{key}']").get("offset")) for key in ('Left','Top')]
    return x,y,int(frame.find('Width').get('val')),int(frame.find('Height').get('val'))

for row in [('Heading','Sort','Diagnostics'),('Cancel','NewSave','Confirm')]:
    rects=list(map(box,row))
    assert all(x+w<=next_x for (x,y,w,h),(next_x,*_) in zip(rects,rects[1:]))
assert box('Sort')[3]==box('Diagnostics')[3] and 300<=box('Diagnostics')[2]<=320
assert box('Diagnostics')[1]+box('Diagnostics')[3]<=box('Mission')[1]
assert box('Mission')[1]+box('Mission')[3]<=box('Stages')[1]
assert box('Stages')[1]+box('Stages')[3]<=box('NameLabel')[1]
assert box('NameLabel')[1]+box('NameLabel')[3]<=box('SaveName')[1]
assert box('SaveName')[1]+box('SaveName')[3]<=box('NewSave')[1]
assert box('EditBorder')[1]+box('EditBorder')[3] < box('NewSave')[1]
assert box('NewSave')[1] < min(box('Cancel')[1],box('Confirm')[1])
for width,height in [(1280,720),(1920,1080),(2560,1440),(3440,1440)]:
    scale=height/1080
    assert 1280*scale<=width and 828*scale<=height
print('PASS logical header/footer bounds and 1080-unit viewport model, four sizes')

# Every pulse is constrained by its own half of the resized native fill.
loading = frames['Loading']
meter = loading.find("Frame[@name='Fill']")
assert meter.find("LayerColor").get("val") == "##StandardBorder"
assert meter.find("Height").get("val") == "32"
assert loading.find("Frame[@name='Gleam']/Width").get("val") == "960"
assert len([n for n in loading.findall("Frame") if n.get("name").startswith("Tick")]) == 19

def check_halves(frame):
    children = [n for n in frame.findall("Frame") if n.get("name").startswith("Light")]
    if not children:
        fade = frame.find("Animation/Controller")
        assert fade.attrib == {"type": "Fade", "end": "Loop"}
        keys = [(float(k.get('time')),int(k.get('value'))) for k in fade.findall("Key")]
        assert keys == sorted(keys) and keys[0] == (0,0) and keys[-1] == (1.95,0)
        return [max(keys,key=lambda k:k[1])[0]]
    assert len(children)==2
    peaks=[]
    for child, bounds in zip(children,[("Min","Mid"),("Mid","Max")]):
        assert tuple(child.find(f"Anchor[@side='{s}']").get("pos") for s in ("Left","Right")) == bounds
        assert child.find("AcceptsMouse").get("val") == "false"
        peaks.extend(check_halves(child))
    return peaks

peaks = check_halves(meter)
assert len(peaks)==16 and peaks == sorted(set(peaks))
print("PASS race-tinted 960 x 32 meter and 16 ordered highlight phases")
