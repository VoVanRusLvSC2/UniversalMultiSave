"""UMS 0.20. Expand a clean components map or generate a standalone Galaxy adapter."""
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
             unitgroup='Group', point='Point', soundlink='SoundLink', unitfilter='Filter', camerainfo='CameraInfo',
             byte='Byte', color='Color', text='Text',
             unitref='Reference', abilcmd='Command', order='Order')
LIVE = {'marker':'MarkerState', 'TimerWindow':'WindowState', 'region':'RegionState', 'Ping':'PingState'}
PARTIAL = {'marker':'Existing marker caster and flags', 'timer':'Pause state only. Use RegisterTimerEx for a known period.',
           'TimerWindow':'Visibility on an existing window', 'region':'Existing region offset',
           'Ping':'Readable properties on a live ping', 'unitref':'Resolved target only',
           'order':'Command, player and directly readable targets', 'Objective':'Existing objective state',
           'Dialog':'Existing window', 'Control':'Existing control', 'trigger':'Enabled flag',
           'revealer':'Keep current handle. Galaxy has no enabled-state getter.'}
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

# Only maps already using campaign AI need the campaign natives.
AI_STATE=r"""
// Copy the 36 public campaign AI options in two masks. Never resend an attack wave.
void UMSA_Options(bool save) {
    int p=1;
    int index;
    int part;
    int mask;
    int flag;
    string key;
    while (p<c_maxPlayers) {
        if (PlayerType(p)==c_playerTypeComputer && PlayerStatus(p)==c_playerStatusActive && AIIsCampaign(p)) {
            part=0;
            while (part<2) {
                key="AI20_"+IntToString(p)+"_"+IntToString(part);
                mask=0;
                if (!save) { mask=UMS_LoadInt(key); }
                index=0;
                while (index<18) {
                    flag=part*18+index;
                    if (save) {
                        if (AIGetDifficulty(p,flag)) { mask=mask | (1<<index); }
                    }
                    else if ((mask & (1<<18))!=0 && AIGetDifficulty(p,flag)!=((mask & (1<<index))!=0)) {
                        AISetDifficulty(p,flag,(mask & (1<<index))!=0);
                    }
                    index+=1;
                }
                if (save) { UMS_SaveInt(key,mask | (1<<18)); }
                part+=1;
            }
        }
        p+=1;
    }
}
"""

def generate(source,dialogs,controls,reference=None,cinema=False):
    """Emit only bindings recognized in this map and list every skipped field."""
    code=clean(source)
    if re.search(r'\bUMS_(?:BindScenario|AutoBind)\s*\(',code):
        raise ValueError('Start from the clean map, without prior bindings.')
    hints=discover(code)
    # A positive id may still name a destroyed object. Never probe such ids.
    destroyed={shape(path) for path in re.findall(
        r'\b(?:TimerWindow|Ping|Objective)Destroy\s*\(\s*('+PATH+r')\s*\)',code)}
    destroyed_all=set(re.findall(r'\b(TimerWindow|Ping|Objective)DestroyAll\s*\(',code))
    other=None
    if reference is not None:
        other={p:(t,a) for p,t,a in fields(clean(reference))}
    manual={symbol(x):'Dialog' for x in dialogs}
    manual.update({symbol(x):'Control' for x in controls})
    report=['Mode\tType\tField\tReason']
    rows=[]
    for path,t,loops in fields(code):
        if path.lower().startswith('gt_ums'):
            continue
        if (other is not None and other.get(path)!=(t,loops)) or (other is None and re.search(r'\b(?:gv|lv|gt)_[a-z]{16}\b',path)):
            report.append(f'Unstable\t{t}\t{path}\tDeclaration changed or name is unstable')
            continue
        if t=='int':
            t=hints.get(shape(path),t)
            for name in list(manual):
                if shape(name)==shape(path):
                    t=manual.pop(name)
        if t in {'Ping','TimerWindow','Objective'} and (shape(path) in destroyed or t in destroyed_all):
            report.append(f'Unsupported\t{t}\t{path}\tUnsafeLifetime: the map destroys this handle')
            continue
        if t in UI and re.search(r'\bDialog(?:Control)?Destroy(?:All)?\s*\(\s*(?:gv_|EventDialogControl|DialogLastCreated|\))',code):
            report.append(f'Unsupported\t{t}\t{path}\tUnsafeLifetime: the map destroys UI handles')
            continue
        if t=='revealer':
            mode,reason='Unsupported',PARTIAL[t]
        elif t in PARTIAL:
            mode,reason='Partial',PARTIAL[t]
        elif t in TYPES or t=='playergroup':
            mode,reason='Supported','Typed checkpoint value'
        elif t=='Cutscene' and cinema:
            mode,reason='Partial','One active film'
        else:
            mode,reason='Unsupported','No safe value decoder or live handle binding'
        report.append(f'{mode}\t{t}\t{path}\t{reason}')
        rows.append((path,t,loops))
    if manual:
        raise ValueError('Unknown integer handle: '+next(iter(manual)))
    def slots(loops):
        count=1
        for _,size in loops: count*=int(size)
        return count
    if sum(slots(a) for _,t,a in rows if t=='trigger')>512:
        raise ValueError("More than 512 trigger registrations.")
    schema=hashlib.sha256(repr(rows).encode()).hexdigest()[:16]
    lines=[]
    ai=bool(re.search(r'\bAICampaignStart\s*\(',code))
    if ai:
        lines.append(AI_STATE)
        report.append('CampaignAI\t36\tPublic options on active campaign computers')
    if cinema:
        lines.append(CINEMA)
    for action in ['Refresh','Save','Restore']:
        save=action=='Save'
        lines+=['// '+dict(Refresh='Refresh handles created by late map events.',Save='Write supported map globals.',Restore='Apply values after world objects exist.')[action],
                'void UMS_Auto'+action+'() {','    string k;','    int p;','    int mask;']
        lines+=['    int i%d;'%i for i in range(max((len(a) for _,_,a in rows),default=0))]
        if action=='Save':
            lines.append(f'    UMS_SaveString("Bindings19","{schema}");')
        if action=='Restore':
            lines.append(f'    if (UMS_LoadString("Bindings19")!="{schema}") {{ DataTableSetString(true,"UMS.FieldReport","Bindings missing or changed. Map variables untouched."); return; }}')
        if cinema and action!='Refresh':
            lines.append('    UMS_Film'+action+'();')
        if ai and action!='Refresh':
            lines.append('    UMSA_Options('+str(save).lower()+');')
        for path,t,loops in rows:
            if action=='Refresh':
                if t not in UI|{'trigger'}: continue
            elif t not in TYPES and t not in LIVE and t not in {'Objective','playergroup','timer','text'} and not (cinema and t=='Cutscene'): continue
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
            elif t in LIVE:
                stmt=f'UMS_{LIVE[t]}(k,{v},{str(save).lower()});'
            elif t=='timer':
                stmt=(f'if ({v}!=null) {{ UMS_SaveBool(k,TimerIsPaused({v})); UMS_SaveInt(k,1); }}' if save else
                      f'if ({v}!=null && UMS_LoadInt(k)==1) {{ TimerPause({v},UMS_LoadBool(k)); }}')
            elif t in ('point','unitgroup'):
                stmt=(f'UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ UMS_Save{TYPES[t]}(k,{v}); }}' if save else f'if (UMS_LoadBool(k)) {{ {v}=UMS_Load{TYPES[t]}(k); }} else {{ {v}=null; }}')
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
    counts=[sum(row.startswith(mode+'\t') for row in report) for mode in ('Supported','Partial','Unsupported','Unstable')]
    summary='Fields   %d supported   %d partial   %d skipped   %d unstable'%tuple(counts)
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
    DataTableSetString(true,"UMS.FieldReport","@FIELDS");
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
    return '\n'.join(lines).replace('@FIELDS',summary),'\n'.join(report)+'\n'

CINEMA=r"""
// A change of timeline invalidates an old overlay before its watcher can close a new film.
int uwFilmDialog;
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
    if (uwFilmDialog>0) {
        CutsceneStop(umsFilmId);
        if (uwFilmDialog>0) { DialogDestroy(uwFilmDialog); uwFilmDialog=0; }
        umsFilmPath="";
        umsFilmId=c_cutsceneNone;
    }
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

def pin_fields(root,code):
    """Keep anonymous editor record members stable across save and reopen."""
    structs=re.findall(r'^struct\s+(gs_\w+)\s*\{(.*?)^\};',clean(code),re.M|re.S)
    definitions=root.findall("Element[@Type='Structure']")
    variables={v.get('Id'):v for v in root.findall("Element[@Type='Variable']")}
    if len(structs)!=len(definitions): return {}
    pinned={}
    for (_,body),node in zip(structs,definitions):
        names=re.findall(r'^\s*\w+(?:\[\d+\])*\s+lv_(\w+)\s*;',body,re.M)
        members=[variables[v.get('Id')] for v in node.findall('Variable')
                 if v.get('Id') in variables and variables[v.get('Id')].find('Disabled') is None]
        if len(names)!=len(members): continue
        for name,member in zip(names,members):
            if re.fullmatch('[a-z]{16}',name) and member.find('Identifier') is None:
                field=ET.Element('Identifier')
                field.text=name
                member.insert(0,field)
                pinned[member.get('Id')]=name
    return pinned

def local_films(root,code):
    """Use a map-owned player for supported blocking campaign scenes."""
    definitions={e.get('Id'):e for e in root.findall("Element[@Type='Param']")}
    actions=root.findall("Element[@Type='FunctionCall']")
    candidates=[a for a in actions if a.find("FunctionDef[@Library='VoiC'][@Id='8FBBBBAF']") is not None]
    pattern=r'(?m)^([ \t]*)libVoiC_gf_CampaignPlayCutscene2\(("[^"\n]+"|'+PATH+r'),\s*true,\s*true\);'
    calls=list(re.finditer(pattern,code))
    if not candidates or len(candidates)!=len(calls): return code,0
    updates=[]
    for action in candidates:
        param=definitions.get(action.find('Parameter').get('Id'))
        if param is None: continue
        path=param.findtext('Value')
        if path:
            literal='"'+path.replace('\\','\\\\')+'"'
            choices=[m for m in calls if m[2]==literal]
        else:
            choices=[m for m in calls if m[2].startswith('gv_')]
        if len(choices)!=1: continue
        match=choices[0]
        statement='UMS_FilmCampaign('+match[2]+');'
        # Preserve the enclosing GUI branch when replacing a nested movie action.
        branch=action.find('SubFunctionType')
        for child in list(action): action.remove(child)
        ET.SubElement(action,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
        if branch is not None: action.append(branch)
        ET.SubElement(action,'ScriptCode').text=block(statement)
        updates.append((match.start(),match.end(),match[1]+statement))
    for start,end,statement in sorted(updates,reverse=True):
        code=code[:start]+statement+code[end:]
    return code,len(updates)

LOCAL_FILM=r"""
// A custom map owns this overlay and never submits Blizzard campaign statistics.
trigger uwSkip;
trigger uwWatch;

// Close only the overlay created by this player.
void UMS_FilmClose() {
    if (uwFilmDialog>0) {
        DialogDestroy(uwFilmDialog);
        uwFilmDialog=0;
    }
    umsFilmPath="";
    umsFilmId=c_cutsceneNone;
}

// The skip action belongs to the isolated playback trigger.
bool UMS_FilmSkip(bool testConds,bool runActions) {
    if (runActions && uwFilmDialog>0) {
        CutsceneStop(umsFilmId);
        UMS_FilmClose();
    }
    return true;
}

// Keep the caller blocked until playback ends or the players skip it.
bool UMS_FilmWatch(bool testConds,bool runActions) {
    int watched=uwFilmDialog;
    if (!runActions) { return true; }
    TriggerSkippableBegin(PlayerGroupAll(),0,uwSkip,false,false);
    WaitForCutsceneToEnd(umsFilmId);
    TriggerSkippableEnd();
    if (watched==uwFilmDialog) { UMS_FilmClose(); }
    return true;
}

// Present a full-screen campaign cutscene without the campaign-only telemetry.
void UMS_FilmCampaign(string path) {
    int control;
    if (uwFilmDialog>0) { CutsceneStop(umsFilmId); UMS_FilmClose(); }
    if (uwWatch==null) {
        uwWatch=TriggerCreate("UMS_FilmWatch");
        uwSkip=TriggerCreate("UMS_FilmSkip");
    }
    uwFilmDialog=DialogCreate(500,400,c_anchorCenter,0,0,true);
    DialogSetFullscreen(uwFilmDialog,true);
    DialogSetImageVisible(uwFilmDialog,false);
    DialogSetVisible(uwFilmDialog,PlayerGroupAll(),true);
    control=DialogControlCreate(uwFilmDialog,c_triggerControlTypeCutscene);
    DialogControlSetFullDialog(control,PlayerGroupAll(),true);
    libNtve_gf_SetDialogItemCutscene(control,path,PlayerGroupAll());
    libNtve_gf_SetDialogItemRenderType(control,c_triggerRenderTypeHDR,PlayerGroupAll());
    umsFilmId=CutsceneGetTriggerControl(control);
    umsFilmPath=path;
    umsFilmViewers=PlayerGroupAll();
    umsFilmPoint=null;
    umsFilmFacing=0.0;
    umsFilmStart=UMS_GetMissionTime();
    umsFilmOffset=0;
    umsFilmPlaying=true;
    CutscenePlay(umsFilmId);
    TriggerExecute(uwWatch,true,true);
}
"""

# The native trigger still owns its wait. Only parked invocations need a frame.
# Slot zero means an ordinary entry. A generation invalidates obsolete sleepers.
WAIT_RUNTIME = """
int uwEpoch;
int uwOverflow;
int[129] uwOwner;
int[129] uwStep;
fixed[129] uwDeadline;
bool[129] uwPending;
trigger[129] uwTrigger;
int[129] uwSerial;
int uwRestored;
int uwStarted;

// Match a restored invocation to one pending frame of this trigger.
int UMSW_Claim(int owner) {
    int i=1;
    while (i<=128) {
        if (uwPending[i] && uwOwner[i]==owner) {
            uwPending[i]=false;
            uwStarted+=1;
            return i;
        }
        i+=1;
    }
    return 0;
}

// A map can stop a trigger while it is sleeping.
bool UMSW_Alive(int i) {
    if (uwOwner[i]==0) { return false; }
    if (!uwPending[i] && TriggerActiveCount(uwTrigger[i])==0) { uwOwner[i]=0; return false; }
    return true;
}

// Keep simultaneous invocations separate, even at the same wait site.
int UMSW_Park(int owner,int step,fixed delay,trigger original) {
    int i=1;
    while (i<=128 && UMSW_Alive(i)) { i+=1; }
    if (i>128) { uwOverflow+=1; return 0; }
    uwSerial[i]+=1;
    uwTrigger[i]=original;
    uwOwner[i]=owner;
    uwStep[i]=step;
    uwDeadline[i]=GameGetMissionTime()+delay;
    return i;
}

// A stopped film may release a waiter during a restore. Check its generation first.
bool UMSW_EndBlock(int i,int epoch) {
    while (epoch==uwEpoch && (UMS_IsLoading() || UMS_IsSaving())) { Wait(0.0625,c_timeReal); }
    if (epoch!=uwEpoch) { return false; }
    uwOwner[i]=0;
    return true;
}

// Old threads must never release a slot now used by a loaded checkpoint.
bool UMSW_Sleep(int i,fixed delay) {
    int epoch=uwEpoch;
    int serial=uwSerial[i];
    Wait(delay,c_timeGame);
    while (epoch==uwEpoch && (UMS_IsLoading() || UMS_IsSaving())) { Wait(0.0625,c_timeReal); }
    if (epoch!=uwEpoch || serial!=uwSerial[i]) { return false; }
    uwOwner[i]=0;
    return true;
}
"""

def gui_order(root):
    """Match editor declarations to enabled GUI definitions in tree order."""
    nodes={(e.get('Type'),e.get('Id')):e for e in root.findall('Element')}
    def walk(parent):
        if parent.find('Disabled') is not None:
            return
        for item in parent.findall('Item'):
            kind=item.get('Type')
            node=nodes.get((kind,item.get('Id')))
            if node is None or node.find('Disabled') is not None:
                continue
            if kind=='Category':
                yield from walk(node)
            if kind=='Trigger':
                yield node
    return list(walk(root.find('Root')))

def wait_tree(body):
    """Parse editor-generated line blocks. Reject ambiguous custom statements."""
    stack=[[]]
    count=0
    for raw,masked in zip(body.splitlines(),clean(body).splitlines()):
        line=raw.strip()
        token=masked.strip()
        if not token:
            continue
        if token=='}':
            if len(stack)==1: raise ValueError('unbalanced closing brace')
            stack.pop()
        elif token.endswith('{'):
            if not re.match(r'^(?:if |else if |else |for |while )',token):
                raise ValueError('nonstandard block')
            children=[]
            stack[-1].append((line[:-1].strip(),children))
            stack.append(children)
        elif re.fullmatch(r'(?:UMS_FilmCampaign\(.*\)|UMSW_EndFilm\(\));',token):
            count+=1
            stack[-1].append((count,('film',line)))
        elif re.fullmatch(r'Wait\s*\(.*,\s*c_timeGame\s*\);',token):
            count+=1
            stack[-1].append((count,line[line.index('(')+1:line.rindex(',')]))
        elif re.fullmatch(r'if .*\{ (break|continue); \}',token):
            stack[-1].append(line)
        elif re.search(r'\bWait\s*\(|[{}]',token) or not token.endswith(';'):
            raise ValueError('non-game wait or multiline statement '+token[:65])
        else:
            stack[-1].append(line)
    if len(stack)!=1 or not count: raise ValueError('incomplete trigger')
    return stack[0],count

def sites(nodes):
    """Collect all wait IDs inside a branch or loop."""
    for node in nodes:
        if isinstance(node,str): continue
        if isinstance(node[0],int): yield node[0]
        else: yield from sites(node[1])

def ranges(nodes):
    """Produce a side-effect-free membership check for a contiguous subtree."""
    numbers=list(sites(nodes))
    return f'(uwPc>={numbers[0]} && uwPc<={numbers[-1]})' if numbers else 'false'

def guard_header(head,children):
    """Bypass a saved branch's condition only during re-entry."""
    if head=='else': return head
    start=head.index('(')
    end=head.rindex(')')
    condition=head[start+1:end]
    if head.startswith('for '):
        init,test,update=condition.split(';')
        if init.strip(): raise ValueError('embedded loop initializer')
        test=test.strip() or 'true'
        return f'for (; {ranges(children)} || (uwPc==0 && ({test})); {update.strip()})'
    return head[:start]+'('+ranges(children)+' || (uwPc==0 && ('+condition+')))'

def wait_locals(pre,actions):
    """Capture only values that can cross a wait, including loop indices."""
    variables=[]
    constants=[]
    repeated=[]
    stack=[]
    for line in clean(actions).splitlines():
        if line.strip().endswith('{'): stack.append([line])
        elif line.strip()=='}':
            part='\n'.join(stack.pop())
            if part.strip().startswith(('for ','while ')) and re.search(r'\b(?:Wait|UMS_FilmCampaign|UMSW_EndFilm)\(',part): repeated.append(part)
        for group in stack: group.append(line)
    active=clean(actions)
    waits=[m.start() for m in re.finditer(r'\b(?:Wait|UMS_FilmCampaign|UMSW_EndFilm)\(',active)]
    for line in pre.splitlines():
        line=line.strip()
        if not line or line.startswith('//'): continue
        if line.startswith('const '):
            constants.append(line)
            continue
        match=re.fullmatch(r'(\w+)(?:\[(\d+)\])?\s+(\w+);',line)
        if not match: raise ValueError('custom local declaration')
        kind,size,name=match.groups()
        constants.append(line)
        test=r'\b'+name+r'\b'
        uses=[m.start() for m in re.finditer(test,active)]
        if not uses: continue
        if not any(uses[0]<pos<uses[-1] for pos in waits) and not any(re.search(test,b) for b in repeated): continue
        if kind not in TYPES and kind!='playergroup': raise ValueError('live '+kind+' local')
        if size and int(size)>64: raise ValueError('large local array')
        if size:
            variables.extend((kind,name+f'[{i}]') for i in range(int(size)))
        else:
            variables.append((kind,name))
    return constants,variables

def render_waits(nodes,owner,trigger,fields,indent='    '):
    """Skip completed statements until the saved wait, then continue normally."""
    result=[]
    pending=[]
    def emit(line): result.append(indent+line)
    def flush():
        if pending:
            emit('if (uwPc==0) {')
            for line in pending: emit('    '+line)
            emit('}')
            pending.clear()
    i=0
    while i<len(nodes):
        node=nodes[i]
        i+=1
        if isinstance(node,str):
            pending.append(node)
            if re.fullmatch(r'TriggerExecute\(.+,\s*true\);',clean(node)):
                pending.append('if (uwEntry!=uwEpoch) { return true; }')
            continue
        flush()
        head,body=node
        if isinstance(head,int):
            emit(f'if (uwPc=={head}) {{ uwPc=0; }}')
            emit('else if (uwPc==0) {')
            film=isinstance(body,tuple)
            if film:
                emit('    uwDelay=0.0;')
            else:
                emit(f'    uwDelay={body};')
            emit(f'    uwSlot=UMSW_Park({owner},{head},uwDelay,{trigger});')
            emit('    if (uwSlot>0) {')
            for name,array in fields: emit(f'        {array}[uwSlot]={name};')
            emit('    }')
            if film:
                emit('    uwGeneration=uwEpoch;')
                if body[1]=='UMSW_EndFilm();':
                    emit('    if (umsFilmId!=c_cutsceneNone) { WaitForCutsceneToEnd(umsFilmId); }')
                else:
                    emit('    '+body[1])
                emit('    if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }')
            else:
                emit('    if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }')
            emit('}')
            continue
        chain=[node]
        if head.startswith('if '):
            while i<len(nodes) and isinstance(nodes[i],tuple) and str(nodes[i][0]).startswith('else'):
                chain.append(nodes[i])
                i+=1
        emit('if (uwPc==0 || '+ranges(chain)+') {')
        for label,children in chain:
            emit('    '+guard_header(label,children)+' {')
            result.extend(render_waits(children,owner,trigger,fields,indent+'        '))
            emit('    }')
        emit('}')
    flush()
    return result

def helper_graph(code):
    """Find map helpers that may suspend, including callers without a direct Wait."""
    helpers={}
    blocked=set()
    pattern=r'^(\w+)[ \t]+(gf_\w+)\s*\(([^;\n]*)\)\s*\{(.*?)^\}'
    for match in re.finditer(pattern,clean(code),re.M|re.S):
        kind,name,signature,_=match.groups()
        body=code[match.start(4):match.end(4)]
        helpers[name]=(kind,signature,body)
        if re.search(r'\b(?:Wait|WaitFor\w+)\s*\(',clean(body)): blocked.add(name)
    edges={n:set(re.findall(r'\b(gf_\w+)\s*\(',clean(v[2]))) for n,v in helpers.items()}
    while True:
        more={n for n,targets in edges.items() if targets & blocked}-blocked
        if not more: break
        blocked.update(more)
    return {n:helpers[n] for n in helpers if n in blocked}

def arguments(text):
    """Split only on outer commas. Strings can contain commas or parentheses."""
    if not text.strip(): return []
    start=depth=0
    values=[]
    for i,c in enumerate(clean(text)):
        if c in '([': depth+=1
        if c in ')]': depth-=1
        if depth<0: raise ValueError('invalid call expression')
        if c==',' and not depth:
            values.append(text[start:i].strip())
            start=i+1
    if depth: raise ValueError('unbalanced arguments')
    return values+[text[start:].strip()]

def flatten_calls(body,helpers):
    """Specialize each direct void call site into an isolated, resumable frame."""
    locals_=[]
    sites=[]
    def visit(text,stack):
        result=[]
        for line,token in zip(text.splitlines(),clean(text).splitlines()):
            calls=set(re.findall(r'\b(gf_\w+)\s*\(',token)) & helpers.keys()
            if not calls:
                result.append(line)
                continue
            call=re.fullmatch(r'\s*(gf_\w+)\s*\((.*)\);\s*',token)
            if not call or call[1] not in helpers or len(calls)!=1:
                raise ValueError('suspending expression')
            name=call[1]
            args=arguments(line[call.start(2):call.end(2)])
            if any(set(re.findall(r'\b(gf_\w+)\s*\(',clean(arg))) & helpers.keys() for arg in args):
                raise ValueError('suspending argument')
            if name in stack or len(stack)>=8 or len(sites)>=64:
                raise ValueError('recursive or oversized stack')
            kind,signature,inner=helpers[name]
            params=arguments(signature)
            if kind!='void' or len(params)!=len(args):
                raise ValueError('unsupported helper signature')
            sites.append((name,len(stack)+1))
            aliases={}
            def declare(spec):
                match=re.fullmatch(r'(\w+)\s+(\w+)',spec)
                if not match or match[1] not in TYPES.keys()|{'playergroup'}:
                    raise ValueError('unsupported nested local or reference')
                key='uwFrame'+str(len(sites))+'v'+str(len(aliases))
                aliases[match[2]]=key
                locals_.append(match[1]+' '+key+';')
                return key
            for param,arg in zip(params,args):
                result.append(declare(param)+' = '+arg+';')
            lines=[]
            prologue=True
            for raw in inner.splitlines():
                masked=clean(raw).strip()
                if not masked: continue
                if prologue and re.fullmatch(r'\w+\s+\w+;',masked) and not masked.startswith('return'):
                    declare(masked[:-1])
                    continue
                prologue=False
                lines.append(raw)
            if lines and clean(lines[-1]).strip()=='return;': lines.pop()
            text='\n'.join(lines)
            if re.search(r'\b(?:return|TriggerExecuteWait|WaitFor\w+)\b|^\s*\w+(?:\[\d+\])?\s+\w+\s*[;=]',clean(text),re.M):
                raise ValueError('early return or unsupported helper body')
            for m in reversed(list(re.finditer(r'(?<!\.)\b\w+\b',clean(text)))):
                if m[0] in aliases: text=text[:m.start()]+aliases[m[0]]+text[m.end():]
            # Clear reused frame locals on every iteration of the parent loop.
            for declaration in locals_:
                typ,key=declaration[:-1].split()
                if key in list(aliases.values())[len(params):]:
                    if typ not in ('bool','int','byte','fixed','unit','unitgroup','point','playergroup','string'):
                        raise ValueError('nested local needs an explicit default')
                    default={'bool':'false','int':'0','byte':'0','fixed':'0.0','string':'""'}.get(typ,'null')
                    result.append(key+' = '+default+';')
            result.extend(visit(text,stack+(name,)))
        return result
    pre,marker,actions=body.partition('// Actions')
    if not marker: raise ValueError('custom action section')
    result=visit(actions,())
    return '\n'.join(locals_)+'\n'+pre+marker+'\n'.join(result),sites

def timer_context(actions,code):
    """Save matches for a timer array as bits, never the transient event handle."""
    match=re.search(r'\bEventTimer\(\)\s*==\s*(gv_\w+)\[(\w+)\]((?:\.lv_\w+)*)',clean(actions))
    if not match: return actions,[]
    path=match[1]+'[i0]'+match[3]
    size=next((int(d[0][1]) for v,t,d in fields(clean(code)) if v==path and t=='timer' and len(d)==1),0)
    if not 1<=size<=30: return actions,[]
    init=['uwTimerMask=0;']
    for i in range(size):
        expr=path.replace('[i0]',f'[{i}]')
        init.append(f'if (EventTimer()=={expr}) {{ uwTimerMask=uwTimerMask | (1<<{i}); }}')
    return actions[:match.start()]+f'((uwTimerMask & (1<<{match[2]}))!=0)'+actions[match.end():],init

def wait_worker(name,body,owner,code='',film=False):
    """Build a trigger worker without reevaluating original GUI conditions."""
    if '// Actions' not in body:
        raise ValueError('blocking call or custom prologue')
    pre,actions=body.split('// Actions',1)
    guard=re.match(r'\s*if\s*\(!runActions\)\s*\{\s*return true;\s*\}',actions)
    if not guard: raise ValueError('custom action guard')
    actions=actions[guard.end():]
    timer_init=[]
    if 'EventTimer(' in actions: actions,timer_init=timer_context(actions,code)
    if film:
        actions=instrument(actions)
        actions=re.sub(r'(?m)^([ \t]*)WaitForCutsceneToEnd\(CutsceneLastCreated\(\)\);',r'\1UMSW_EndFilm();',actions)
    if re.search(r'\b(?:testConds|runActions|EventTimer|WaitFor\w+)\b',clean(actions)):
        raise ValueError('unsupported event or blocking action')
    if '// Variable Initialization' in pre:
        declarations,initial=pre.split('// Variable Initialization',1)
        initial=initial.split('// Conditions')[0].strip()
    else:
        declarations,initial=pre.split('// Conditions')[0],''
    if '(' in initial:
        # A dead initializer already ran in the GUI prologue. Never call it twice.
        lhs=re.fullmatch(r'(lv_\w+)\s*=\s*[^;\n]+;',initial)
        first=re.search(r'\b'+lhs[1]+r'\b',clean(actions)) if lhs else None
        if not lhs or (first and not re.match(r'\s*=(?!=)',actions[first.end():])):
            raise ValueError('dynamic local initializer')
        initial=''
    events=[]
    for event,kind in [('EventPlayer','int'),('EventDialogControl','int'),('EventUnit','unit')]:
        if event+'()' in clean(actions):
            var='uw'+event
            actions=actions.replace(event+'()',var)
            events.append((kind,var,event+'()'))
    if re.search(r'\bEvent\w+\(',clean(actions)): raise ValueError('unsupported event context')
    tree,count=wait_tree(actions)
    locals_,data=wait_locals(declarations,initial+'\n'+actions)
    if timer_init:
        locals_.append('int uwTimerMask;')
        data.append(('int','uwTimerMask'))
    for kind,var,expr in events:
        locals_.append(kind+' '+var+';')
        data.append((kind,var))
    counts={}
    fields=[]
    for kind,var in data:
        if var=='uwEventPlayer':kind='player'
        if var=='uwEventDialogControl' or (kind=='int' and re.search(r'\b'+re.escape(var)+r'\s*=\s*uwEventDialogControl\s*;',clean(actions))):
            kind='control'
        counts[kind]=counts.get(kind,0)+1
        fields.append((var,'uwData'+kind+str(counts[kind])))
    lines=[f'// Resume {name} without replaying prior actions.',f'bool UMSW_Run{owner}() {{',
           '    int uwSlot;','    int uwPc;','    fixed uwDelay;']
    def movie_steps(nodes):
        for item in nodes:
            if isinstance(item,str): continue
            head,child=item
            if isinstance(head,int):
                if isinstance(child,tuple): yield head
            else: yield from movie_steps(child)
    movies=list(movie_steps(tree))
    if movies: lines+=['    int uwGeneration;']
    if re.search(r'TriggerExecute\([^\n]+,\s*true\);',clean(actions)):
        lines+=['    int uwEntry=uwEpoch;']
    lines+=['    '+line for line in locals_]
    lines+=['    if (UMS_IsLoading()) { return true; }']
    lines+=[f'    uwSlot=UMSW_Claim({owner});','    if (uwSlot>0) {',
            '        uwPc=uwStep[uwSlot];','        uwDelay=uwDeadline[uwSlot];',
            '        uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;']
    lines += [f'        {v}={a}[uwSlot];' for v,a in fields]
    if movies:
        condition=' || '.join('uwPc=='+str(step) for step in movies)
        lines+=['        if ('+condition+') {','            uwGeneration=uwEpoch;',
                '            if (umsFilmId!=c_cutsceneNone) { WaitForCutsceneToEnd(umsFilmId); }',
                '            if (!UMSW_EndBlock(uwSlot,uwGeneration)) { return true; }','        }',
                '        else if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }']
    else:
        lines+=['        if (!UMSW_Sleep(uwSlot,uwDelay)) { return true; }']
    lines+=['    }','    else {','        uwPc=0;']
    lines+=['        '+line for line in initial.splitlines()+timer_init]
    lines+=[f'        {v}={expr};' for _,v,expr in events]
    lines+=['    }']+render_waits(tree,owner,name,fields)+['    return true;','}']
    return '\n'.join(lines),count,counts



CONTROL_INDEX="""
// Build a fresh lookup at capture and preparation. The bank only sees field keys.
int uwButtonCount;
int[256] uwButtonIds;
string[256] uwButtonKeys;
// Pair a live control with its stable field name and array coordinates.
void UMSW_Track(string key,int id) {
    if (uwButtonCount>=256 || id<=0) { return; }
    uwButtonIds[uwButtonCount]=id;
    uwButtonKeys[uwButtonCount]=key;
    uwButtonCount+=1;
}
// Distinguish an empty handle from a missing binding.
string UMSW_Key(int id) {
    int pos=0;
    if (id<=0) { return "-"; }
    while (pos<uwButtonCount) {
        if (uwButtonIds[pos]==id) { return uwButtonKeys[pos]; }
        pos+=1;
    }
    return "?";
}
// Never send a stale click to an unrelated control in a new game.
int UMSW_Button(string key) {
    int pos=0;
    if (key=="-") { return 0; }
    while (pos<uwButtonCount) {
        if (uwButtonKeys[pos]==key) { return uwButtonIds[pos]; }
        pos+=1;
    }
    return -1;
}
"""

def frame_io(workers,skipped):
    """Emit storage sized by the largest set of live variables, not the whole map."""
    widths={}
    by_kind={}
    for owner,(name,worker,count,counts) in workers.items():
        for kind,n in counts.items():
            widths[kind]=max(n,widths.get(kind,0))
            by_kind.setdefault(kind,[]).append((owner,n))
    digest=hashlib.sha256(repr(workers).encode()).hexdigest()[:16]
    lines=[WAIT_RUNTIME,'trigger[513] uwMap;','int[513] uwLimit;']
    if 'control' in widths: lines.append(CONTROL_INDEX)
    for kind,n in widths.items():
        for j in range(1,n+1):
            lines.append(f'{"int" if kind in ("player","control") else kind}[129] uwData{kind}{j};')
    lines+=['// Copy the live typed fields for one invocation.',
            'void UMSW_Fields(int i,string key,bool save) {','    string k;','    int p;','    int mask;']
    for kind,n in widths.items():
        for j in range(1,n+1):
            v=f'uwData{kind}{j}[i]'
            cond=' || '.join('uwOwner[i]=='+str(o) for o,m in by_kind[kind] if m>=j)
            lines += [f'    if ({cond}) {{',f'        k=key+"{kind}{j}";']
            if kind=='playergroup':
                save=f'mask=0; p=0; while (p<c_maxPlayers) {{ if ({v}!=null && PlayerGroupHasPlayer({v},p)) {{ mask=mask | (1<<p); }} p+=1; }} UMS_SaveInt(k,mask);'
                load=f'mask=UMS_LoadInt(k); {v}=PlayerGroupEmpty(); p=0; while (p<c_maxPlayers) {{ if ((mask & (1<<p))!=0) {{ PlayerGroupAdd({v},UMS_GetMappedPlayer(p)); }} p+=1; }}'
            elif kind in ('point','unitgroup'):
                typ=TYPES[kind]
                save=f'UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ UMS_Save{typ}(k,{v}); }}'
                load=f'if (UMS_LoadBool(k)) {{ {v}=UMS_Load{typ}(k); }} else {{ {v}=null; }}'
            elif kind=='control':
                save=f'UMS_SaveString(k,UMSW_Key({v}));'
                load=f'{v}=UMSW_Button(UMS_LoadString(k)); if ({v}<0) {{ uwOwner[i]=0; }}'
            elif kind=='player':
                save=f'UMS_SaveInt(k,{v});'
                load=f'{v}=UMS_GetMappedPlayer(UMS_LoadInt(k));'
            else:
                typ=TYPES[kind]
                save=f'UMS_Save{typ}(k,{v});'
                load=f'{v}=UMS_Load{typ}(k);'
            lines += ['        if (save) { '+save+' }','        else { '+load+' }','    }']
    lines.append('}')
    lines.append(r"""
// Store the remaining game time, never an absolute deadline from the old session.
bool UMSW_Save(bool testConds,bool runActions) {
    int i=1;
    int n=0;
    string k;
    fixed left;
    if (!runActions) { return true; }
    UMS_SaveString("UW18Schema","@schema");
    while (i<=128) {
        if (UMSW_Alive(i)) {
            n+=1;
            k="UW18_"+IntToString(n)+"_";
            left=uwDeadline[i];
            if (!uwPending[i]) { left-=GameGetMissionTime(); }
            if (left<0.0) { left=0.0; }
            UMS_SaveInt(k+"owner",uwOwner[i]);
            UMS_SaveInt(k+"step",uwStep[i]);
            UMS_SaveReal(k+"left",left);
            UMSW_Fields(i,k,true);
        }
        i+=1;
    }
    UMS_SaveInt("UW18Count",n);
    UMS_SaveInt("UW18Overflow",uwOverflow);
    return true;
}

// Advance the epoch only after successful world reconstruction.
bool UMSW_Load(bool testConds,bool runActions) {
    int i=1;
    int n;
    int owner;
    int step;
    string k;
    if (!runActions) { return true; }
    uwEpoch+=1;
    uwStarted=0;
    uwRestored=0;
    uwOverflow=UMS_LoadInt("UW18Overflow");
    n=UMS_LoadInt("UW18Count");
    if (UMS_LoadString("UW18Schema")!="@schema" || n<0 || n>128) { n=0; uwOverflow+=1; }
    while (i<=128) {
        uwPending[i]=false;
        uwOwner[i]=0;
        if (i<=n) {
            k="UW18_"+IntToString(i)+"_";
            owner=UMS_LoadInt(k+"owner");
            step=UMS_LoadInt(k+"step");
            if (owner>0 && owner<=512 && step>0 && step<=uwLimit[owner] && uwMap[owner]!=null) {
                uwOwner[i]=owner;
                uwStep[i]=step;
                uwTrigger[i]=uwMap[owner];
                uwDeadline[i]=UMS_LoadReal(k+"left");
                UMSW_Fields(i,k,false);
                if (uwOwner[i]>0) { uwPending[i]=true; uwRestored+=1; }
                else { uwOverflow+=1; }
            }
            else { uwOverflow+=1; }
        }
        i+=1;
    }
    return true;
}

// Use the original trigger so map-side Stop Trigger still owns its wait.
bool UMSW_Launch(bool testConds,bool runActions) {
    int i=1;
    if (!runActions) { return true; }
    while (i<=128) {
        if (uwPending[i]) { TriggerExecute(uwTrigger[i],false,false); }
        i+=1;
    }
    return true;
}

// Install these hooks after map variables have been bound.
void UMSW_Install() {
    UMS_OnBeforeSave(TriggerCreate("UMSW_Save"));
    UMS_OnWorldRestored(TriggerCreate("UMSW_Load"));
    UMS_OnLoaded(TriggerCreate("UMSW_Launch"));
""".replace('@schema',digest))
    for owner,(name,worker,count,counts) in workers.items():
        lines.append(f'    uwMap[{owner}]={name}; uwLimit[{owner}]={count};')
    lines+=['}',*(value[1] for value in workers.values())]
    report='DataTableSetString(true,"UMS.WaitReport","Expanded waits    "+IntToString(uwStarted)+" / "+IntToString(uwRestored)+"     Skipped sites    '+str(skipped)+'     Issues    "+IntToString(uwOverflow));'
    return '\n'.join(lines).replace('uwStarted+=1;','uwStarted+=1;\n            '+report).replace('    return true;\n}\n\n// Use the original','    '+report+'\n    return true;\n}\n\n// Use the original')

def guard_waits(root,node,body):
    """Keep the original GUI flow, cancelling a stale invocation at its next direct Wait."""
    steps=[]
    calls={e.get('Id'):e for e in root.findall("Element[@Type='FunctionCall']")}
    def walk(e,depth=0):
        if depth>64: raise ValueError('cyclic GUI calls')
        for ref in e:
            if ref.get('Type')!='FunctionCall' or ref.get('Library'): continue
            action=calls.get(ref.get('Id'))
            if action is None or action.find('Disabled') is not None: continue
            if action.find("FunctionDef[@Library='Ntve'][@Id='00000242']") is not None:
                steps.append(action)
            else: walk(action,depth+1)
    walk(node)
    matches=list(re.finditer(r'(?m)^[ \t]*Wait\(([^;\n]+),\s*(c_timeGame|c_timeReal)\);[ \t]*$',clean(body)))
    if not steps or len(matches)!=len(steps) or len({id(e) for e in steps})!=len(steps):
        return body,0
    if any(re.search(r'\bauto\w+|["{}]',body[m.start():m.end()]) for m in matches):
        return body,0
    for action,m in reversed(list(zip(steps,matches))):
        statement=f'if (!UMSW_Guard({m[1]}, {m[2]})) {{ return true; }}'
        branch=action.find('SubFunctionType')
        for child in list(action): action.remove(child)
        ET.SubElement(action,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
        if branch is not None: action.append(branch)
        ET.SubElement(action,'ScriptCode').text=block(statement)
        body=body[:m.start()]+'    '+statement+body[m.end():]
    return body,len(steps)

GUARD_RUNTIME="""
// An unsupported wait can exit safely, but it has no restorable stack.
bool UMSW_Guard(fixed delay,int clock) {
    int epoch=uwEpoch;
    Wait(delay,clock);
    while (epoch==uwEpoch && (UMS_IsLoading() || UMS_IsSaving())) { Wait(0.0625,c_timeReal); }
    return epoch==uwEpoch;
}
"""

def expand_waits(root,code,cinema=False):
    """Replace supported trigger actions only in the generated components copy."""
    pin_fields(root,code)
    order=gui_order(root)
    names=re.findall(r'^trigger\s+(gt_\w+)\s*;',clean(code),re.M)
    if len(names)!=len(order) or len(names)!=len(set(names)):
        raise ValueError('GUI order differs from generated trigger declarations. Re-export a clean map.')
    if len(names)>512: raise ValueError('Expanded supports 512 map triggers.')
    nodes=dict(zip(names,order))
    helpers=helper_graph(code)
    workers={}
    guarded=0
    skipped=0
    report=[]
    pattern=r'^bool (gt_\w+)_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}'
    matches=list(re.finditer(pattern,code,re.M|re.S))
    if [m[1] for m in matches]!=names:
        raise ValueError('Expected editor-generated trigger functions in declaration order.')
    patches=[]
    present={e.get('Id') for e in root.findall('Element')}
    for owner,m in enumerate(matches,1):
        name,body=m.groups()
        count=len(re.findall(r'\bWait\s*\(',clean(body)))
        nested=set(re.findall(r'\b(gf_\w+)\s*\(',clean(body))) & helpers.keys()
        cinema_count=len(re.findall(r'\b(?:UMS_FilmCampaign\(|WaitForCutsceneToEnd\(CutsceneLastCreated\(\)\))',clean(body))) if cinema else 0
        if not count and not nested and not cinema_count: continue
        node=nodes[name]
        try:
            if 'libA55E0401_gf_LoadUMS(' in body: raise ValueError('initialization trigger')
            expanded,chain=flatten_calls(body,helpers) if nested else (body,[])
            count=len(re.findall(r'\bWait\s*\(',clean(expanded)))
            worker,num,counts=wait_worker(name,expanded,owner,code,cinema)
            for target,depth in chain:
                report.append(f'InlinedCall\t{depth}\t{name} -> {target}')
            if num!=count+cinema_count: raise ValueError('unmatched waits')
        except ValueError as exc:
            skipped+=count+cinema_count
            guarded_body,n=guard_waits(root,node,body) if 'LoadUMS(' not in body else (body,0)
            if n:
                patches.append((m.start(2),m.end(2),guarded_body))
                guarded+=n
                report.append(f'GuardedWait\t{n}\t{name} (cancel only)')
            if count+cinema_count>n or nested:
                report.append(f'NativeWait\t{count+cinema_count-n}\t{name} ({exc})')
            continue
        uid=f'{0xAB180000+owner:08X}'
        if uid in present: raise ValueError('Wait action ID collision.')
        for act in node.findall('Action'): node.remove(act)
        ET.SubElement(node,'Action',Type='FunctionCall',Id=uid)
        call=ET.SubElement(root,'Element',Type='FunctionCall',Id=uid)
        ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
        ET.SubElement(call,'ScriptCode').text=block(f'UMSW_Run{owner}();')
        pos=m.start(2)+body.index('// Actions')
        patches.append((pos,m.end(2),f'// Actions\n    if (!runActions) {{ return true; }}\n    UMSW_Run{owner}();\n    return true;\n'))
        workers[owner]=(name,worker,num,counts)
        if cinema_count: report.append(f'FilmContinuation\t{cinema_count}\t{name}')
        if count: report.append(f'ResumableWait\t{count}\t{name}')
    for m in re.finditer(r'^\w+ (gf_\w+)\s*\([^\n]*\)\s*\{(.*?)^\}',code,re.M|re.S):
        n=len(re.findall(r'\bWait\s*\(',clean(m[2])))
        if n and len(re.findall(r'\b'+m[1]+r'\s*\(',clean(code)))<=2 and re.search(r'\b'+m[1]+r'\s*\([^;{}]*\);',clean(code[:m.start()])):
            report.append(f'UnusedHelper\t{n}\t{m[1]} (no direct calls)')
        elif n:
            report.append(f'NativeWait\t{n}\t{m[1]} (function call stack)')
            skipped+=n
    for start,end,patch in reversed(patches): code=code[:start]+patch+code[end:]
    for lib in re.finditer(r'^bool (lib\w+_gt_\w+)_Func\s*\([^;\n]*\)\s*\{(.*?)^\}',code,re.M|re.S):
        n=len(re.findall(r'\bWait\s*\(',clean(lib[2])))
        if n:
            skipped+=n
            report.append(f'LibraryWait\t{n}\t{lib[1]} (outside map triggers)')
    if not workers and not guarded: return code,'','\n'.join(report)+'\n'
    runtime=frame_io(workers,skipped)+(GUARD_RUNTIME if guarded else '')
    return code,runtime,'\n'.join(report)+'\n'

def prune_actions(root):
    """Remove detached action trees that make SC2 mark a clean copy dirty on open."""
    ephemeral={'FunctionCall','Param','Comment'}
    nodes={(e.get('Type'),e.get('Id')):e for e in root.findall('Element')}
    pending=[root.find('Root')]+[n for (kind,_),n in nodes.items() if kind not in ephemeral]
    used=set()
    while pending:
        parent=pending.pop()
        for ref in parent.iter():
            if ref is parent or ref.get('Library'): continue
            key=(ref.get('Type'),ref.get('Id'))
            if key[0] in ephemeral and key in nodes and key not in used:
                used.add(key)
                pending.append(nodes[key])
    stale=[e for key,e in nodes.items() if key[0] in ephemeral and key not in used]
    if stale:
        removed=set(stale)
        root[:]=[e for e in root if e not in removed]
    return len(stale)

def bind_events(root,code):
    """Own only direct map custom registrations whose target and handle are stable."""
    pattern=(r'(?m)^[ \t]*TriggerAddEvent(Timer|DialogControl)\(\s*(gt_\w+)\s*,'
             r'\s*([^;\n]+?)\s*\);[ \t]*$')
    source=clean(code)
    available={s[0] for s in fields(source) if s[1]=='trigger'}
    by_call={}
    for e in root.findall("Element[@Type='FunctionCall']/ScriptCode"):
        for m in re.finditer(pattern,clean(e.text or '')):
            by_call.setdefault(m.groups(),[]).append((e,m))
    matches=list(re.finditer(pattern,source))
    helpers=[]
    forwards=set()
    report=[]
    io=[]
    patches=[]
    for m in matches:
        kind,target,args=m.groups()
        nodes=by_call.get(m.groups(),[])
        if not nodes: continue
        parts=arguments(args)
        timer=kind=='Timer'
        handle=parts[0] if timer else parts[1] if len(parts)==3 else ''
        valid=bool(re.fullmatch(r'gv_\w+(?:\.lv_\w+|\[\d+\])*',handle))
        if not timer:
            valid=valid and bool(re.fullmatch(r'c_playerAny|\d+',parts[0])) and bool(re.fullmatch(r'c_triggerControlEventType\w+',parts[2]))
        if (len(nodes)!=1 or sum(x.groups()==m.groups() for x in matches)!=1 or
            not valid or target not in available or (timer and len(parts)!=1) or
            not re.search(r'^bool '+target+r'_Func\s*\(bool testConds,\s*bool runActions\)',source,re.M) or
            re.search(r'\bTriggerDestroy\s*\(\s*'+target+r'\s*\)',source) or
            (not timer and re.search(r'\bDialog(?:Control)?Destroy(?:All)?\s*\(',source))):
            report.append('NativeEvent\t'+kind+'\t'+target+' (unsafe or ambiguous registration)')
            continue
        index=len(helpers)+1
        key='UE20'+hashlib.sha256(repr(m.groups()).encode()).hexdigest()[:12]
        label=f'UMSE_{index}'
        forwards.add(f'bool {target}_Func(bool testConds,bool runActions);')
        # A proxy preserves native event accessors. Disable it before replacing the binding.
        helpers.append(f"""
trigger {label}Proxy;
// Forward native event parameters only while the map endpoint is enabled.
bool {label}Event(bool testConds,bool runActions) {{
    if (UMS_IsLoading() || !TriggerIsEnabled({target})) {{ return false; }}
    return {target}_Func(testConds,runActions);
}}
// Only this adapter-owned listener can be removed or recreated.
void {label}Bind(bool enabled) {{
    if ({label}Proxy!=null) {{
        TriggerDestroy({label}Proxy);
        {label}Proxy=null;
    }}
    if (enabled && {target}!=null && {handle}{'!=null' if timer else '>0'}) {{
        {label}Proxy=TriggerCreate("{label}Event");
        TriggerAddEvent{kind}({label}Proxy,{args});
    }}
}}
""")
        io.append(f'    if (save) {{ UMS_SaveBool("{key}",{label}Proxy!=null); }} else {{ {label}Bind(UMS_LoadBool("{key}")); }}')
        line=label+'Bind(true);'
        e,original=nodes[0]
        patches.append((m.start(),m.end(),'    '+line,e,original,line))
        report.append('BoundEvent\t'+kind+'\t'+target+' via '+handle)
    for start,end,line,_,_,_ in reversed(patches): code=code[:start]+line+code[end:]
    for _,_,_,e,m,line in sorted(patches,key=lambda x:-x[4].start()):
        e.text=e.text[:m.start()]+'    '+line+e.text[m.end():]
    if not helpers: return code,'',''.join(x+'\n' for x in report)
    definitions='\n'.join(sorted(forwards)+helpers)+"""
// Rebind listeners once the mission has recovered its variables and controls.
void UMSE_IO(bool save) {
"""+'\n'.join(io)+'\n}\n'
    return code,definitions,'\n'.join(report)+'\n'

def expand(source,target,dialogs=(),controls=(),verify=None,keep=False,expanded=False):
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
    code,films=local_films(root,code)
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
    cinema=cinema or bool(films) or (expanded and 'WaitForCutsceneToEnd(CutsceneLastCreated());' in code)
    adapter,review=generate(code,dialogs,controls,read(verify) if verify else None,cinema)
    if films:
        adapter=adapter.replace(CINEMA,CINEMA+LOCAL_FILM)
        review+=f'TrackedPlayback\tCampaign\t{films} calls\n'
    runtime=''
    events=''
    if expanded:
        code,events,event_report=bind_events(root,code)
        review+=event_report
        if events:
            adapter=adapter.replace('UMS_AutoRefresh(); UMS_AutoSave();','UMS_AutoRefresh(); UMS_AutoSave(); UMSE_IO(true);')
            adapter=adapter.replace('UMS_AutoRestore(); }','UMS_AutoRestore(); UMSE_IO(false); }')
        code,runtime,wait_report=expand_waits(root,code,cinema)
        review+=wait_report
        if runtime:
            adapter=adapter.replace('    umsAutoBound = true;', '    umsAutoBound = true;\n    UMSW_Install();')
    trigger,load=actions[0]
    trigger.insert(list(trigger).index(load)+1,ET.Element('Action',Type='FunctionCall',Id='AB170001'))
    root.find('Root').insert(0,ET.Element('Item',Type='CustomScript',Id='AB170000'))
    script=ET.SubElement(root,'Element',Type='CustomScript',Id='AB170000')
    if 'void UMSW_Track(' in runtime:
        adapter=re.sub(r'(void UMS_AutoRefresh\(\) \{\n(?:    (?:int|string) \w+;\n|\n)*)',r'\1    uwButtonCount=0;\n',adapter)
        adapter=re.sub(r'UMS_RegisterControl\(k,([^\n;]+)\);',r'UMS_RegisterControl(k,\1); UMSW_Track(k,\1);',adapter)
    if events: runtime=events+runtime
    if runtime:
        # Keep cinematic helpers before the workers that reference them.
        film=(CINEMA+(LOCAL_FILM if films else "")) if cinema else ""
        gui=film+'\n'+runtime+'\n'+adapter.replace(film,'')
        at=re.search(r'^bool gt_\w+_Func\s*\([^;\n]*\)\s*\{',code,re.M).start()
        code=code[:at]+runtime+'\n'+code[at:]
    else: gui=adapter
    ET.SubElement(script,'ScriptCode').text=block(gui)
    call=ET.SubElement(root,'Element',Type='FunctionCall',Id='AB170001')
    ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
    ET.SubElement(call,'ScriptCode').text=block('UMS_BindScenario();')
    mark=re.search(init,clean(code),re.M).end()
    code=code[:mark]+'\n    UMS_BindScenario();'+code[mark:]
    starts=list(re.finditer(r'^\w+\s+\w+\s*\([^;\n]*\)\s*\{',clean(code[:mark]),re.M))
    if not starts: raise ValueError('Cannot find the initialization function.')
    at=starts[-1].start()
    if cinema:
        adapter=adapter.replace(CINEMA+(LOCAL_FILM if films else ""), "")
        code=code[:at]+adapter+code[at:]
        # An embedded UMS library must be declared before its consumers.
        library_end=code.find('void libA55E0401_InitLib (')
        at=next(m.start() for m in starts if m.start()>library_end)
        adapter=CINEMA+(LOCAL_FILM if films else "")
    code=code[:at]+adapter+'\n'+code[at:]
    if expanded or films:
        review+=f'Cleanup\tDetached GUI nodes\t{prune_actions(root)}\n'
    target.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        out=Path(temp)/target.name
        shutil.copytree(source,out)
        # Standalone installation. Preserve every bank owned by the map itself.
        banks=out/'BankList.xml'
        bank_root=ET.parse(banks).getroot() if banks.exists() else ET.Element('BankList')
        for bank_name in ('UniversalMultiSave','UniversalMultiSaveB'):
            for slot in range(1,16):
                if bank_root.find(f"Bank[@Name='{bank_name}'][@Player='{slot}']") is None:
                    ET.SubElement(bank_root,'Bank',Name=bank_name,Player=str(slot))
        ET.indent(bank_root,space='    ')
        ET.ElementTree(bank_root).write(banks,encoding='utf-8',xml_declaration=True)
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
    parser.add_argument('--expanded',action='store_true',help='Compile supported trigger waits into resumable actions')
    args=parser.parse_args()
    try:
        if args.source.suffix.lower()=='.galaxy':
            if args.retain_ui or args.expanded: parser.error('Expanded and UI retention require components')
            bind(args.source,args.destination or args.source.with_name('Scenario.galaxy'),args.dialog,args.control,args.verify_export)
        else:
            expand(args.source,args.destination or args.source.with_name(args.source.stem+'_UMS.SC2Map'),
                   args.dialog,args.control,args.verify_export,args.retain_ui,args.expanded)
    except (OSError,ValueError,ET.ParseError) as error:
        parser.error(str(error))
