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
    f=frame(p,'Button',name,(x,y,400,140),'StandardLargePanel'+side+'ButtonTemplate')
    prop(f,'RenderPriority',530)
    prop(f,'Text',text)
def art(name,box,texture):
    f=frame(p,'Image',name,box)
    prop(f,'Texture','@@UI/'+texture)
    return f
def solid(name,box,color):
    f=frame(p,'Image',name,box)
    prop(f,'Texture','Assets/Textures/White.dds')
    prop(f,'Color',color)
    return f
p=frame(root,'Frame','Dimmer')
solid('Curtain',None,'0,0,0')
# Core GameMenuDialogSavePanelTemplate uses this same large panel and bottom controls.
p=frame(root,'Frame','Checkpoints',template='StandardLargePanelTemplate')
frame(p,'Image','FileBorder',(77,99,1126,579),'StandardOuterBorderTemplate')
art('FileTop',(812,99,390,55),'FilePanelTop')
bar=art('TitleBorder',(86,111,265,78),'HelpMenuDialogTitleBorder')
prop(bar,'TextureType','HorizontalBorder')
prop(bar,'LayerColor','##StandardBorder')
label('Heading',(86,111,265,78),'@UI/FilePanelLoadGame','@@HelpMenuDialogTitle')
label('Mission',(106,195,645,45),'','@@FilePanelDetailsName')
sort=frame(p,'Button','Sort',(351,112,167,75),'StandardButtonTemplate')
prop(sort,'Text','Sort')
lst=frame(p,'ListBox','Stages',(97,244,664,292),'StandardListBoxTemplate')
prop(lst,'ItemHeight',40)
prop(lst,'Style','@@FilePanelFileListItemName')
label('NameLabel',(104,539,647,36),'Save name  (1-32)','@@FilePanelDetailsHeading')
border=art('EditBorder',(88,567,682,100),'FilePanelEditBoxBorder')
prop(border,'TextureType','EndCap')
edit=frame(p,'EditBox','SaveName',(118,597,622,40),'StandardEditBoxTemplate')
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
label('Description',(818,328,320,94))
label('VersionHeadingLabel',(818,426,170,36),'@UI/FilePanelDetailsContainerVersion','@@FilePanelDetailsHeading')
label('VersionLabel',(997,426,140,36))
label('DetailsText',(818,468,324,114))
clear=frame(p,'Button','ClearBank',(824,583,300,68),'StandardButtonTemplate')
prop(clear,'Text','Clear bank')
save=frame(p,'Button','NewSave' ,(438,674,404,94),'StandardButtonTemplate')
prop(save,'RenderPriority',565)
prop(save,'Text','Save checkpoint')
diag=frame(p,'Button','Diagnostics',(518,112,300,75),'StandardButtonTemplate')
prop(diag,'Text','Restore report')
button('Cancel',28,678,'@UI/GameMenuCancel_Control','Left')
leave=frame(p,'Button','Leave',(872,101,255,64),'StandardButtonTemplate')
prop(leave,'RenderPriority',566)
prop(leave,'Text','Exit mission')
button('Confirm',853,678,'@UI/GameMenuLoad_Control','Right')
p=frame(root,'Frame','Vote',template='StandardMediumPanelTemplate')
label('Heading',(92,100,712,54),'Team vote','@@HelpMenuDialogTitle')
label('Question',(109,175,678,151))
label('Count',(109,338,678,50),'','@@FilePanelDetailsHeading')
button('Accept',36,390,'Accept','Left')
button('Reject',460,390,'Decline','Right')
p=frame(root,'Frame','Loading')
# A dim race-specific field, luminous rails and registration marks frame the live meter.
prop(solid('Well',(25,7,1070,290),'4,13,22'),'Alpha',248)
prop(art('Glass',(26,8,1068,288),'FilePanelDetailsBorder'),'Alpha',125)
for x in [57,746]:
    for y in [27,267]:
        prop(solid(f'Rail{x}_{y}',(x,y,316,2),'255,255,255'),'LayerColor','##StandardBorder')
for i in range(9):
    for x in [62+12*i,1049-12*i]:
        mark=solid(f'Mark{x}',(x,57,6,12),'255,255,255')
        prop(mark,'LayerColor','##StandardBorder')
        prop(mark,'Alpha',220-20*i)
prop(art('Lens',(188,13,744,88),'HelpMenuDialogTitleBorder'),'Alpha',130)

frame(p,'Image','PanelEdge',(22,4,1076,296),'StandardOuterBorderTemplate')
label('Heading',(198,31,724,60),'Restoring mission','@@HelpMenuDialogTitle')
label('Status',(80,103,774,48),'','@@FilePanelDetailsName')
label('Percent',(865,100,175,54),'','@@HelpMenuDialogTitle')
frame(p,'Image','ProgressBorder',(60,147,1000,72),'StandardOuterBorderTemplate')
prop(solid('Rail',(76,163,968,40),'255,255,255'),'LayerColor','##StandardBorder')
solid('Track',(78,165,964,36),'8,17,26')
prop(solid('Fill',(80,167,1,32),'255,255,255'),'LayerColor','##StandardBorder')
prop(solid('Gleam',(80,167,960,8),'255,255,255'),'Alpha',66)
prop(solid('Shadow',(80,191,960,8),'0,0,0'),'Alpha',66)
for i in range(1,20):
    prop(solid('Tick'+str(i),(79+48*i,167,2,32),'0,0,0'),'Alpha',152)
for i in range(5):
    label('Scale'+str(i),(77+232*i,218,72,32),str(i*25),'@@FilePanelDetailsHeading')
p=frame(root,'Frame','Report',template='StandardLargePanelTemplate')
frame(p,'Image','ReportBorder',(80,96,920,586),'StandardOuterBorderTemplate')
label('ReportTitle',(115,105,345,62),'RESTORE REPORT','@@HelpMenuDialogTitle')
for i,caption in enumerate(['World','Scenario','Log','Verify']):
    prop(frame(p,'Button','Tab'+caption,(432+i*136,104,136,62),'StandardButtonTemplate'),'Text',caption)
label('ReportBody',(125,177,820,354),'','@@FilePanelDetailsName')
label('ReportTotals',(125,542,830,122),'','@@FilePanelDetailsHeading')
button('ReportMore',34,676,'Details','Left')
button('ReportClose',646,676,'Close','Right')
ET.indent(root,space='    ')
ET.ElementTree(root).write('UMS.SC2Layout',encoding='utf-8',xml_declaration=True)
for path in ('UniversalMultiSave.SC2Mod',):
    (Path(path)/'Base.SC2Data/UI/Layout/UMS.SC2Layout').write_bytes(Path('UMS.SC2Layout').read_bytes())

