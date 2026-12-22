"""F10 save browser. Use Core's race-dependent art with UMS bank rows."""
import xml.etree.ElementTree as ET
from pathlib import Path
E=ET.SubElement
root=ET.Element("Desc")
def prop(p,k,v): E(p,k,val=str(v))
def frame(p,typ,name,box=None,template=None):
    f=E(p,"Frame",type=typ,name=name)
    if template:f.set('template','StandardTemplates/'+template)
    if box is None:E(f,"Anchor",relative="$parent")
    else:
        x,y,w,h=box
        for side,offset in [('Left',x),('Top',y)]:E(f,"Anchor",side=side,relative="$parent",pos="Min",offset=str(offset))
        prop(f,"Width",w);prop(f,"Height",h)
    if typ in ('Label','Image'):prop(f,'AcceptsMouse','false')
    return f
def label(name,box,text='',style='@@FilePanelDetailsValue'):
    f=frame(p,'Label',name,box)
    prop(f,'Style',style)
    if text:prop(f,'Text',text)
def button(name,x,y,text,side):
    f=frame(p,'Button',name,(x,y,357 if name=='Confirm' else 400,140),'StandardLargePanel'+side+'ButtonTemplate')
    prop(f,'RenderPriority',530)
    prop(f,'Text',text)
# Use the same race-specific panel art in compact positions without the footer trim.
def compact(name,box,text):
    f=frame(p,'Button',name,box,'StandardLargePanelMiddleButtonTemplate')
    prop(f,'Text',text)
    prop(E(f,'Frame',type='Image',name='BackgroundImage'),'Visible','false')
    for child,kind,pad in [('NormalImage','Image',0),('HoverImage','Image',0),
                           ('HitTestFrame','Frame',10),('ButtonLabel','Label',16)]:
        sub=E(f,'Frame',type=kind,name=child)
        for side,offset in [('Left',pad),('Right',-pad),('Top',0 if kind=='Image' else 11)]:
            E(sub,'Anchor',side=side,relative='$parent',pos='Max' if side=='Right' else 'Min',offset=str(offset))
        prop(sub,'Height',box[3] if kind=='Image' else box[3]-22)
    return f
def art(name,box,texture):
    f=frame(p,'Image',name,box)
    prop(f,'Texture','@@UI/'+texture)
    return f
def solid(name,box,color):
    f=frame(p,'Image',name,box)
    prop(f,'Texture','Assets/Textures/White.dds')
    prop(f,'Color',color)
    return f
# A separate label keeps SC2's native clock from overwriting restored time.
panel=E(root,'Frame',type='MissionTimePanel',name='GameUI/UIContainer/ConsoleUIContainer/MissionTimePanel',file='GameUI')
clock=frame(panel,'Label','UMSTime',(15,7,118,33))
prop(clock,'Style','@@@MissionTimePanel')
prop(clock,'Visible','false')
prop(clock,'RenderPriority',550)
p=frame(root,'Frame','Dimmer')
solid('Curtain',None,'0,0,0')
# Core GameMenuDialogSavePanelTemplate uses this same large panel and bottom controls.
p=frame(root,'Frame','Checkpoints',template='StandardLargePanelTemplate')
frame(p,'Image','FileBorder',(77,99,1126,579),'StandardOuterBorderTemplate')
art('FileTop',(812,99,390,55),'FilePanelTop')
bar=art('TitleBorder',(86,111,265,78),'HelpMenuDialogTitleBorder')
prop(bar,'TextureType','HorizontalBorder')
prop(bar,'LayerColor','##StandardBorder')
label('Heading',(86,111,265,78),'Checkpoints','@@HelpMenuDialogTitle')
label('Mission',(106,195,645,45),'','@@FilePanelDetailsName')
sort=compact('Sort',(351,112,167,75),'Sort')
lst=frame(p,'ListBox','Stages',(97,244,664,300),'StandardListBoxTemplate')
prop(lst,'ItemHeight',40)
prop(lst,'Style','@@FilePanelFileListItemName')
label('NameLabel',(104,550,647,32),'New save name    /    1–32 characters','@@FilePanelDetailsHeading')
border=art('EditBorder',(92,582,674,68),'FilePanelEditBoxBorder')
prop(border,'TextureType','EndCap')
edit=frame(p,'EditBox','SaveName',(114,598,626,36),'StandardEditBoxTemplate')
prop(edit,'Image','BorderImage')
E(edit,'Insets',top='0',left='0',bottom='0',right='0')
prop(E(edit,'Frame',type='Image',name='BorderImage'),'Visible','false')
prop(edit,'Style','GlueEditBox')
prop(edit,'MaxCharacters',32)
# StandardFilePanel/FilePanelBaseTemplate normally gets metadata from a SaveFilePanel.
# UMS reads the compatibility version and duration from the selected bank instead.
art('DetailsContainerBorderImage',(774,144,412,514),'FilePanelDetailsBorder')
label('DetailsContainerTitleLabel',(812,177,338,44),'@UI/FilePanelDetailsContainerTitle','@@FilePanelDetailsTitle')
label('Stage',(818,231,316,34),'','@@FilePanelDetailsHeading')
label('StageTitle',(818,267,316,55),'','@@FilePanelDetailsName')
label('Description',(818,322,320,78))
label('VersionHeadingLabel',(818,400,170,36),'@UI/FilePanelDetailsContainerVersion','@@FilePanelDetailsHeading')
label('VersionLabel',(997,400,140,36))
label('DetailsText',(818,436,324,114))
clear=compact('ClearBank',(812,548,328,74),'Clear bank')
save=frame(p,'Button','NewSave',(430,666,466,148),'StandardLargePanelMiddleButtonTemplate')
prop(save,'RenderPriority',565)
prop(save,'Text','Save game')
diag=compact('Diagnostics',(518,112,300,75),'Restore report')
button('Cancel',28,678,'@UI/GameMenuCancel_Control','Left')
leave=compact('Leave',(872,101,255,64),'Exit mission')
prop(leave,'RenderPriority',566)
button('Confirm',896,678,'@UI/GameMenuLoad_Control','Right')
p=frame(root,'Frame','Vote',template='StandardMediumPanelTemplate')
label('Heading',(92,94,712,55),'Team decision','@@HelpMenuDialogTitle')
solid('VoteRule',(104,157,688,2),'50,116,112')
label('Question',(108,173,680,106),'','@@FilePanelDetailsName')
label('VoteHint',(108,282,680,50))
label('Count',(108,335,680,48),'','@@FilePanelDetailsHeading')
button('Accept',36,390,'Accept','Left')
button('Reject',460,390,'Decline','Right')
p=frame(root,'Frame','Loading')
# A dim race-specific field, luminous rails and registration marks frame the live meter.
prop(solid('Well',(25,7,1070,290),'4,13,22'),'Alpha',248)
# Layered strips avoid stretching the file browser's corner ornament.
for i in range(12):
    band=solid('Glass'+str(i),(28,10+23*i,1064,23),'255,255,255')
    prop(band,'LayerColor','##StandardBorder')
    prop(band,'Alpha',int(4+22*((i-5)/6)**2))
for x in [57,746]:
    for y in [27,267]:
        prop(solid(f'Rail{x}_{y}',(x,y,316,2),'255,255,255'),'LayerColor','##StandardBorder')
for i in range(9):
    for x in [62+12*i,1049-12*i]:
        mark=solid(f'Mark{x}',(x,57,6,12),'255,255,255')
        prop(mark,'LayerColor','##StandardBorder')
        # Paired running lights continue while the simulation is held.
        a=E(mark,'Animation',name='Activity')
        E(a,'Event',event='OnShown',action='Reset')
        E(a,'Event',event='OnShown',action='Play')
        c=E(a,'Controller',type='Fade',end='Loop')
        for t,value in [(0,48),(0.06+i*.065,48),(.26+i*.065,248),(.60+i*.065,48),(1.3,48)]:
            E(c,'Key',type='Curve',time=str(round(t,3)),value=str(value))


frame(p,'Image','PanelEdge',(22,4,1076,296),'StandardOuterBorderTemplate')
label('Heading',(198,31,724,60),'Restoring mission','@@HelpMenuDialogTitle')
label('Status',(80,103,774,48),'','@@FilePanelDetailsName')
label('Percent',(865,100,175,54),'','@@HelpMenuDialogTitle')
frame(p,'Image','ProgressBorder',(60,147,1000,72),'StandardOuterBorderTemplate')
prop(solid('Rail',(76,163,968,40),'255,255,255'),'LayerColor','##StandardBorder')
solid('Track',(78,165,964,36),'8,17,26')
fill=solid('Fill',(80,167,1,32),'255,255,255')
prop(fill,'LayerColor','##StandardBorder')
# Relative halves follow Fill even at 1%. A low-contrast wave runs inside
# the filled area without changing the race palette or the measured width.
def shimmer(parent,first,count):
    half=count//2
    for start,left,right in [(first,'Min','Mid'),(first+half,'Mid','Max')]:
        leaf=half==1
        part=E(parent,'Frame',type='Image' if leaf else 'Frame',name=f'Light{start}_{half}')
        for side,pos in [('Left',left),('Right',right),('Top','Min'),('Bottom','Max')]:
            E(part,'Anchor',side=side,relative='$parent',pos=pos,offset='0')
        prop(part,'AcceptsMouse','false')
        if not leaf:
            shimmer(part,start,half)
            continue
        prop(part,'Texture','Assets/Textures/White.dds')
        prop(part,'Alpha',0)
        anim=E(part,'Animation',name='Sweep')
        for action in ('Reset','Play'):
            E(anim,'Event',event='OnShown',action=action)
        controller=E(anim,'Controller',type='Fade',end='Loop')
        t=.04+start*.065
        for time,value in [(0,0),(t,0),(t+.14,22),(t+.23,62),(t+.35,26),(t+.54,0),(1.95,0)]:
            E(controller,'Key',type='Curve',time=str(round(time,3)),value=str(value))
shimmer(fill,0,16)
# Soft luminous ribbon, clipped to the actual fill, retaining the race tint.
for i,(height,peak) in enumerate([(26,17),(18,24),(10,32),(4,52),(2,75)]):
    halo=E(fill,'Frame',type='Image',name=f'Halo{i}')
    for side,pos in [('Left','Min'),('Right','Max'),('Top','Mid')]:
        E(halo,'Anchor',side=side,relative='$parent',pos=pos,offset=str(-height//2 if side=='Top' else 0))
    prop(halo,'Height',height)
    prop(halo,'Texture','Assets/Textures/White.dds')
    prop(halo,'Alpha',0)
    prop(halo,'AcceptsMouse','false')
    anim=E(halo,'Animation',name='Breathe')
    for action in ('Reset','Play'):
        E(anim,'Event',event='OnShown',action=action)
    controller=E(anim,'Controller',type='Fade',end='Loop')
    for t,a in [(0,peak//5),(.48,peak//2),(.92,peak),(1.48,peak//2),(1.95,peak//5)]:
        E(controller,'Key',type='Curve',time=str(t),value=str(a))
prop(solid('Gleam',(80,167,960,5),'255,255,255'),'Alpha',48)
prop(solid('Shadow',(80,191,960,8),'0,0,0'),'Alpha',66)
for i in range(1,20):
    prop(solid('Tick'+str(i),(79+48*i,167,2,32),'0,0,0'),'Alpha',152)
for i in range(5):
    label('Scale'+str(i),(77+232*i,218,72,32),str(i*25),'@@FilePanelDetailsHeading')
p=frame(root,'Frame','Report',template='StandardLargePanelTemplate')
solid('ReportWell',(83,100,1114,575),'3,13,19')
frame(p,'Image','ReportBorder',(80,96,1120,586),'StandardOuterBorderTemplate')
label('ReportTitle',(126,105,460,60),'RESTORE REPORT','@@HelpMenuDialogTitle')
label('ReportHint',(607,106,540,58),'For bug reports only. No changes to the game.','@@FilePanelDetailsHeading')
for i,caption in enumerate(['World','Scenario','Log','Verify']):
    compact('Tab'+caption,(112+i*265,162,260,70),caption)
label('ReportBody',(140,239,998,304),'','@@FilePanelDetailsValue')
label('ReportTotals',(140,548,998,114),'','@@FilePanelDetailsHeading')
button('ReportMore',34,676,'Details','Left')
button('ReportClose',646,676,'Close','Right')
from ui_strings import key
for item in root.iter("Text"):
    value=item.get("val","")
    if value and not value.startswith("@") and not value.isdigit():
        item.set("val","@"+key(value))
ET.indent(root,space='    ')
ET.ElementTree(root).write('UMS.SC2Layout',encoding='utf-8',xml_declaration=True)
for path in ('UniversalMultiSave.SC2Mod',):
    (Path(path)/'Base.SC2Data/UI/Layout/UMS.SC2Layout').write_bytes(Path('UMS.SC2Layout').read_bytes())

