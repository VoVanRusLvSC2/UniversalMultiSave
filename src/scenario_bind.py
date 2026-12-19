"""UMS 0.17. Expand a clean components map or generate a standalone Galaxy adapter."""
import argparse
import hashlib
import re
import shutil
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path


TOKEN = re.compile(r'//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"', re.S)
PATH = r'gv_\w+(?:\.\w+|\[[^\n;\]]*\])*'
TYPES = dict(int='Int', fixed='Real', string='String', bool='Bool', unit='Unit',
             unitgroup='Group', point='Point')
UI = {'Dialog','Control'}

def clean(code):
    """Mask comments and literals without moving source offsets."""
    return TOKEN.sub(lambda m: re.sub(r'[^\n]', ' ', m[0]), code)

def symbol(value):
    """Accept literal GUI paths only."""
    if not re.fullmatch(r'gv_\w+(?:\.\w+|\[\d+\])*', value, re.ASCII):
        raise argparse.ArgumentTypeError('Expected gv_Name or gv_Record.lv_Field[0]')
    return value

def shape(path):
    """Group array elements under their full owning record."""
    return re.sub(r'\[[^\]]*\]', '[]', path)

def fields(code):
    """Walk map declarations only. Exclude locals and imported library internals."""
    decl=r'^[ \t]*(\w+)((?:\[\w+\])*)[ \t]+(%s)\s*(?:=[^;\n]*)?;'
    structs={k:re.findall(decl%r'lv_\w+',body,re.M)
             for k,body in re.findall(r'^struct\s+(\w+)\s*\{(.*?)^\};',code,re.M|re.S)}
    roots=re.findall(decl.replace('[ \t]*','')%r'(?:gv|gt)_\w+',code,re.M)
    def visit(t,dims,name,path,loops,parents):
        path+=name
        loops=list(loops)
        for size in re.findall(r'\[(\w+)\]',dims):
            if not size.isdecimal():
                yield path,'DynamicArray',loops
                return
            i='i'+str(len(loops))
            loops.append((i,size))
            path+='['+i+']'
        if t in structs and t not in parents:
            for field in structs[t]:
                yield from visit(*field,path+'.',loops,parents+[t])
        else:
            yield path,t,loops
    for root in roots:
        yield from visit(*root,'',[],[])

def discover(code):
    """Infer integer handles from typed constructors, defaults and native operations."""
    hints={}
    def add(path,kind):
        kind=kind.replace('DialogControl','Control')
        hints.setdefault(shape(path),set()).add(kind)
    for path,kind in re.findall(r'\b('+PATH+r')\s*=\s*(?:c_invalid)?(DialogControl|Dialog|TimerWindow|Ping|Cutscene|Objective)(?:Id\b|LastCreated|Create\w*|Hookup)',code):
        add(path,kind)
    for kind,path in re.findall(r'\b(DialogControl|Dialog)(?:SetVisible|SetSize|SetPosition|IsVisible|SetProperty\w+|Destroy)\s*\(\s*('+PATH+r')\s*[,)]',code):
        add(path,kind)
    for path in re.findall(r'\b('+PATH+r')\s*=\s*c_cutsceneNone',code):
        add(path,'Cutscene')
    return {p:next(iter(k)) if len(k)==1 else 'Ambiguous' for p,k in hints.items()}

def generate(source,dialogs,controls,reference=None,cinema=False):
    """Emit only bindings recognized in this map and list every skipped field."""
    code=clean(source)
    if re.search(r'\bUMS_(?:BindScenario|AutoBind)\s*\(',code):
        raise ValueError('Start from the clean map, without prior bindings.')
    hints=discover(code)
    other=None
    if reference is not None:
        other={p:(t,a) for p,t,a in fields(clean(reference))}
    manual={symbol(x):'Dialog' for x in dialogs}
    manual.update({symbol(x):'Control' for x in controls})
    report=['Mode\tType\tField']
    rows=[]
    for path,t,loops in fields(code):
        if path.lower().startswith('gt_ums'):
            continue
        if (other is not None and other.get(path)!=(t,loops)) or (other is None and re.search(r'\b(?:gv|lv|gt)_[a-z]{16}\b',path)):
            report.append(f'Unstable\t{t}\t{path}')
            continue
        if t=='int':
            t=hints.get(shape(path),t)
            for name in list(manual):
                if shape(name)==shape(path):
                    t=manual.pop(name)
        if t in UI and re.search(r'\bDialog(?:Control)?Destroy(?:All)?\s*\(\s*(?:gv_|EventDialogControl|DialogLastCreated|\))',code):
            report.append(f'UnsafeLifetime\t{t}\t{path}')
            continue
        mode='Binding' if t in UI|{'trigger'} else 'Auto' if t in TYPES or t in {'playergroup','timer','text','Objective'} else 'Skip'
        if t=='timer': mode='PauseOnly'
        if t=='Cutscene' and cinema: mode='ActiveFilmOnly'
        report.append(f'{mode}\t{t}\t{path}')
        rows.append((path,t,loops))
    if manual:
        raise ValueError('Unknown integer handle: '+next(iter(manual)))
    if sum(t=="trigger" and not a for _,t,a in rows)>512:
        raise ValueError("More than 512 trigger registrations.")
    lines=[]
    if cinema:
        lines.append(CINEMA)
    for action in ['Refresh','Save','Restore']:
        save=action=='Save'
        lines+=['// '+dict(Refresh='Refresh handles created by late map events.',Save='Write supported map globals.',Restore='Apply values after world objects exist.')[action],
                'void UMS_Auto'+action+'() {','    string k;','    int p;','    int mask;']
        lines+=['    int i%d;'%i for i in range(max((len(a) for _,_,a in rows),default=0))]
        if cinema and action!='Refresh':
            lines.append('    UMS_Film'+action+'();')
        for path,t,loops in rows:
            if action=='Refresh':
                if t not in UI|{'trigger'}: continue
            elif t not in TYPES and t not in {'Objective','playergroup','timer','text'} and not (cinema and t=='Cutscene'): continue
            key='A'+hashlib.sha256((path+t).encode()).hexdigest()[:16]
            pad='    '
            for i,size in loops:
                lines += [pad+i+'=0;',pad+f'while ({i}<{size}) {{']
                pad+='    '
            v=path
            lines.append(pad+'k="'+key+'"'+''.join('+"_"+IntToString('+i+')' for i,_ in loops)+';')
            if t in UI:
                stmt=f'if ({v}>0) {{ UMS_Register{t}(k,{v}); }}'
            elif t=='trigger':
                stmt=f'if ({v}!=null) {{ UMS_RegisterTrigger(k,{v}); }}'
            elif t=='Cutscene':
                stmt=(f'UMS_SaveBool(k,umsFilmPath!="" && {v}!=c_cutsceneNone && {v}==umsFilmId);' if save else
                      f'if (UMS_LoadBool(k)) {{ {v}=umsFilmId; }}')
            elif t=='text':
                stmt=f'UMS_SetText(k,{v});' if save else f'{v}=UMS_GetText(k);'
            elif t=='timer':
                stmt=(f'if ({v}!=null) {{ UMS_SaveBool(k,TimerIsPaused({v})); UMS_SaveInt(k,1); }}' if save else
                      f'if ({v}!=null && UMS_LoadInt(k)==1) {{ TimerPause({v},UMS_LoadBool(k)); }}')
            elif t=='point':
                stmt=(f'UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ UMS_SavePoint(k,{v}); }}' if save else f'if (UMS_LoadBool(k)) {{ {v}=UMS_LoadPoint(k); }} else {{ {v}=null; }}')
            elif t in TYPES:
                fn=TYPES[t]
                stmt=f'UMS_Save{fn}(k,{v});' if save else f'{v}=UMS_Load{fn}(k);'
            elif t=='Objective':
                stmt=(f'if ({v}>0) {{ UMS_SaveInt(k,ObjectiveGetState({v})+1); }}' if save else
                      f'if ({v}>0 && UMS_LoadInt(k)>0) {{ ObjectiveSetState({v},UMS_LoadInt(k)-1); }}')
            elif t=='playergroup':
                stmt=(f'mask=0; p=0; while (p<=15) {{ if ({v}!=null && PlayerGroupHasPlayer({v},p)) {{ mask=mask | (1<<p); }} p+=1; }} UMS_SaveInt(k,mask);' if save else
                      f'mask=UMS_LoadInt(k); {v}=PlayerGroupEmpty(); p=0; while (p<=15) {{ if ((mask & (1<<p))!=0) {{ PlayerGroupAdd({v},UMS_GetMappedPlayer(p)); }} p+=1; }}')
            lines.append(pad+stmt)
            for i,_ in reversed(loops):
                lines.append(pad+i+'+=1;')
                pad=pad[:-4]
                lines.append(pad+'}')
        lines.append('}')
    lines.append("""
// Capture after refreshing dynamically assigned references.
bool UMS_AutoCapture(bool testConds, bool runActions) {
    if (runActions) { UMS_AutoRefresh(); UMS_AutoSave(); }
    return true;
}
// Resolve handles before the mod reads their saved properties.
bool UMS_AutoPrepare(bool testConds, bool runActions) {
    if (runActions) { UMS_AutoRefresh(); }
    return true;
}
// Restore supported variables before the mission resumes.
bool UMS_AutoApply(bool testConds, bool runActions) {
    if (runActions) { UMS_AutoRestore(); }
    return true;
}
bool umsAutoBound = false;
// Install hooks once, even if a map repeats its initialization action.
void UMS_BindScenario() {
    UMS_AutoRefresh();
    if (umsAutoBound) { return; }
    umsAutoBound = true;
    UMS_OnBeforeSave(TriggerCreate("UMS_AutoCapture"));
    UMS_OnBeforeLoad(TriggerCreate("UMS_AutoPrepare"));
    UMS_OnWorldRestored(TriggerCreate("UMS_AutoApply"));
}
""")
    # Omit unused local variables from small adapters.
    for index,line in enumerate(lines):
        if line.startswith('void UMS_Auto') and line.endswith('() {'):
            end=lines.index('}',index+1)
            for j in range(index+1,end):
                local=re.fullmatch(r'    (?:int|string) (\w+);',lines[j])
                if local and not re.search(r'\b'+local[1]+r'\b',' '.join(lines[j+1:end])):
                    lines[j]=''
    return '\n'.join(lines),'\n'.join(report)+'\n'

CINEMA=r"""
// Track the most recent custom-script film. Never serialize a native handle.
int umsFilmId = c_cutsceneNone;
string umsFilmPath = "";
point umsFilmPoint;
fixed umsFilmFacing;
playergroup umsFilmViewers;
fixed umsFilmStart;
int umsFilmOffset;
bool umsFilmPlaying;
// Compute elapsed milliseconds without converting a long interval to fixed milliseconds.
int UMS_FilmTime() {
    fixed elapsed;
    int seconds;
    if (!umsFilmPlaying) { return umsFilmOffset; }
    elapsed=UMS_GetMissionTime()-umsFilmStart;
    seconds=FixedToInt(elapsed);
    return umsFilmOffset+seconds*1000+FixedToInt((elapsed-IntToFixed(seconds))*1000.0);
}
// Track creation while preserving the original return value.
int UMS_FilmCreateNew(string path,point pos,fixed facing,playergroup viewers,bool play) {
    umsFilmPath=path;
    umsFilmPoint=pos;
    umsFilmFacing=facing;
    umsFilmViewers=viewers;
    umsFilmPlaying=play;
    umsFilmStart=UMS_GetMissionTime();
    umsFilmOffset=0;
    if (pos==null) { umsFilmId=CutsceneCreateNoPosition(path,viewers,play); }
    else { umsFilmId=CutsceneCreateNew(path,pos,facing,viewers,play); }
    TriggerAddEventCutsceneEndSceneFired(TriggerCreate("UMS_FilmEnd"),umsFilmId);
    return umsFilmId;
}
// Keep a scene without a map-space anchor.
int UMS_FilmCreateNoPosition(string path,playergroup viewers,bool play) {
    return UMS_FilmCreateNew(path,null,0.0,viewers,play);
}
// Supply the default facing for a positioned scene.
int UMS_FilmCreate(string path,point pos,playergroup viewers,bool play) {
    return UMS_FilmCreateNew(path,pos,0.0,viewers,play);
}
// Preserve the cursor while paused.
void UMS_FilmPause(int id) {
    if (id==umsFilmId) { umsFilmOffset=UMS_FilmTime(); umsFilmPlaying=false; }
    CutscenePause(id);
}
// Continue from the stored cursor.
void UMS_FilmPlay(int id) {
    if (id==umsFilmId && !umsFilmPlaying) { umsFilmStart=UMS_GetMissionTime(); umsFilmPlaying=true; }
    CutscenePlay(id);
}
// Record an explicit seek.
void UMS_FilmSetTime(int id,int ms) {
    if (id==umsFilmId) { umsFilmOffset=ms; umsFilmStart=UMS_GetMissionTime(); }
    CutsceneSetTime(id,ms);
}
// Forget completed scenes so a later save cannot replay them.
void UMS_FilmStop(int id) {
    if (id==umsFilmId) { umsFilmPath=""; umsFilmId=c_cutsceneNone; }
    CutsceneStop(id);
}
// Ignore end events from superseded scenes.
bool UMS_FilmEnd(bool testConds,bool runActions) {
    if (runActions && EventCutsceneId()==umsFilmId) { umsFilmPath=""; umsFilmId=c_cutsceneNone; }
    return true;
}
// Save the audience, transform and estimated cursor.
void UMS_FilmSave() {
    int p=1;
    if (umsFilmPath!="" && umsFilmId==c_cutsceneNone) { umsFilmId=CutsceneLastCreated(); }
    UMS_SaveString("FilmPath",umsFilmPath);
    if (umsFilmPath=="") { return; }
    UMS_SaveInt("FilmMs",UMS_FilmTime());
    UMS_SaveBool("FilmPlay",umsFilmPlaying);
    UMS_SaveReal("FilmFacing",umsFilmFacing);
    UMS_SaveBool("FilmPos",umsFilmPoint!=null);
    if (umsFilmPoint!=null) { UMS_SavePoint("FilmPoint",umsFilmPoint); }
    while (p<c_maxPlayers) {
        UMS_SaveBool("FilmP"+IntToString(p),PlayerGroupHasPlayer(umsFilmViewers,p));
        p+=1;
    }
}
// Reuse a live scene when possible, otherwise rebuild it before seeking.
void UMS_FilmRestore() {
    string path=UMS_LoadString("FilmPath");
    int p=1;
    playergroup viewers=PlayerGroupEmpty();
    point pos=null;
    if (umsFilmPath!="" && umsFilmId==c_cutsceneNone) { umsFilmId=CutsceneLastCreated(); }
    if (umsFilmPath!="" && path!=umsFilmPath) { UMS_FilmStop(umsFilmId); }
    if (path=="") { return; }
    if (umsFilmPath=="") {
        while (p<c_maxPlayers) {
            if (UMS_LoadBool("FilmP"+IntToString(p))) { PlayerGroupAdd(viewers,UMS_GetMappedPlayer(p)); }
            p+=1;
        }
        if (UMS_LoadBool("FilmPos")) { pos=UMS_LoadPoint("FilmPoint"); }
        UMS_FilmCreateNew(path,pos,UMS_LoadReal("FilmFacing"),viewers,false);
    }
    UMS_FilmPause(umsFilmId);
    UMS_FilmSetTime(umsFilmId,UMS_LoadInt("FilmMs"));
    if (UMS_LoadBool("FilmPlay")) { UMS_FilmPlay(umsFilmId); }
}
"""

def instrument(code):
    """Wrap direct custom calls, leaving library code, comments and quoted paths alone."""
    pattern=r'\bCutscene(CreateNoPosition|CreateNew|Create|Pause|Play|SetTime|Stop)(?=\s*\()'
    for m in reversed(list(re.finditer(pattern,clean(code)))):
        code=code[:m.start()]+'UMS_Film'+m[1]+code[m.end():]
    return code

def bind(source,destination,dialogs,controls,verify_export=None):
    """Generate an adapter without modifying the input export."""
    review=destination.with_suffix('.tsv')
    paths=[p.resolve() for p in (source,destination,review,verify_export) if p]
    if len(set(paths))!=len(paths):
        raise ValueError('Choose distinct input, output and report paths.')
    code,report=generate(read(source),dialogs,controls,read(verify_export) if verify_export else None)
    destination.write_text(code,'utf8')
    review.write_text(report,'utf-8-sig')

def read(path):
    """Accept both styles of UTF-8 exports produced by SC2."""
    return path.read_text('utf-8-sig')

def retain(root,code):
    """Replace standard GUI destruction with visibility actions in the copy only."""
    elements={e.get('Id'):e for e in root.findall('Element')}
    used={e.get('Id') for e in root.iter()}
    def allocate(kind):
        number=0xAB170010+len(used)
        while f'{number:08X}' in used:
            number+=1
        uid=f'{number:08X}'
        used.add(uid)
        return ET.SubElement(root,'Element',Type=kind,Id=uid)
    for name,old,new,first,group,visible in [
        ('Dialog','F4B5BEE7','72C1FB76','CB9F19F9','FF091149','25A88BC6'),
        ('DialogControl','6BA3F195','E37ACA0E','21F36F40','0EAACCBD','3A302059')]:
        count=0
        for e in elements.values():
            fn=e.find(f"FunctionDef[@Library='Ntve'][@Id='{old}']")
            if fn is None: continue
            count+=1
            fn.set('Id',new)
            elements[e.find('Parameter').get('Id')].find('ParameterDef').set('Id',first)
            for key in [group,visible]:
                arg=allocate('Param')
                ET.SubElement(e,'Parameter',Type='Param',Id=arg.get('Id'))
                ET.SubElement(arg,'ParameterDef',Type='ParamDef',Library='Ntve',Id=key)
                if key==group:
                    call=allocate('FunctionCall')
                    ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000192')
                    ET.SubElement(arg,'FunctionCall',Type='FunctionCall',Id=call.get('Id'))
                else:
                    ET.SubElement(arg,'Value').text='false'
                    ET.SubElement(arg,'ValueType',Type='bool')
        pat=r'^([ \t]*)'+name+r'Destroy\(((?:gv_|EventDialogControl|DialogLastCreated)[^;\n]+)\);'
        if len(re.findall(pat,clean(code),re.M))!=count:
            raise ValueError('Mixed or stale destroy calls. Review the map without --retain-ui.')
        code=re.sub(pat,r'\1'+name+r'SetVisible(\2, PlayerGroupAll(), false);',code,flags=re.M)
    return code

def block(text):
    """Keep the editor-required indentation on every embedded Galaxy line."""
    return '\n'+'\n'.join('            '+s for s in text.splitlines())+'\n        '

def campaign(root,code):
    """Bracket blocking Void campaign actions with literal file paths."""
    lookup={e.get('Id'):e for e in root.findall('Element')}
    count=0
    for parent in list(lookup.values()):
        for action in parent.findall('Action'):
            fn=lookup.get(action.get('Id'))
            if fn is None or fn.find("FunctionDef[@Library='VoiC'][@Id='8FBBBBAF']") is None: continue
            args=[lookup[a.get('Id')].findtext('Value') for a in fn.findall('Parameter')]
            path=args[0]
            if not path or not re.fullmatch(r'[\w .+\\/-]+\.SC2Cutscene',path): continue
            quoted='"'+path.replace('\\','\\\\')+'"'
            pattern=r'(?m)^([ \t]*)(libVoiC_gf_CampaignPlayCutscene2\('+re.escape(quoted)+r',\s*true,\s*true\);)'
            if len(re.findall(pattern,code))!=1: continue
            if 'UMS_FilmBeginCampaign('+quoted+');' in code: continue
            before='UMS_FilmBeginCampaign('+quoted+');'
            after='UMS_FilmFinishCampaign('+quoted+');'
            code=re.sub(pattern,lambda m:m[1]+before+'\n'+m[0]+'\n'+m[1]+after,code)
            for offset,statement in [(1,after),(0,before)]:
                uid=f'{0xAB178000+count:08X}'
                if uid in lookup: raise ValueError('Campaign action ID collision.')
                count+=1
                parent.insert(list(parent).index(action)+offset,ET.Element('Action',Type='FunctionCall',Id=uid))
                call=ET.SubElement(root,'Element',Type='FunctionCall',Id=uid)
                ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
                ET.SubElement(call,'ScriptCode').text=block(statement)
    return code,count

CAMPAIGN=r"""
// A blocking campaign call assigns the handle only after it returns.
void UMS_FilmBeginCampaign(string path) {
    umsFilmPath=path;
    umsFilmId=c_cutsceneNone;
    umsFilmPoint=null;
    umsFilmFacing=0.0;
    umsFilmViewers=PlayerGroupAll();
    umsFilmPlaying=true;
    umsFilmStart=UMS_GetMissionTime();
    umsFilmOffset=0;
}
// A stale completion must not clear a different restored film.
void UMS_FilmFinishCampaign(string path) {
    if (umsFilmPath==path) { umsFilmPath=""; umsFilmId=c_cutsceneNone; }
}
"""

def expand(source,target,dialogs=(),controls=(),verify=None,keep=False):
    """Install both editable GUI definitions and matching runtime code atomically."""
    source=source.resolve()
    target=target.resolve()
    report=target.with_suffix('.tsv')
    if target.exists() or report.exists() or source==target or source in target.parents:
        raise ValueError('Choose a new sibling output and report name.')
    if not (source/'Triggers').is_file() or not (source/'MapScript.galaxy').is_file():
        raise ValueError('Save a clean SC2Components map with the GUI load_UMS action first.')
    if any(p.is_symlink() for p in source.rglob('*')):
        raise ValueError('Use a folder without symbolic links.')
    code=read(source/'MapScript.galaxy')
    root=ET.parse(source/'Triggers',parser=ET.XMLParser(target=ET.TreeBuilder(insert_comments=True))).getroot()
    ids=[e.get('Id') for e in root.findall('Element') if e.find(
        "FunctionDef[@Library='A55E0401'][@Id='40E86460']") is not None]
    actions=[(e,a) for e in root.findall("Element[@Type='Trigger']") for a in e.findall('Action') if a.get('Id') in ids]
    init=r'^[ \t]*libA55E0401_gf_LoadUMS\s*\([^;\n]*\);'
    if len(actions)!=1 or len(re.findall(init,clean(code),re.M))!=1:
        raise ValueError('Expected one direct GUI load_UMS action in a map trigger. Save and export again.')
    if any(e.get('Id') in ('AB170000','AB170001') for e in root.iter()):
        raise ValueError('Adapter already present or ID collision.')
    if keep:
        code=retain(root,code)
    # Only instrument native calls present in editable map-level custom code.
    code,films=campaign(root,code)
    cinema=False
    for e in root.findall('Element/ScriptCode'):
        before=e.text or ''
        after=instrument(before)
        if before!=after:
            cinema=True
            e.text=after
    if cinema:
        # Instrument the map portion, never dependency implementations.
        split=max(0,code.rfind('// Global Structures',0,re.search(init,clean(code),re.M).start()))
        code=code[:split]+instrument(code[split:])
    cinema=cinema or bool(films)
    adapter,review=generate(code,dialogs,controls,read(verify) if verify else None,cinema)
    if films:
        adapter=adapter.replace(CINEMA,CINEMA+CAMPAIGN)
        review+=f'TrackedPlayback\tCampaign\t{films//2} calls\n'
    trigger,load=actions[0]
    trigger.insert(list(trigger).index(load)+1,ET.Element('Action',Type='FunctionCall',Id='AB170001'))
    root.find('Root').insert(0,ET.Element('Item',Type='CustomScript',Id='AB170000'))
    script=ET.SubElement(root,'Element',Type='CustomScript',Id='AB170000')
    ET.SubElement(script,'ScriptCode').text=block(adapter)
    call=ET.SubElement(root,'Element',Type='FunctionCall',Id='AB170001')
    ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
    ET.SubElement(call,'ScriptCode').text=block('UMS_BindScenario();')
    mark=re.search(init,clean(code),re.M).end()
    code=code[:mark]+'\n    UMS_BindScenario();'+code[mark:]
    starts=list(re.finditer(r'^\w+\s+\w+\s*\([^;\n]*\)\s*\{',clean(code[:mark]),re.M))
    if not starts: raise ValueError('Cannot find the initialization function.')
    at=starts[-1].start()
    if cinema:
        adapter=adapter.replace(CINEMA+(CAMPAIGN if films else ""), "")
        code=code[:at]+adapter+code[at:]
        # An embedded UMS library must be declared before its consumers.
        library_end=code.find('void libA55E0401_InitLib (')
        at=next(m.start() for m in starts if m.start()>library_end)
        adapter=CINEMA+(CAMPAIGN if films else "")
    code=code[:at]+adapter+'\n'+code[at:]
    target.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        out=Path(temp)/target.name
        shutil.copytree(source,out)
        ET.indent(root,space='    ')
        ET.ElementTree(root).write(out/'Triggers',encoding='utf-8',xml_declaration=True)
        (out/'MapScript.galaxy').write_text(code,'utf8')
        for loc in out.glob('*.SC2Data/LocalizedData/TriggerStrings.txt'):
            with loc.open('a',encoding='utf8') as f:
                f.write('\nCustomScript/Name/AB170000=UMS - Automatic bindings\n')
        out.rename(target)
    report.write_text(review,'utf-8-sig')
    print(target,report,sep='\n')

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source',type=Path)
    parser.add_argument('destination',type=Path,nargs='?')
    parser.add_argument('--dialog',action='append',type=symbol,default=[])
    parser.add_argument('--control',action='append',type=symbol,default=[])
    parser.add_argument('--verify-export',type=Path)
    parser.add_argument('--retain-ui',action='store_true',help='Hide standard GUI dialogs instead of destroying them')
    args=parser.parse_args()
    try:
        if args.source.suffix.lower()=='.galaxy':
            if args.retain_ui: parser.error('--retain-ui requires components')
            bind(args.source,args.destination or args.source.with_name('Scenario.galaxy'),args.dialog,args.control,args.verify_export)
        else:
            expand(args.source,args.destination or args.source.with_name(args.source.stem+'_UMS.SC2Map'),
                   args.dialog,args.control,args.verify_export,args.retain_ui)
    except (OSError,ValueError,ET.ParseError) as error:
        parser.error(str(error))
