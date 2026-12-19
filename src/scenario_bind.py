"""UMS 0.26. Expand a clean components map or generate a standalone Galaxy adapter."""
import argparse
import hashlib
import re
import shutil
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path


PLAYER_SLOTS=range(1,16)

def player_slots(source, override=None):
    """Read the User rows from the v39 MapInfo stream, leaving the map untouched."""
    if override is not None:
        slots=tuple(sorted(set(override)))
        if not slots or any(n not in PLAYER_SLOTS for n in slots):
            raise ValueError('Specify human slots from 1 to 15.')
        return slots
    import struct
    path=source/'MapInfo'
    if not path.is_file():
        raise ValueError('Missing MapInfo. Specify human slots with --players 1,2.')
    data=path.read_bytes()
    pos=24
    def take(n):
        nonlocal pos
        start=pos
        pos+=n
        if pos>len(data): raise ValueError('Truncated MapInfo.')
        return data[start:pos]
    def u32(): return int.from_bytes(take(4),'little')
    def string(): take(data.index(0,pos)-pos+1)
    def short(): take(int.from_bytes(take(2),'little'))
    try:
        if data[:8]!=b'IpaM'+struct.pack('<I',39): raise ValueError('Unsupported MapInfo version.')
        for _ in range(2):
            mode=u32()
            if mode>2: raise ValueError('Invalid MapInfo mode.')
            if mode==2: string()
        string(); string(); take(8); string(); string()
        take(24); string(); short(); take(24); string(); short(); short()
        take(4+20+1)
        authors=u32()
        if authors>999: raise ValueError('Invalid author count.')
        for _ in range(authors): string(); take(12)
        short()
        count=u32()
        if not 1<=count<=16: raise ValueError('Invalid player count.')
        seats={}
        for _ in range(count):
            seat=take(1)[0]
            role=u32()
            if role>4 or seat>16 or seat in seats: raise ValueError('Invalid player table.')
            seats[seat]=role
            take(4); string(); take(12); string()
        return player_slots(source,[n for n,role in seats.items() if role==1])
    except ValueError as exc:
        raise ValueError(f'{exc} Confirm the human slots with --players 1,2.') from exc

def bank_names(map_id):
    """Match ums_bankFile byte for byte. SC2 preloads require literal names."""
    if not re.fullmatch(r'[A-Za-z0-9_]{1,48}',map_id):
        raise ValueError('Choose a literal map ID of 1–48 letters, digits or underscores.')
    base='UMS'+map_id.replace('0','00').replace('_','0X')
    return base+'A',base+'B'

def register_banks(root,map_id,slots=PLAYER_SLOTS):
    """Replace only UMS-owned preloads. Preserve campaign-specific banks."""
    names=bank_names(map_id)
    for entry in list(root.findall('Bank')):
        if entry.get('Name') in (*names,'UniversalMultiSave','UniversalMultiSaveB'):
            root.remove(entry)
    for slot in slots:
        for name in names:
            ET.SubElement(root,'Bank',Name=name,Player=str(slot))

def literal_preloads(root,trigger,load,map_id,slots=PLAYER_SLOTS):
    """Create an editable map-owned preload helper so saving in SC2 preserves BankList."""
    names=bank_names(map_id)
    # Maps such as the demo may already preload all slots directly in this trigger.
    nodes={e.get('Id'):e for e in root.findall('Element') if e.get('Type') in ('Param','FunctionCall')}
    existing=[]
    for action in trigger.findall('Action'):
        call=nodes.get(action.get('Id'))
        if call is None or call.find("FunctionDef[@Library='Ntve'][@Id='7D278C76']") is None: continue
        args=call.findall('Parameter')
        if len(args)!=2 or any(a.get('Id') not in nodes for a in args): continue
        name,slot=(nodes[a.get('Id')].findtext('Value') for a in args)
        if name in names and slot and slot.isdigit(): existing.append((name,int(slot)))
    required={(name,p) for name in names for p in slots}
    if set(existing)==required and len(existing)==len(required): return
    if existing: raise ValueError('Remove partial or duplicate map bank preloads before generating the copy.')
    helper='AB220000'
    used={e.get('Id') for e in root.findall('Element')}
    serial=0
    def add(kind):
        nonlocal serial
        uid=f'{0xAB220000+serial:08X}'
        serial+=1
        if uid in used:
            raise ValueError('Preload ID collision. Start from the original map.')
        return ET.SubElement(root,'Element',Type=kind,Id=uid)
    fn=add('FunctionDef')
    ET.SubElement(fn,'Identifier').text='UMSMapBanks'
    ET.SubElement(fn,'FlagAction')
    root.find('Root').insert(0,ET.Element('Item',Type='FunctionDef',Id=helper))
    for name in names:
        for slot in slots:
            call=add('FunctionCall')
            ET.SubElement(fn,'FunctionCall',Type='FunctionCall',Id=call.get('Id'))
            ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='7D278C76')
            for key,kind,value in [('437A2BAF','string',name),('6B3940B7','int',str(slot))]:
                arg=add('Param')
                ET.SubElement(call,'Parameter',Type='Param',Id=arg.get('Id'))
                ET.SubElement(arg,'ParameterDef',Type='ParamDef',Library='Ntve',Id=key)
                ET.SubElement(arg,'Value').text=value
                ET.SubElement(arg,'ValueType',Type=kind)
    call=add('FunctionCall')
    ET.SubElement(call,'FunctionDef',Type='FunctionDef',Id=helper)
    trigger.insert(list(trigger).index(load),ET.Element('Action',Type='FunctionCall',Id=call.get('Id')))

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

# Wave membership is stored through UMS unit references. Never save a wave handle.
AI_WAVES=r"""
// Walk each computer's units once and store each wave only once.
void UMSA_CaptureWaves(int player,string prefix) {
    unitgroup pool=UnitGroup(null,player,RegionEntireMap(),UnitFilter(0,0,0,0),0);
    unitgroup seen=UnitGroupEmpty();
    unitgroup members;
    unit u;
    wave w;
    point goal;
    string key;
    int i=UnitGroupCount(pool,c_unitCountAll);
    int count=0;
    int main=AIGetMainTown(player);
    if (main>=0 && main<c_townMax && AIGetTownState(player,main)==c_townStateEstablished) {
        UMS_SaveInt(prefix+"town",main+1);
        UMS_SavePoint(prefix+"home",AIGetTownLocation(player,main));
    }
    while (i>0) {
        u=UnitGroupUnit(pool,i);
        if (u!=null && UnitIsAlive(u) && !UnitGroupHasUnit(seen,u)) {
            w=AIUnitGetWave(u);
            if (w!=null) {
                members=AIWaveGetUnits(w);
                if (members!=null && UnitGroupCount(members,c_unitCountAll)>0) {
                    UnitGroupAddUnitGroup(seen,members);
                    count+=1;
                    key=prefix+IntToString(count);
                    UMS_SaveGroup(key,members);
                    UMS_SaveInt(key+"size",UnitGroupCount(members,c_unitCountAll));
                    UMS_SaveInt(key+"state",AIWaveState(w));
                    goal=AIWaveGoal(w);
                    if (goal!=null) { UMS_SavePoint(key+"goal",goal); }
                }
            }
        }
        i-=1;
        if (i>0 && i%128==0) { Wait(0.0625,c_timeReal); }
    }
    UMS_SaveInt(prefix+"n",count);
}

// Confirm that all surviving members agree on a single, uncontaminated live wave.
// A missing or ambiguous cohort keeps its restored unit orders.
bool UMSA_Rejoin(int player,string key,bool allowOrders) {
    unitgroup saved=UMS_LoadGroup(key);
    unitgroup current;
    unit u;
    wave w=null;
    wave other;
    int i=UnitGroupCount(saved,c_unitCountAll);
    int state=UMS_LoadInt(key+"state");
    point goal;
    point now;
    if (i<=0 || i!=UMS_LoadInt(key+"size")) { return false; }
    if (state!=c_waveStateAttack && state!=c_waveStateDefend) { return false; }
    goal=UMS_LoadPoint(key+"goal");
    if (goal==null) { return false; }
    while (i>0) {
        u=UnitGroupUnit(saved,i);
        if (u==null || !UnitIsAlive(u) || UnitGetOwner(u)!=player) { return false; }
        other=AIUnitGetWave(u);
        if (other!=null) {
            if (w!=null && w!=other) { return false; }
            w=other;
        }
        else if (!allowOrders || AIIsNotUsableInWaves(u)) { return false; }
        i-=1;
    }
    if (w==null) { return false; }
    current=AIWaveGetUnits(w);
    if (current==null) { return false; }
    i=UnitGroupCount(current,c_unitCountAll);
    while (i>0) {
        if (!UnitGroupHasUnit(saved,UnitGroupUnit(current,i))) { return false; }
        i-=1;
    }
    i=UnitGroupCount(saved,c_unitCountAll);
    while (i>0) {
        u=UnitGroupUnit(saved,i);
        if (AIUnitGetWave(u)==null) { AIWaveAddUnit(w,u); }
        if (AIUnitGetWave(u)!=w) { return false; }
        i-=1;
    }
    // Preserve native targets when the live order already agrees.
    now=AIWaveGoal(w);
    if (AIWaveState(w)==state && now!=null && DistanceBetweenPoints(now,goal)<=0.25) { return true; }
    if (!allowOrders) { return false; }
    AIWaveSetType(w,state,AIWaveTargetPoint(goal));
    now=AIWaveGoal(w);
    return AIWaveState(w)==state && now!=null && DistanceBetweenPoints(now,goal)<=0.25;
}

// Reopen a recorded campaign controller once, without rerunning the map initializer.
void UMSA_Waves(bool save) {
    int p=1;
    int main;
    int count;
    int checked=0;
    int total=0;
    int computers=0;
    int matched=0;
    bool allowOrders=UMS_GetRestoreMode()>0;
    point home;
    string prefix;
    while (p<c_maxPlayers) {
        prefix="AI21_"+IntToString(p)+"_";
        if (save && PlayerType(p)==c_playerTypeComputer && PlayerStatus(p)==c_playerStatusActive && AIIsCampaign(p)) {
            UMS_SaveBool(prefix+"on",true);
            UMSA_CaptureWaves(p,prefix);
        }
        else if (!save && UMS_LoadBool(prefix+"on")) {
            computers+=1;
            count=UMS_LoadInt(prefix+"n");
            total+=count;
            if (PlayerType(p)==c_playerTypeComputer && PlayerStatus(p)==c_playerStatusActive) {
                if (allowOrders && !AIIsCampaign(p)) { AICampaignStart(p); }
                if (AIIsCampaign(p)) {
                    matched+=1;
                    main=UMS_LoadInt(prefix+"town")-1;
                    if (allowOrders && main>=0 && main<c_townMax && AIGetTownState(p,main)==c_townStateEstablished && AIGetMainTown(p)!=main) {
                        home=UMS_LoadPoint(prefix+"home");
                        if (home!=null && DistanceBetweenPoints(home,AIGetTownLocation(p,main))<=0.25) { AISetMainTown(p,main); }
                    }
                    while (count>0 && count<=8192) {
                        if (UMSA_Rejoin(p,prefix+IntToString(count),allowOrders)) { checked+=1; }
                        count-=1;
                        if (count>0 && count%16==0) { Wait(0.0625,c_timeReal); }
                    }
                }
            }
        }
        p+=1;
    }
    if (!save) {
        DataTableSetString(true,"UMS.AIReport","Campaign AI   "+IntToString(matched)+" / "+IntToString(computers)+"    Wave goals   "+IntToString(checked)+" / "+IntToString(total));
    }
}
"""

def layout_recipes(source):
    """Recognize immutable XML paths only. Never create a missing stock panel."""
    candidates={}
    pattern=(r'\bDialogControlHookupStandard\(\s*(c_triggerControlType\w+)\s*,\s*'
             r'("[a-zA-Z0-9_/$.:@ -]+")\s*\);\s*(gv_\w+(?:\.\w+)*)\s*=\s*DialogControlLastCreated\(\);')
    mask=clean(source)
    for m in re.finditer(pattern,source):
        if not mask.startswith('DialogControlHookupStandard',m.start()): continue
        candidates.setdefault(m[3],set()).add((m[1],m[2]))
    return {path:next(iter(keys)) for path,keys in candidates.items() if len(keys)==1}

def named_variables(source, root):
    """Distinguish a real multiword GUI label from a random 16-letter symbol."""
    ids={node.get("Id") for node in root.findall("Element[@Type='Variable']")}
    labels={}
    for path in source.glob("*.SC2Data/LocalizedData/TriggerStrings.txt"):
        for line in read(path).splitlines():
            match=re.fullmatch(r"Variable/Name/([0-9A-Fa-f]{8})=([A-Za-z]+(?: +[A-Za-z]+)+)",line)
            if match and match[1] in ids:
                key=match[2].replace(" ","").lower()
                if len(key)==16:
                    labels.setdefault(key,set()).add(match[1])
    return {name for name,ids in labels.items() if len(ids)==1}


def generate(source,dialogs,controls,reference=None,cinema=False,expanded=False,named=()):
    """Emit only bindings recognized in this map and list every skipped field."""
    code=clean(source)
    if re.search(r'\bUMS_(?:BindScenario|AutoBind)\s*\(',code):
        raise ValueError('Start from the clean map, without prior bindings.')
    frames=layout_recipes(source) if expanded else {}
    windows=window_templates(source) if expanded else {}
    builders=dialog_templates(source) if expanded else {}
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
        # Independent exports take precedence over a display-name match.
        anonymous=any(kind=="gt" or name not in named
                      for kind,name in re.findall(r'\b(gv|lv|gt)_([a-z]{16})\b',path))
        if (other is not None and other.get(path)!=(t,loops)) or (other is None and anonymous):
            report.append(f'Unstable\t{t}\t{path}\tDeclaration changed or name is unstable')
            continue
        if t=='int':
            t=hints.get(shape(path),t)
            for name in list(manual):
                if shape(name)==shape(path):
                    t=manual.pop(name)
        if t in {'Ping','TimerWindow','Objective'} and (shape(path) in destroyed or t in destroyed_all) and not (t=='TimerWindow' and windows.get(shape(path)) and t not in destroyed_all):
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
            mode,reason='Partial','Tracked scene slot, estimated cursor or named bookmark'
        else:
            mode,reason='Unsupported','No safe value decoder or live handle binding'
        if expanded and t=='timer': reason='Observed start, clock and period. Unobserved timers retain pause only.'
        if t=='TimerWindow' and windows.get(shape(path)): reason='Generated builder and per-player visibility'
        if t=='Dialog' and path in builders: reason='UI-only builder and live controls'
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
    ai=bool(re.search(r'\b(?:AICampaignStart|AISetDifficulty|AISetAPM|AIAttackWaveSend|AIWaveSend)\s*\(',code))
    if ai:
        lines.append(AI_STATE+AI_WAVES)
        report.append('CampaignAI\t36\tPublic options on active campaign computers')
    if cinema:
        lines.append(CINEMA)
    if expanded:
        for path,body in builders.items():
            lines.append('// Rebuild the window without replaying scenario actions.\nvoid UMSX_UI'+binding_key(path,'Dialog')+'() {'+body+'\n}')
    for action in (['Refresh','Save','Restore','Prepare'] if expanded else ['Refresh','Save','Restore']):
        save=action=='Save'
        lines+=['// '+dict(Refresh='Refresh handles created by late map events.',Save='Write supported map globals.',Restore='Apply values after world objects exist.',Prepare='Bind new live handles before applying the snapshot.')[action],
                'void UMS_Auto'+action+'() {','    string k;','    int p;','    int mask;']
        lines+=['    int i%d;'%i for i in range(max((len(a) for _,_,a in rows),default=0))]
        if action=='Save':
            lines.append(f'    UMS_SaveString("Bindings19","{schema}");')
        if action=='Restore':
            lines.append(f'    if (UMS_LoadString("Bindings19")!="{schema}") {{ DataTableSetString(true,"UMS.FieldReport","Bindings missing or changed. Map variables untouched."); return; }}')
        if cinema and action in ('Save','Restore'):
            lines.append('    UMS_Film'+action+'();')
        if ai and action in ('Save','Restore'):
            lines.append('    UMSA_Waves('+str(save).lower()+');')
            lines.append('    UMSA_Options('+str(save).lower()+');')
        ordered=sorted(rows,key=lambda field:field[1]=='Control') if action=='Prepare' else rows
        for path,t,loops in ordered:
            if action=='Prepare' and t not in ('timer','TimerWindow','Dialog','Control'): continue
            if action=='Refresh':
                if t not in UI|{'trigger'}: continue
            elif expanded and (t=='Dialog' and action in ('Save','Prepare') or t=='Control' and action in ('Save','Prepare')): pass
            elif t not in TYPES and t not in LIVE and t not in {'Objective','playergroup','timer','text'} and not (cinema and t=='Cutscene'): continue
            key='A'+hashlib.sha256((path+t).encode()).hexdigest()[:16]
            pad='    '
            for i,size in loops:
                lines += [pad+i+'=0;',pad+f'while ({i}<{size}) {{']
                pad+='    '
            v=path
            lines.append(pad+'k="'+key+'"'+''.join('+"_"+IntToString('+i+')' for i,_ in loops)+';')
            if expanded and action=='Prepare':
                if t=='Control':
                    stmt=f'if ({v}>0) {{ UMSX_Control(k,{v},false); }}'
                    if path in frames:
                        kind,layout=frames[path]
                        stmt=f'if ({v}<=0 && UMS_LoadBool(k+"Live")) {{ {v}=UMSX_DialogControlHookupStandard({kind},{layout}); }} '+stmt
                        report.append(f'LayoutBinding\t{kind}\t{path}\t{layout}')
                elif t=='timer': stmt=f'UMSX_Timer(k,{v},false);'
                elif t=='Dialog' and path in builders:
                    stmt=f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ UMSX_UI{key}(); }}'
                elif t=='TimerWindow' and windows.get(shape(path)):
                    stmt=f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ {windows[shape(path)]} }}'
                else: stmt=''
                if t in ('Dialog','TimerWindow'):
                    hide='DialogSetVisible' if t=='Dialog' else 'TimerWindowShow'
                    stmt+=f' if (!UMS_LoadBool(k+"Live") && {v}>0) {{ {hide}({v},PlayerGroupAll(),false); }}'
            elif expanded and t=='Control' and action in ('Save','Restore'):
                # List contents must exist before the ordinary selection pass.
                # Prepare has already replayed the writes. Do not clear the selection again.
                stmt=f'if ({v}>0) {{ UMSX_Control(k,{v},true); }}' if save else ''
                if save and path in frames: stmt=f'UMS_SaveBool(k+"Live",{v}>0); '+stmt
            elif expanded and save and t=='Dialog':
                stmt=f'UMS_SaveBool(k+"Live",{v}>0);'
            elif t in UI:
                stmt=f'if ({v}>0) {{ UMS_Register{t}(k,{v}); }}'
            elif t=='trigger':
                stmt=f'if ({v}!=null) {{ UMS_RegisterTrigger(k,{v}); }}'
            elif t=='Cutscene':
                stmt=(f'UMS_SaveInt(k,UMS_FilmSlot({v}));' if save else
                      f'if (UMS_LoadInt(k)!=0) {{ {v}=UMS_FilmHandle(UMS_LoadInt(k)); }}')
            elif expanded and t=='TimerWindow':
                stmt=(f'UMS_SaveBool(k+"Live",{v}>0); ' if save else '')+f'if ({v}>0) {{ UMS_WindowState(k,{v},{str(save).lower()}); }}'
            elif t in LIVE:
                stmt=f'UMS_{LIVE[t]}(k,{v},{str(save).lower()});'
            elif t=='timer':
                stmt=(f'if ({v}!=null) {{ UMS_SaveBool(k,TimerIsPaused({v})); UMS_SaveInt(k,1); }}' if save else
                      f'if ({v}!=null && UMS_LoadInt(k)==1) {{ TimerPause({v},UMS_LoadBool(k)); }}')
                # An idle timer can be running in the newer timeline. Never resume that interval.
                if expanded and save:
                    stmt=f'UMSX_Timer(k,{v},true); if ({v}!=null) {{ UMS_SaveBool(k,UMSX_TimerPaused({v}) || TimerGetDuration({v})<=0.0); UMS_SaveInt(k,1); }}'
                if expanded and not save:
                    stmt=f'if ({v}!=null && UMS_LoadInt(k)==1 && !UMS_LoadBool(k+"Known")) {{ UMSX_SetTimerPause({v},UMS_LoadBool(k)); }}'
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
    if expanded:
        lines.append("""// Build UI before refreshing references used by the mod.
bool UMSX_Prepare(bool testConds,bool runActions) {
    if (runActions) { UMS_AutoPrepareFields(); UMS_AutoRefresh(); }
    return true;
}""")
        lines=[x.replace('void UMS_AutoPrepare()', 'void UMS_AutoPrepareFields()') for x in lines]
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
    if cinema:
        # Resume the saved player before a restored action joins the film.
        lines=[line.replace('    umsAutoBound = true;', '    UMSX_Bind(21,TriggerCreate("UMS_FilmHold"));\n    UMSX_Bind(22,TriggerCreate("UMS_FilmReleaseHold"));\n    UMS_OnLoaded(TriggerCreate("UMS_FilmResume"));\n    umsAutoBound = true;') for line in lines]
    return '\n'.join(lines).replace('@FIELDS',summary),'\n'.join(report)+'\n'

CINEMA=r"""
// Slots are checkpoint keys. Native cutscene IDs only live in this session.
// Slot 16 is reserved for the single skippable full-screen campaign player.
int[17] ufId;
string[17] ufPath;
point[17] ufPos;
fixed[17] ufFacing;
playergroup[17] ufAudience;
fixed[17] ufStart;
int[17] ufOffset;
bool[17] ufPlaying;
bool[17] ufVisible;
string[17] ufFilter;
int[17] ufFilterCount;
string[272] ufFilters;
string[17] ufSeen;
string[17] ufSuppress;
string[17] ufLastEvent;
int[17] ufEventTime;
string[17] ufMarker;
string[17] ufRangeEnd;
fixed[17] ufRangeDuration;
trigger[17] ufEnd;
string ufGlobal="";
int ufFocus;
int ufOverflow;
int uwFilmDialog;
int uwFilmSerial;
bool ufHeld;
bool[17] ufWasRunning;
int[17] ufHeldId;

// Resolve a saved scene reference only if that movie actually opened.
int UMS_FilmHandle(int slot) {
    if (slot<=0 || slot>16) { return c_cutsceneNone; }
    return ufId[slot];
}
// The logical last scene can differ from the engine's creation order after restore.
int UMS_FilmLast() {
    if (ufFocus==0) { return CutsceneLastCreated(); }
    return UMS_FilmHandle(ufFocus);
}
// Unknown external IDs never become persistent integers.
int UMS_FilmSlot(int id) {
    int i=1;
    if (id==c_cutsceneNone) { return -1; }
    while (i<=16) {
        if (ufId[i]==id) { return i; }
        i+=1;
    }
    return 0;
}
// Estimate the playhead from the mission clock and the most recent explicit seek.
int UMS_FilmTime(int slot) {
    fixed elapsed;
    int seconds;
    if (!ufPlaying[slot] || ufHeld) { return ufOffset[slot]; }
    elapsed=UMS_GetMissionTime()-ufStart[slot];
    if (elapsed<0.0) { elapsed=0.0; }
    seconds=FixedToInt(elapsed);
    return ufOffset[slot]+seconds*1000+FixedToInt((elapsed-IntToFixed(seconds))*1000.0);
}
// Detach the end callback before stopping the old player. A stale watcher owns no new window.
void UMS_FilmRelease(int slot,bool stop) {
    int id=ufId[slot];
    trigger listener=ufEnd[slot];
    if (id==c_cutsceneNone) { return; }
    ufId[slot]=c_cutsceneNone;
    ufEnd[slot]=null;
    ufPath[slot]="";
    ufPlaying[slot]=false;
    if (slot==ufFocus) { ufFocus=0; }
    if (slot==16) { uwFilmSerial+=1; }
    if (stop) { CutsceneStop(id); }
    if (slot==16 && uwFilmDialog>0) {
        DialogDestroy(uwFilmDialog);
        uwFilmDialog=0;
    }
    if (listener!=null) { TriggerDestroy(listener); }
}
// End notifications from the previous timeline cannot close an unrelated player.
bool UMS_FilmEnd(bool testConds,bool runActions) {
    int slot=UMS_FilmSlot(EventCutsceneId());
    if (runActions && slot>0 && ufEnd[slot]==TriggerGetCurrent()) { UMS_FilmRelease(slot,false); }
    return true;
}
// Record the exact audience, geometry and initial clock of a new scene.
int UMS_FilmTrack(int slot,int id,string path,point pos,fixed facing,playergroup viewers,bool play) {
    if (slot<=0 || id==c_cutsceneNone) { ufOverflow+=1; ufFocus=0; return id; }
    ufId[slot]=id;
    ufPath[slot]=path;
    ufPos[slot]=pos;
    ufFacing[slot]=facing;
    ufAudience[slot]=PlayerGroupCopy(viewers);
    ufPlaying[slot]=play;
    ufStart[slot]=UMS_GetMissionTime();
    ufOffset[slot]=0;
    ufVisible[slot]=true;
    ufFilter[slot]="";
    ufFilterCount[slot]=0;
    ufSeen[slot]="";
    ufSuppress[slot]="";
    ufLastEvent[slot]="";
    ufEventTime[slot]=0;
    ufMarker[slot]="";
    ufRangeEnd[slot]="";
    ufRangeDuration[slot]=0.0;
    ufFocus=slot;
    if (slot!=16) {
        ufEnd[slot]=TriggerCreate("UMS_FilmEnd");
        TriggerAddEventCutsceneEndSceneFired(ufEnd[slot],id);
    }
    return id;
}
// Allocate map-space films separately from the campaign overlay.
int UMS_FilmOpen(int slot,string path,point pos,fixed facing,playergroup viewers,bool play) {
    int id;
    if (pos==null) { id=CutsceneCreateNoPosition(path,viewers,play); }
    else { id=CutsceneCreateNew(path,pos,facing,viewers,play); }
    return UMS_FilmTrack(slot,id,path,pos,facing,viewers,play);
}
// Preserve normal creation if every tracked slot is already occupied.
int UMS_FilmCreateNew(string path,point pos,fixed facing,playergroup viewers,bool play) {
    int slot=1;
    while (slot<16 && ufId[slot]!=c_cutsceneNone) { slot+=1; }
    if (slot==16) { slot=0; }
    return UMS_FilmOpen(slot,path,pos,facing,viewers,play);
}
// Keep the native no-position signature for editable map code.
int UMS_FilmCreateNoPosition(string path,playergroup viewers,bool play) {
    return UMS_FilmCreateNew(path,null,0.0,viewers,play);
}
// A positioned scene uses zero facing unless the caller supplied one.
int UMS_FilmCreate(string path,point pos,playergroup viewers,bool play) {
    return UMS_FilmCreateNew(path,pos,0.0,viewers,play);
}
// Stop just this playhead while the rest of the mission runs.
void UMS_FilmPause(int id) {
    int slot=UMS_FilmSlot(id);
    if (slot>0) { ufOffset[slot]=UMS_FilmTime(slot); ufPlaying[slot]=false; }
    if (id!=c_cutsceneNone) { CutscenePause(id); }
}
// Continue the saved clock from the current mission time.
void UMS_FilmPlay(int id) {
    int slot=UMS_FilmSlot(id);
    if (slot>0 && !ufPlaying[slot]) { ufStart[slot]=UMS_GetMissionTime(); ufPlaying[slot]=true; }
    if (id!=c_cutsceneNone) { CutscenePlay(id); }
}
// Freeze the playheads before progress rendering yields. Keep the saved play bit.
bool UMS_FilmHold(bool testConds,bool runActions) {
    int i=1;
    if (!runActions || ufHeld) { return true; }
    while (i<=16) {
        ufHeldId[i]=ufId[i];
        ufWasRunning[i]=ufId[i]!=c_cutsceneNone && ufPlaying[i];
        if (ufWasRunning[i]) {
            ufOffset[i]=UMS_FilmTime(i);
            CutscenePause(ufId[i]);
        }
        i+=1;
    }
    ufHeld=true;
    return true;
}
// Only unpause the same live instance. Restored players use the Loaded phase.
bool UMS_FilmReleaseHold(bool testConds,bool runActions) {
    int i=1;
    if (!runActions || !ufHeld) { return true; }
    ufHeld=false;
    while (i<=16) {
        if (ufWasRunning[i] && ufHeldId[i]==ufId[i] && ufPlaying[i] && ufId[i]!=c_cutsceneNone) {
            ufStart[i]=UMS_GetMissionTime();
            CutscenePlay(ufId[i]);
        }
        ufWasRunning[i]=false;
        i+=1;
    }
    return true;
}
// A numeric seek supersedes a bookmark.
void UMS_FilmSetTime(int id,int ms) {
    int slot=UMS_FilmSlot(id);
    if (slot>0) { ufOffset[slot]=ms; ufStart[slot]=UMS_GetMissionTime(); ufMarker[slot]=""; ufRangeEnd[slot]=""; }
    if (id!=c_cutsceneNone) { CutsceneSetTime(id,ms); }
}
// Named bookmarks have no readable absolute timestamp. Resume at the named bookmark.
void UMS_FilmGoToBookmark(int id,string bookmark) {
    int slot=UMS_FilmSlot(id);
    if (slot>0) { ufMarker[slot]=bookmark; ufRangeEnd[slot]=""; ufStart[slot]=UMS_GetMissionTime(); ufOffset[slot]=0; }
    if (id!=c_cutsceneNone) { CutsceneGoToBookmark(id,bookmark); }
}
// Timed ranges have no readable absolute endpoints. Preserve both bookmark names.
void UMS_FilmPlayCutsceneRangeOverTime(int id,string first,string last,fixed duration) {
    int slot=UMS_FilmSlot(id);
    if (slot>0) {
        ufMarker[slot]=first;
        ufRangeEnd[slot]=last;
        ufRangeDuration[slot]=duration;
        ufOffset[slot]=0;
        ufStart[slot]=UMS_GetMissionTime();
        ufPlaying[slot]=true;
    }
    if (id!=c_cutsceneNone) { CutscenePlayCutsceneRangeOverTime(id,first,last,duration); }
}
// Persist explicit visibility changes for each movie separately.
void UMS_FilmShow(int id,bool shown) {
    int slot=UMS_FilmSlot(id);
    if (slot>0) { ufVisible[slot]=shown; }
    if (id!=c_cutsceneNone) { CutsceneShow(id,shown); }
}
// Remember the last global filter set by instrumented code.
void UMS_FilmSetGlobalFilter(string filter) {
    ufGlobal=filter;
    CutsceneSetGlobalFilter(filter);
}
// A seek can repeat a subtitle or grant. Suppress only callbacks already
// delivered in this scene to this player and this handler before the save.
bool UMS_FilmEvent(int handler,int id,string mark,int player) {
    int slot=UMS_FilmSlot(id);
    string token;
    if (ufHeld || UMS_IsLoading()) { return false; }
    if (slot<=0) { return true; }
    token="|"+IntToString(handler)+"_"+IntToString(player)+"_"+mark+"|";
    if (StringFind(ufSuppress[slot],token,true)>0) { return false; }
    if (StringFind(ufSeen[slot],token,true)<1) { ufSeen[slot]+=token; }
    ufLastEvent[slot]=mark;
    ufEventTime[slot]=UMS_FilmTime(slot);
    return true;
}
// Retain the sequence as well as the most recent filter.

void UMS_FilmSetFilter(int id,string filter) {
    int slot=UMS_FilmSlot(id);
    int i=0;
    if (slot>0) {
        while (i<ufFilterCount[slot] && ufFilters[slot*16+i]!=filter) { i+=1; }
        if (i==ufFilterCount[slot] && i<16) {
            ufFilters[slot*16+i]=filter;
            ufFilterCount[slot]+=1;
        }
        else if (i>=16) { ufOverflow+=1; }
        ufFilter[slot]=filter;
    }
    if (id!=c_cutsceneNone) { CutsceneSetFilter(id,filter); }
}
// Remove only a matching tracked filter.
void UMS_FilmRemoveFilter(int id,string filter) {
    int slot=UMS_FilmSlot(id);
    int i=0;
    if (slot>0) {
        while (i<ufFilterCount[slot] && ufFilters[slot*16+i]!=filter) { i+=1; }
        if (i<ufFilterCount[slot]) {
            ufFilterCount[slot]-=1;
            while (i<ufFilterCount[slot]) {
                ufFilters[slot*16+i]=ufFilters[slot*16+i+1];
                i+=1;
            }
        }
        if (ufFilter[slot]==filter) { ufFilter[slot]=""; }
    }
    if (id!=c_cutsceneNone) { CutsceneRemoveFilter(id,filter); }
}
// Leave unrelated native movie handles under the author's control.
void UMS_FilmStop(int id) {
    int slot=UMS_FilmSlot(id);
    if (slot>0) { UMS_FilmRelease(slot,true); }
    else if (id!=c_cutsceneNone) { CutsceneStop(id); }
}
// Only occupied slots consume per-scene bank records.
void UMS_FilmSave() {
    int item;
    int slot=1;
    int p;
    int viewers;
    int mask=0;
    string key;
    while (slot<=16) {
        if (ufId[slot]!=c_cutsceneNone) {
            key="Film21_"+IntToString(slot);
            mask=mask | (1<<slot);
            p=1;
            viewers=0;
            while (p<c_maxPlayers) {
                if (PlayerGroupHasPlayer(ufAudience[slot],p)) { viewers=viewers | (1<<p); }
                p+=1;
            }
            UMS_SaveInt(key+"aud",viewers);
            UMS_SaveString(key,ufPath[slot]);
            UMS_SaveInt(key+"ms",UMS_FilmTime(slot));
            UMS_SaveBool(key+"absolute",ufMarker[slot]=="");
            UMS_SaveBool(key+"play",ufPlaying[slot]);
            UMS_SaveBool(key+"show",ufVisible[slot]);
            UMS_SaveString(key+"seen",ufSeen[slot]);
            UMS_SaveString(key+"last",ufLastEvent[slot]);
            UMS_SaveInt(key+"lastMs",ufEventTime[slot]);
            UMS_SaveInt(key+"filters",ufFilterCount[slot]);
            item=0;
            while (item<ufFilterCount[slot]) {
                UMS_SaveString(key+"filter"+IntToString(item),ufFilters[slot*16+item]);
                item+=1;
            }
            UMS_SaveString(key+"mark",ufMarker[slot]);
            if (ufRangeEnd[slot]!="") {
                UMS_SaveString(key+"range",ufRangeEnd[slot]);
                UMS_SaveReal(key+"duration",ufRangeDuration[slot]);
            }
            UMS_SaveReal(key+"yaw",ufFacing[slot]);
            if (ufPos[slot]!=null) { UMS_SavePoint(key+"pos",ufPos[slot]); }
        }
        slot+=1;
    }
    UMS_SaveInt("Film21Mask",mask);
    UMS_SaveInt("Film21Focus",ufFocus);
    UMS_SaveString("Film21Global",ufGlobal);
    UMS_SaveInt("Film21Skipped",ufOverflow);
}
// UMS_CAMPAIGN_PLAYER
// Recreate each player paused. Seek before showing the mission and starting clocks.
void UMS_FilmRestore() {
    int item;
    int filters;
    int mask=UMS_LoadInt("Film21Mask");
    int slot=1;
    int p;
    int audience;
    int id;
    int expected=0;
    int opened=0;
    int bookmarks=0;
    string key;
    string path;
    string bookmark;
    string filter;
    playergroup viewers;
    while (slot<=16) { ufWasRunning[slot]=false; UMS_FilmRelease(slot,true); slot+=1; }
    ufOverflow=UMS_LoadInt("Film21Skipped");
    filter=UMS_LoadString("Film21Global");
    if (filter!=ufGlobal) { UMS_FilmSetGlobalFilter(filter); }
    slot=1;
    while (slot<=16) {
        if ((mask & (1<<slot))!=0) {
            expected+=1;
            key="Film21_"+IntToString(slot);
            path=UMS_LoadString(key);
            audience=UMS_LoadInt(key+"aud");
            viewers=PlayerGroupEmpty();
            p=1;
            while (p<c_maxPlayers) {
                if ((audience & (1<<p))!=0) { PlayerGroupAdd(viewers,UMS_GetMappedPlayer(p)); }
                p+=1;
            }
            id=c_cutsceneNone;
            if (path!="") {
                if (slot<16) { id=UMS_FilmOpen(slot,path,UMS_LoadPoint(key+"pos"),UMS_LoadReal(key+"yaw"),viewers,false); }
                // UMS_REOPEN_OVERLAY
            }
            if (id!=c_cutsceneNone) {
                opened+=1;
                ufSeen[slot]=UMS_LoadString(key+"seen");
                ufSuppress[slot]=ufSeen[slot];
                ufLastEvent[slot]=UMS_LoadString(key+"last");
                ufEventTime[slot]=UMS_LoadInt(key+"lastMs");
                item=0;
                filters=UMS_LoadInt(key+"filters");
                while (item<filters && item<16) {
                    filter=UMS_LoadString(key+"filter"+IntToString(item));
                    if (filter!="") { UMS_FilmSetFilter(id,filter); }
                    item+=1;
                }
                bookmark=UMS_LoadString(key+"mark");
                if (bookmark!="" && !UMS_LoadBool(key+"absolute")) {
                    UMS_FilmGoToBookmark(id,bookmark);
                    bookmarks+=1;
                }
                else { UMS_FilmSetTime(id,UMS_LoadInt(key+"ms")); }
                if (!UMS_LoadBool(key+"show")) { UMS_FilmShow(id,false); }
                ufRangeEnd[slot]=UMS_LoadString(key+"range");
                ufRangeDuration[slot]=UMS_LoadReal(key+"duration");
                ufPlaying[slot]=UMS_LoadBool(key+"play");
            }
        }
        slot+=1;
    }
    ufFocus=UMS_LoadInt("Film21Focus");
    DataTableSetString(true,"UMS.FilmReport","Films opened   "+IntToString(opened)+" / "+IntToString(expected)+"    Bookmarks   "+IntToString(bookmarks)+"    Skipped   "+IntToString(ufOverflow));
}
// The loading fade should not consume the opening seconds of a restored movie.
bool UMS_FilmResume(bool testConds,bool runActions) {
    int i=1;
    if (!runActions) { return true; }
    while (i<=16) {
        if (ufId[i]!=c_cutsceneNone) {
            ufStart[i]=UMS_GetMissionTime();
            if (ufRangeEnd[i]!="" && ufRangeDuration[i]>0.0) {
                CutscenePlayCutsceneRangeOverTime(ufId[i],ufMarker[i],ufRangeEnd[i],ufRangeDuration[i]);
                if (!ufPlaying[i]) { CutscenePause(ufId[i]); }
            }
            else if (ufPlaying[i]) { CutscenePlay(ufId[i]); }
        }
        i+=1;
    }
    // UMS_WATCH_OVERLAY
    return true;
}
"""

def instrument(code):
    """Wrap direct custom calls, leaving library code, comments and quoted paths alone."""
    pattern=r'\bCutscene(CreateNoPosition|CreateNew|Create|Pause|Play|PlayCutsceneRangeOverTime|SetTime|Stop|Show|SetGlobalFilter|SetFilter|RemoveFilter|GoToBookmark)(?=\s*\()'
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
// A dedicated watcher owns skip controls for the current overlay generation.
trigger uwSkip;
trigger uwWatch;
// Skip the live campaign overlay without touching any map-space movies.
bool UMS_FilmSkip(bool testConds,bool runActions) {
    if (runActions && !ufHeld && !UMS_IsLoading() && uwFilmDialog>0) { UMS_FilmRelease(16,true); }
    return true;
}
// An old watcher released by a load must not close the replacement dialog.
bool UMS_FilmWatch(bool testConds,bool runActions) {
    int serial=uwFilmSerial;
    int id=ufId[16];
    if (!runActions || id==c_cutsceneNone) { return true; }
    TriggerSkippableBegin(ufAudience[16],0,uwSkip,false,false);
    WaitForCutsceneToEnd(id);
    TriggerSkippableEnd();
    if (serial==uwFilmSerial && id==ufId[16]) { UMS_FilmRelease(16,false); }
    return true;
}
// Use the same full-screen HDR control on first play and after loading.
int UMS_FilmOverlay(string path,playergroup viewers) {
    int control;
    int id;
    UMS_FilmRelease(16,true);
    if (uwWatch==null) {
        uwWatch=TriggerCreate("UMS_FilmWatch");
        uwSkip=TriggerCreate("UMS_FilmSkip");
    }
    uwFilmSerial+=1;
    uwFilmDialog=DialogCreate(500,400,c_anchorCenter,0,0,true);
    DialogSetFullscreen(uwFilmDialog,true);
    DialogSetImageVisible(uwFilmDialog,false);
    control=DialogControlCreate(uwFilmDialog,c_triggerControlTypeCutscene);
    DialogControlSetFullDialog(control,viewers,true);
    libNtve_gf_SetDialogItemCutscene(control,path,viewers);
    libNtve_gf_SetDialogItemRenderType(control,c_triggerRenderTypeHDR,viewers);
    id=CutsceneGetTriggerControl(control);
    if (id==c_cutsceneNone) {
        DialogDestroy(uwFilmDialog);
        uwFilmDialog=0;
        ufOverflow+=1;
        return c_cutsceneNone;
    }
    CutscenePause(id);
    return UMS_FilmTrack(16,id,path,null,0.0,viewers,false);
}
// The initial caller waits for the movie. Restoring a checkpoint never blocks the loader.
void UMS_FilmCampaign(string path) {
    int id=UMS_FilmOverlay(path,PlayerGroupAll());
    if (id==c_cutsceneNone) { return; }
    DialogSetVisible(uwFilmDialog,ufAudience[16],true);
    UMS_FilmPlay(id);
    TriggerExecute(uwWatch,true,true);
}
"""

def film_source(campaign):
    """Emit the full-screen player only when the map uses a campaign movie action."""
    if not campaign: return CINEMA
    return (CINEMA.replace('// UMS_CAMPAIGN_PLAYER',LOCAL_FILM)
            .replace('// UMS_REOPEN_OVERLAY','else { id=UMS_FilmOverlay(path,viewers); }')
            .replace('// UMS_WATCH_OVERLAY','if (ufId[16]!=c_cutsceneNone) { DialogSetVisible(uwFilmDialog,ufAudience[16],true); TriggerExecute(uwWatch,true,false); }'))

# The native trigger still owns its wait. Only parked invocations need a frame.
# Slot zero means an ordinary entry. A generation invalidates obsolete sleepers.
WAIT_RUNTIME = """
int uwEpoch;
int uwPauseSerial;
// A native Wait can expire under the curtain. Recheck its deadline on wake.
bool UMSW_Freeze(bool testConds,bool runActions) {
    if (runActions) { uwPauseSerial+=1; }
    return true;
}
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
    while (epoch==uwEpoch && (UMSX_Held() || UMS_IsLoading() || UMS_IsSaving())) { Wait(0.0625,c_timeReal); }
    if (epoch!=uwEpoch) { return false; }
    uwOwner[i]=0;
    return true;
}

// Old threads must never release a slot now used by a loaded checkpoint.
bool UMSW_Sleep(int i,fixed delay) {
    int epoch=uwEpoch;
    int serial=uwSerial[i];
    int generation=uwPauseSerial;
    fixed remaining=delay;
    while (true) {
        Wait(remaining,c_timeGame);
        while (epoch==uwEpoch && UMSX_Held()) { Wait(0.0625,c_timeReal); }
        if (epoch!=uwEpoch || serial!=uwSerial[i]) { return false; }
        if (i==0 || generation==uwPauseSerial) { break; }
        generation=uwPauseSerial;
        remaining=uwDeadline[i]-GameGetMissionTime();
        if (remaining<=0.0) { break; }
    }
    while (epoch==uwEpoch && (UMSX_Held() || UMS_IsLoading() || UMS_IsSaving())) { Wait(0.0625,c_timeReal); }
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
        elif re.fullmatch(r'(?:UMS_FilmCampaign\(.*\)|UMSW_EndFilm\(.*\));',token):
            count+=1
            stack[-1].append((count,('film',line)))
        elif re.fullmatch(r'Wait\s*\(.*,\s*c_time(?:Game|Real)\s*\);',token):
            count+=1
            delay=line[line.index('(')+1:line.rindex(',')]
            stack[-1].append((count,('real',delay) if 'c_timeReal' in token else delay))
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
            real=isinstance(body,tuple) and body[0]=='real'
            film=isinstance(body,tuple) and not real
            if real: body=body[1]
            if film:
                emit('    uwDelay=0.0;')
            else:
                emit(f'    uwDelay={body};')
            emit(f'    uwSlot=UMSW_Park({owner},{head},uwDelay,{trigger});')
            emit('    if (uwSlot>0) {')
            if real: emit('        uwReal[uwSlot]=true; uwDeadline[uwSlot]=TimerGetElapsed(uwClock)+uwDelay;')
            for name,array in fields: emit(f'        {array}[uwSlot]={name};')
            if film:
                if body[1].startswith('UMSW_EndFilm('):
                    expr=body[1][len('UMSW_EndFilm('):-2]
                    emit(f'        uwFilm[uwSlot]=UMS_FilmSlot({expr});')
                else:
                    emit('        uwFilm[uwSlot]=16;')
            emit('    }')
            if film:
                emit('    uwGeneration=uwEpoch;')
                if body[1].startswith('UMSW_EndFilm('):
                    emit(f'    if ({expr}!=c_cutsceneNone) {{ WaitForCutsceneToEnd({expr}); }}')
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
    pattern=r'^(\w+)[ \t]+((?!lib\w+_|UMS|gt_|InitMap\b)\w+)\s*\(([^;{}\n]*)\)\s*\{'
    masked=clean(code)
    for match in re.finditer(pattern,masked,re.M):
        kind,name,signature=match.groups()
        depth=1
        for brace in re.compile(r'[{}]').finditer(masked,match.end()):
            depth+=1 if brace[0]=='{' else -1
            if depth==0:break
        if depth:continue
        body=code[match.end():brace.start()]
        if name in helpers: raise ValueError('Ambiguous helper '+name)
        helpers[name]=(kind,signature,body)
        if re.search(r'\b(?:Wait|WaitFor\w+)\s*\(',clean(body)): blocked.add(name)
    edges={n:set(re.findall(r'\b(\w+)\s*\(',clean(v[2]))) for n,v in helpers.items()}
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

# Generator budgets, not Galaxy depth limits. Stop runaway fan-out on a single trigger.
MAX_EXPANDED_BYTES = 128 * 1024
MAX_WORKER_BYTES = 256 * 1024

def flatten_calls(body,helpers):
    """Expand a finite call path iteratively, using a distinct frame per call site."""
    declarations=[]
    sites=[]
    active=set()
    output=[]
    cost=0

    def charge(line):
        nonlocal cost
        cost+=len(line.encode('utf8'))+1
        if cost>MAX_EXPANDED_BYTES:
            raise ValueError(f'expanded body exceeds {MAX_EXPANDED_BYTES} bytes')

    def emit(line):
        charge(line)
        output.append(line)

    def lines(text):
        return iter(zip(text.splitlines(),clean(text).splitlines()))

    def specialize(name,args,destination):
        """Evaluate input arguments once and rename locals without touching strings."""
        kind,signature,inner=helpers[name]
        params=arguments(signature)
        if len(params)!=len(args) or (kind!='void' and kind not in TYPES):
            raise ValueError('unsupported helper signature')
        if (kind=='void')!=(destination is None):
            raise ValueError('expected a direct call or a simple result assignment')
        aliases={}
        def declare(spec):
            match=re.fullmatch(r'(\w+)\s+(\w+)',spec)
            if not match or match[1] not in TYPES.keys()|{'playergroup'}:
                raise ValueError('unsupported nested local or reference')
            key='uwFrame'+str(len(sites))+'v'+str(len(aliases))
            aliases[match[2]]=key
            declaration=match[1]+' '+key+';'
            charge(declaration)
            declarations.append(declaration)
            return key
        for param,arg in zip(params,args):
            emit(declare(param)+' = '+arg+';')
        statements=[]
        defaults={'bool':'false','int':'0','byte':'0','fixed':'0.0','string':'""',
                  'point':'null','playergroup':'null','unit':'null','unitgroup':'null'}
        for raw,masked in lines(inner):
            masked=masked.strip()
            if not masked: continue
            if not statements and re.fullmatch(r'\w+\s+\w+;',masked) and not masked.startswith('return'):
                typ=masked.split()[0]
                if typ not in defaults:
                    raise ValueError('nested local needs an explicit default')
                emit(declare(masked[:-1])+' = '+defaults[typ]+';')
                continue
            statements.append(raw)
        text='\n'.join(statements)
        for m in reversed(list(re.finditer(r'(?<!\.)\b\w+\b',clean(text)))):
            if m[0] in aliases: text=text[:m.start()]+aliases[m[0]]+text[m.end():]
        # Rewrite an early result into a branch. Its alternative owns the remaining frame.
        # This preserves short-circuit evaluation and avoids a synthetic loop around break.

        if destination:
            final=re.search(r'(?m)^[ \t]*return[ \t]+[^\n;]+;[ \t]*\Z',text)
            if not final: raise ValueError('missing final helper result')
            text=text[:final.start()]+destination+' = '+final[0].strip()[6:].lstrip()
        else:
            text=re.sub(r'(?m)^[ \t]*return;[ \t]*\Z','',text)
        if destination:
            early=r'(?m)^([ \t]*)if\s*(\([^\n]+\))\s*\{\s*return\s+([^;]+);\s*\}[ \t]*$'
            closing=[]
            for match in reversed(list(re.finditer(early,clean(text)))):
                prefix=clean(text[:match.start()])
                if prefix.count('{')!=prefix.count('}'): continue
                cond=text[match.start(2):match.end(2)]
                result=text[match.start(3):match.end(3)]
                text=text[:match.start()]+f'if {cond} {{\n    {destination} = {result};\n}}\nelse {{'+text[match.end():]
                closing.append('}')
            if closing: text+='\n'+'\n'.join(closing)
        if re.search(r'\b(?:return|TriggerExecuteWait|WaitFor\w+)\b|^\s*\w+(?:\[\d+\])?\s+\w+\s*[;=]',clean(text),re.M):
            raise ValueError('early return or unsupported helper body')
        return text

    pre,marker,actions=body.partition('// Actions')
    if not marker: raise ValueError('custom action section')
    frames=[(None,lines(actions))]
    while frames:
        parent,source=frames[-1]
        item=next(source,None)
        if item is None:
            frames.pop()
            if parent: active.remove(parent)
            continue
        line,token=item
        calls=set(re.findall(r'\b(\w+)\s*\(',token)) & helpers.keys()
        if not calls:
            emit(line)
            continue
        match=re.fullmatch(r'\s*(?:(\w+)\s*=\s*)?(\w+)\s*\((.*)\);\s*',token)
        if not match or match[2] not in helpers or len(calls)!=1:
            raise ValueError('suspending expression')
        destination,name=match[1],match[2]
        if name in active: raise ValueError('recursive call to '+name)
        args=arguments(line[match.start(3):match.end(3)])
        if any(set(re.findall(r'\b(\w+)\s*\(',clean(arg))) & helpers.keys() for arg in args):
            raise ValueError('suspending argument')
        # Account for each invocation, even if a caller has no local variables.
        charge(line)
        active.add(name)
        sites.append((name,len(frames)))
        frames.append((name,lines(specialize(name,args,destination))))
    return '\n'.join(declarations)+'\n'+pre+marker+'\n'.join(output),sites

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
        actions=re.sub(r'(?m)^([ \t]*)WaitForCutsceneToEnd\((CutsceneLastCreated\(\)|'+PATH+r')\);',r'\1UMSW_EndFilm(\2);',actions)
        for last in reversed(list(re.finditer(r'\bCutsceneLastCreated\(\)',clean(actions)))):
            actions=actions[:last.start()]+'UMS_FilmLast()'+actions[last.end():]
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
            for match in reversed(list(re.finditer(r'\b'+event+r'\(\)',clean(actions)))):
                actions=actions[:match.start()]+var+actions[match.end():]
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
                if isinstance(child,tuple) and child[0]=='film': yield head
            else: yield from movie_steps(child)
    movies=list(movie_steps(tree))
    if movies: lines+=['    int uwGeneration;']
    if re.search(r'TriggerExecute\([^\n]+,\s*true\);',clean(actions)):
        lines+=['    int uwEntry=uwEpoch;']
    lines+=['    '+line for line in locals_]
    lines+=['    if (UMS_IsLoading() || UMSX_Held()) { return true; }']
    lines+=[f'    uwSlot=UMSW_Claim({owner});','    if (uwSlot>0) {',
            '        uwPc=uwStep[uwSlot];','        uwDelay=uwDeadline[uwSlot];',
            '        uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;']
    lines += [f'        {v}={a}[uwSlot];' for v,a in fields]
    if movies:
        condition=' || '.join('uwPc=='+str(step) for step in movies)
        lines+=['        if ('+condition+') {','            uwGeneration=uwEpoch;',
                '            if (UMS_FilmHandle(uwFilm[uwSlot])==c_cutsceneNone) { uwOwner[uwSlot]=0; uwOverflow+=1; return true; }',
                '            WaitForCutsceneToEnd(UMS_FilmHandle(uwFilm[uwSlot]));',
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
    UMSX_Bind(21,TriggerCreate("UMSW_Freeze"));
    UMS_OnBeforeSave(TriggerCreate("UMSW_Save"));
    UMS_OnWorldRestored(TriggerCreate("UMSW_Load"));
    UMS_OnLoaded(TriggerCreate("UMSW_Launch"));
""".replace('@schema',digest))
    for owner,(name,worker,count,counts) in workers.items():
        init='' if name==f'uwMap[{owner}]' else f'uwMap[{owner}]={name}; '
        lines.append(f'    {init}uwLimit[{owner}]={count};')
    lines+=['}',*(value[1] for value in workers.values())]
    report='DataTableSetString(true,"UMS.WaitReport","Expanded waits    "+IntToString(uwStarted)+" / "+IntToString(uwRestored)+"     Skipped sites    '+str(skipped)+'     Issues    "+IntToString(uwOverflow));'
    if any('uwFilm[uwSlot]' in entry[1] for entry in workers.values()):
        lines.insert(0,'int[129] uwFilm;')
        lines=[line.replace('    uwStep[i]=step;\n    uwDeadline[i]=GameGetMissionTime()', '    uwStep[i]=step;\n    uwFilm[i]=0;\n    uwDeadline[i]=GameGetMissionTime()')
               .replace('            UMSW_Fields(i,k,true);','            if (uwFilm[i]>0) { UMS_SaveInt(k+"film",uwFilm[i]); }\n            UMSW_Fields(i,k,true);')
               .replace('                UMSW_Fields(i,k,false);','                uwFilm[i]=UMS_LoadInt(k+"film");\n                UMSW_Fields(i,k,false);') for line in lines]
    if any('uwReal[uwSlot]' in entry[1] for entry in workers.values()):
        lines.insert(0,'timer uwClock;\nbool[129] uwReal;')
        lines=[line.replace('    uwSerial[i]+=1;', '    uwReal[i]=false;\n    uwSerial[i]+=1;')
               .replace('        Wait(remaining,c_timeGame);','        if (uwReal[i]) { Wait(remaining,c_timeReal); }\n        else { Wait(remaining,c_timeGame); }')
               .replace('remaining=uwDeadline[i]-GameGetMissionTime();','if (uwReal[i]) { remaining=uwDeadline[i]-TimerGetElapsed(uwClock); }\n        else { remaining=uwDeadline[i]-GameGetMissionTime(); }')
               .replace('uwPauseSerial+=1;', 'uwPauseSerial+=1; TimerPause(uwClock,true);')
               .replace('void UMSW_Install() {','bool UMSW_Thaw(bool testConds,bool runActions) { if (runActions) { TimerPause(uwClock,false); } return true; }\nvoid UMSW_Install() {\n    UMSX_Bind(22,TriggerCreate("UMSW_Thaw"));')
               .replace('if (!uwPending[i]) { left-=GameGetMissionTime(); }','UMS_SaveBool(k+"rt",uwReal[i]);\n            if (!uwPending[i]) { if (uwReal[i]) { left-=TimerGetElapsed(uwClock); } else { left-=GameGetMissionTime(); } }')
               .replace('uwDeadline[i]=UMS_LoadReal','uwReal[i]=UMS_LoadBool(k+"rt");\n                uwDeadline[i]=UMS_LoadReal')
               .replace('uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;', 'if (uwReal[uwSlot]) { uwDeadline[uwSlot]=TimerGetElapsed(uwClock)+uwDelay; }\n        else { uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay; }')
               .replace('void UMSW_Install() {','void UMSW_Install() {\n    uwClock=TimerCreate();\n    TimerStart(uwClock,500000.0,false,c_timeReal);') for line in lines]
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
    while (epoch==uwEpoch && (UMSX_Held() || UMS_IsLoading() || UMS_IsSaving())) { Wait(0.0625,c_timeReal); }
    return epoch==uwEpoch;
}
"""

def restart_bind(root,node,body,name,owner):
    """Restart only an identified context-free instance suspended at a direct wait."""
    masked=clean(body)
    if re.search(r'\b(?:Event\w+|TriggerGetCurrent|WaitFor\w+|TriggerExecuteWait|lib\w+_gf_LoadUMS)\s*\(',masked):
        return body,0
    pauses=list(re.finditer(r'(?m)^[ \t]*Wait\(([^;\n]+),\s*(c_timeGame|c_timeReal)\);[ \t]*$',masked))
    if not pauses or len(pauses)!=len(re.findall(r'\bWait\s*\(',masked)): return body,0
    # Match each authored action to its generated code before touching the XML.
    calls={e.get('Id'):e for e in root.findall("Element[@Type='FunctionCall']")}
    edits=[]
    seen=set()
    for ref in node.findall('Action'):
        action=calls.get(ref.get('Id'))
        if action is None or action.find('Disabled') is not None: continue
        if id(action) in seen: return body,0
        seen.add(id(action))
        custom=action.find('ScriptCode')
        if custom is not None:
            for m in re.finditer(r'(?m)^[ \t]*Wait\([^;\n]+\);[ \t]*$',clean(custom.text or '')):
                edits.append((custom,m))
        elif action.find("FunctionDef[@Library='Ntve'][@Id='00000242']") is not None:
            edits.append((action,None))
    if len(edits)!=len(pauses): return body,0
    for (element,local),m in zip(edits,pauses):
        if local and element.text[local.start():local.end()].strip()!=body[m.start():m.end()].strip(): return body,0
        if not local and re.search(r'\bauto\w+|["{}]',body[m.start():m.end()]): return body,0
    for (element,local),m in reversed(list(zip(edits,pauses))):
        duration=body[m.start(1):m.end(1)]
        line=f'if (!UMSW_RestartWait({owner},{duration},{m[2]})) {{ return true; }}'
        if local:
            element.text=element.text[:local.start()]+'            '+line+element.text[local.end():]
        else:
            for child in list(element):element.remove(child)
            ET.SubElement(element,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
            ET.SubElement(element,'ScriptCode').text=block(line)
        body=body[:m.start()]+'    '+line+body[m.end():]
    return body,len(pauses)

def restart_hooks(runtime,owners):
    """Serialize active counts for known owners and drain each restored count exactly once."""
    if not owners:return runtime
    support="""
int[513] urSleeping;
int[513] urPending;
int urTotal;
// Only live, direct waits may request a replay on the next timeline.
bool UMSW_RestartWait(int owner,fixed delay,int clock) {
    int epoch=uwEpoch;
    urSleeping[owner]+=1;
    Wait(delay,clock);
    while (epoch==uwEpoch && (UMSX_Held() || UMS_IsLoading() || UMS_IsSaving())) { Wait(0.0625,c_timeReal); }
    if (epoch!=uwEpoch) { return false; }
    urSleeping[owner]-=1;
    return true;
}
// Stopped handlers cannot be restarted from a stale sleeping count.
void UMSW_RecordRestart(int owner,trigger handler) {
    int n=TriggerActiveCount(handler);
    if (n>urSleeping[owner]) { n=urSleeping[owner]; }
    if (n>0) { UMS_SaveInt("UR"+IntToString(owner),n); }
}
// Clear the pending count before re-entry, including synchronous trigger calls.
void UMSW_Drain(int owner,trigger handler) {
    int n=urPending[owner];
    urPending[owner]=0;
    while (n>0 && urTotal<128) {
        urTotal+=1;
        TriggerExecute(handler,false,false);
        n-=1;
    }
    if (n>0) { uwOverflow+=n; }
}
"""
    runtime=runtime.replace('// Store the remaining game time',support+'\n// Store the remaining game time')
    save=[]
    load=['    urTotal=0;']
    launch=[]
    for owner,name in owners:
        save.append(f'    UMSW_RecordRestart({owner},{name});')
        load.append(f'    urSleeping[{owner}]=0; urPending[{owner}]=UMS_LoadInt("UR{owner}");')
        launch.append(f'    UMSW_Drain({owner},{name});')
    launch.append('    DataTableSetString(true,"UMS.Restarts","Restarted  "+IntToString(urTotal)+"    Repeated rewards possible");')
    for fn,parts in [('Save',save),('Load',load),('Launch',launch)]:
        start=runtime.index('bool UMSW_'+fn+'(')
        pos=runtime.index('\n}',start)
        at=runtime.rindex('    return true;',start,pos)
        runtime=runtime[:at]+'\n'.join(parts)+'\n'+runtime[at:]
    return runtime

def delayed_library_entries(root,code,next_owner):
    """Move a single initial game delay to a map worker. Keep the original GUI tail."""
    mask=clean(code)
    changes=[]
    extra=[]
    for lib in root.findall('Library'):
        prefix='lib'+lib.get('Id','')+'_gt_'
        if lib.find('Root') is None or lib.get('Id')=='A55E0401': continue
        names=re.findall(r'^trigger\s+('+re.escape(prefix)+r'\w+)\s*;',mask,re.M)
        nodes=gui_order(lib)
        if len(names)!=len(nodes): continue
        calls={e.get('Id'):e for e in lib.findall("Element[@Type='FunctionCall']")}
        moved=False
        for name,node in zip(names,nodes):
            event=node.find('Event')
            action=node.find('Action')
            if event is None or action is None or len(node.findall('Event'))!=1 or node.find('Condition') is not None: continue
            if len(node.findall('Action'))<2 or node.find('InitiallyOff') is not None: continue
            if any(ref.get('Id') not in calls or calls[ref.get('Id')].find(
                    f"FunctionDef[@Library='Ntve'][@Id='{fid}']") is None
                   for ref,fid in [(event,'00000120'),(action,'00000242')]): continue
            # Declaration, creation and MapInit must be the only references to this handler.
            if len(re.findall(r'\b'+name+r'\b',mask))!=3: continue
            body=re.search(r'^bool '+name+r'_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}',mask,re.M|re.S)
            start=re.search(r'(?m)^[ \t]*TriggerAddEventMapInit\('+name+r'\);',mask)
            if not body or not start or len(re.findall(r'\bWait\s*\(',body[1]))!=1: continue
            gate=re.search(r'if\s*\(!runActions\)\s*\{\s*return true;\s*\}\s*(Wait\((\d+(?:\.\d+)?),\s*c_timeGame\);)',body[1])
            if not gate or re.search(r'\bEvent\w+\(',body[1]): continue
            owner=next_owner+len(extra)
            if owner>512: break
            # The saved timer is map-owned. The library never calls a later map definition.
            text=('// Actions\n    if (!runActions) { return true; }\n    '+gate[1]+
                  '\n    if (TriggerIsEnabled('+name+')) {\n        TriggerExecute('+name+',false,true);\n    }\n    return true;')
            worker,num,counts=wait_worker(f'uwMap[{owner}]',text,owner)
            changes.extend([(start.start(),start.end()),(body.start(1)+gate.start(1),body.start(1)+gate.end(1))])
            node.remove(event)
            node.remove(action)
            moved=True
            extra.append((owner,name,worker,num,counts))
        if moved: prune_actions(lib)
    for a,b in sorted(changes,reverse=True): code=code[:a]+code[b:]
    return code,extra

def helper_entries(root,code,helpers,next_owner):
    """Give an otherwise uncalled GUI action a real continuation for later direct use."""
    functions=[]
    def visit(parent):
        for ref in parent.findall('Item'):
            kind=ref.get('Type')
            if kind not in ('Category','FunctionDef'): continue
            node=root.find(f"Element[@Type='{kind}'][@Id='{ref.get('Id')}']")
            if node is None or node.find('Disabled') is not None: continue
            if kind=='Category': visit(node)
            elif node.findtext('Identifier')!='UMSMapBanks': functions.append(node)
    visit(root.find('Root'))
    mask=clean(code)
    definitions=list(re.finditer(r'^(\w+) (gf_\w+)\s*\(([^;\n]*)\)\s*\{(.*?)^\}',mask,re.M|re.S))
    if len(definitions)!=len(functions): return code,[]
    extra=[]
    edits=[]
    defaults={'int':'0','bool':'false','string':'""','fixed':'0.0','point':'null','unit':'null','unitgroup':'null','playergroup':'null','byte':'0'}
    for node,m in zip(functions,definitions):
        kind,name,signature,body=m.groups()
        if name not in helpers or kind!='void' or node.find('FlagAction') is None: continue
        # Reachable helpers are handled by inline expansion at each supported caller.
        if len(re.findall(r'\b'+name+r'\s*\(',mask))!=2 or not re.search(r'void\s+'+name+r'\s*\([^;{}]*\);',mask[:m.start()]): continue
        if re.search(r'\b(?:Event\w+|TriggerExecute|TriggerGetCurrent|gf_\w+)\s*\(',body): continue
        params=re.findall(r'\b(\w+)\s+(lp_\w+)\b',signature)
        if len(params)!=len(node.findall('Parameter')) or any(t not in defaults for t,_ in params): continue
        original=node.findall('FunctionCall')
        waits=sum(root.find(f"Element[@Type='FunctionCall'][@Id='{ref.get('Id')}']/FunctionDef[@Library='Ntve'][@Id='00000242']") is not None for ref in original)
        if waits==0 or waits!=len(re.findall(r'\bWait\s*\(',body)): continue
        owner=next_owner+len(extra)
        if owner>512: break
        argnames=[f'uwArg{i}' for i in range(len(params))]
        declaration=','.join(t+' '+v for (t,_),v in zip(params,argnames))
        invoke=f'UMSW_Run{owner}('+','.join(v for _,v in params)+');'
        entry='// Actions\n    if (!runActions) { return true; }\n    '+name+'('+','.join(argnames)+');\n    return true;'
        try:
            flat,_=flatten_calls(entry,helpers)
            worker,num,counts=wait_worker('TriggerGetCurrent()',flat,owner)
        except (ValueError,RecursionError): continue
        if num!=waits or len(worker.encode('utf8'))>MAX_WORKER_BYTES: continue
        worker=worker.replace(f'bool UMSW_Run{owner}()',f'bool UMSW_Run{owner}({declaration})')
        # Never schedule the helper on a fresh game. Its entry is for an existing saved frame.
        uid=f'{0xAB225000+owner:08X}'
        if root.find(f"Element[@Id='{uid}']") is not None: raise ValueError('Helper ID collision')
        for ref in original: node.remove(ref)
        ET.SubElement(node,'FunctionCall',Type='FunctionCall',Id=uid)
        call=ET.SubElement(root,'Element',Type='FunctionCall',Id=uid)
        ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
        ET.SubElement(call,'ScriptCode').text=block(invoke)
        edits.extend([(m.start(),m.start(),f'bool UMSW_Run{owner}({declaration});\n'),(m.start(4),m.end(4),'\n    '+invoke+'\n')])
        extra.append((owner,name,worker,num,counts,','.join(defaults[t] for t,_ in params)))
    for a,b,text in sorted(edits,reverse=True): code=code[:a]+text+code[b:]
    return code,extra

def extra_entries(workers,entries,report):
    """Bind synthetic resume handles. Map-init continuations also start once on install."""
    install=[]
    callbacks=[]
    for owner,name,worker,n,counts,*args in entries:
        fn=f'UMSW_Entry{owner}'
        workers[owner]=(f'uwMap[{owner}]',worker,n,counts)
        install.append(f'    uwMap[{owner}]=TriggerCreate("{fn}");')
        callbacks.append(f'// Resume {name} through its saved worker.\nbool {fn}(bool testConds,bool runActions) {{\n    if (!runActions) {{ return true; }}\n    return UMSW_Run{owner}({args[0] if args else ""});\n}}')
        if not args:install.append(f'    TriggerExecute(uwMap[{owner}],false,false);')
        report.append(('HelperWait' if args else 'LibraryInitWait')+f'\t{n}\t{name}')
    return install,callbacks

def expand_waits(root,code,cinema=False,local_code=""):
    """Replace supported trigger actions only in the generated components copy."""
    pin_fields(root,code)
    order=gui_order(root)
    names=re.findall(r'^trigger\s+(gt_\w+)\s*;',clean(code),re.M)
    if len(names)!=len(order) or len(names)!=len(set(names)):
        raise ValueError('GUI order differs from generated trigger declarations. Re-export a clean map.')
    if len(names)>512: raise ValueError('Expanded supports 512 map triggers.')
    nodes=dict(zip(names,order))
    helpers=helper_graph(code+'\n'+local_code)
    code,library=delayed_library_entries(root,code,len(names)+1)
    code,standalone=helper_entries(root,code,helpers,len(names)+len(library)+1)
    workers={}
    specialized=set()
    guarded=0
    restartable=[]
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
        nested=set(re.findall(r'\b(\w+)\s*\(',clean(body))) & helpers.keys()
        cinema_count=len(re.findall(r'\b(?:UMS_FilmCampaign\(|WaitForCutsceneToEnd\((?:CutsceneLastCreated\(\)|gv_\w+[^;\n]*)\))',clean(body))) if cinema else 0
        if not count and not nested and not cinema_count: continue
        node=nodes[name]
        try:
            if 'libA55E0401_gf_LoadUMS(' in body: raise ValueError('initialization trigger')
            expanded,chain=flatten_calls(body,helpers) if nested else (body,[])
            count=len(re.findall(r'\bWait\s*\(',clean(expanded)))
            worker,num,counts=wait_worker(name,expanded,owner,code,cinema)
            if num!=count+cinema_count: raise ValueError('unmatched waits')
            if chain and len(worker.encode('utf8'))>MAX_WORKER_BYTES:
                raise ValueError(f'worker exceeds {MAX_WORKER_BYTES} bytes')
            for target,depth in chain:
                specialized.add(target)
                report.append(f'InlinedCall\t{depth}\t{name} -> {target}')
        except (ValueError,RecursionError) as exc:
            skipped+=count+cinema_count
            if count and not nested and not cinema_count and 'LoadUMS(' not in body:
                patched,n=restart_bind(root,node,body,name,owner)
                if n:
                    restartable.append((owner,name))
                    patches.append((m.start(2),m.end(2),patched))
                    report.append(f'Restarted\t{n}\t{name} (active only, repeated actions possible)')
                    continue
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
    # A retained helper definition is not a second native wait when all callers
    # were converted. Follow the remaining entry points through the helper graph.
    native=set()
    if specialized:
        remaining=clean(code)
        for start,end,_ in reversed(patches):
            remaining=remaining[:start]+remaining[end:]
        definitions=r'^\w+[ \t]+gf_\w+\s*\([^;\n]*\)\s*(?:;|\{.*?^\})'
        remaining=re.sub(definitions,'',remaining,flags=re.M|re.S)
        native=set(re.findall(r'\b(\w+)\s*\(',remaining)) & helpers.keys()
        pending=list(native)
        while pending:
            targets=set(re.findall(r'\b(\w+)\s*\(',clean(helpers[pending.pop()][2])))
            extra=(targets & helpers.keys())-native
            pending.extend(extra)
            native.update(extra)
    for m in re.finditer(r'^\w+ (gf_\w+)\s*\([^\n]*\)\s*\{(.*?)^\}',code,re.M|re.S):
        n=len(re.findall(r'\bWait\s*\(',clean(m[2])))
        if m[1] in specialized and m[1] not in native:
            continue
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
    install,callbacks=extra_entries(workers,library+standalone,report)
    if not workers and not guarded and not restartable: return code,'','\n'.join(report)+'\n'
    runtime=restart_hooks(frame_io(workers,skipped),restartable)+(GUARD_RUNTIME if guarded else '')
    if install:
        runtime=runtime.replace('void UMSW_Install() {','void UMSW_Install() {\n'+'\n'.join(install))
        runtime+='\n'+'\n'.join(callbacks)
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
            if ref is parent or (ref.get('Library') and ref.get('Library')!=root.get('Id')): continue
            key=(ref.get('Type'),ref.get('Id'))
            if key[0] in ephemeral and key in nodes and key not in used:
                used.add(key)
                pending.append(nodes[key])
    stale=[e for key,e in nodes.items() if key[0] in ephemeral and key not in used]
    if stale:
        removed=set(stale)
        root[:]=[e for e in root if e not in removed]
    return len(stale)

AI_HOOKS=r"""
int[16] uaRate;
bool[16] uaRateKnown;
// Only rates observed in generated actions have a trustworthy value.
void UMSA_Rate(int p,int value) {
    AISetAPM(p,value);
    if (p>0 && p<c_maxPlayers) { uaRate[p]=value; uaRateKnown[p]=true; }
}
// A restored campaign controller must not be initialized twice by a worker.
void UMSA_Start(int p) {
    if (!AIIsCampaign(p)) { AICampaignStart(p); }
}
"""

def ai_workers(runtime,adapter):
    """Wrap AI calls only in converted action bodies, keeping the XML and export identical."""
    if AI_WAVES not in adapter or not runtime: return runtime,adapter,0
    hits=list(re.finditer(r'\b(AISetAPM|AICampaignStart)\s*(?=\()',clean(runtime)))
    if not hits: return runtime,adapter,0
    for hit in reversed(hits):
        name='UMSA_Rate' if hit[1]=='AISetAPM' else 'UMSA_Start'
        runtime=runtime[:hit.start()]+name+runtime[hit.end():]
    adapter=adapter.replace('            UMSA_CaptureWaves(p,prefix);',r"""            if (uaRateKnown[p]) {
                UMS_SaveBool(prefix+"rateSet",true);
                UMS_SaveInt(prefix+"rate",uaRate[p]);
            }
            UMSA_CaptureWaves(p,prefix);""")
    adapter=adapter.replace('                    matched+=1;',r"""                    matched+=1;
                    uaRateKnown[p]=false;
                    if (UMS_LoadBool(prefix+"rateSet")) { UMSA_Rate(p,UMS_LoadInt(prefix+"rate")); }""")
    return AI_HOOKS+runtime,adapter,len(hits)

def bind_attack_clocks(root,code):
    """Replace a verified periodic wave event with a timer on the very same trigger."""
    source=clean(code)
    if not re.search(r'\b(?:AIAttackWaveSend|AIWaveSend|AIWaveSetType|AIWaveSetTarget)\s*\(',source): return code,'',''
    helpers={m[1]:m[2] for m in re.finditer(r'^\w+ (gf_\w+)\s*\([^;\n]*\)\s*\{(.*?)^\}',source,re.M|re.S)}
    waves={'AIAttackWaveSend','AIWaveSend','AIWaveSetType','AIWaveSetTarget'}
    edges={n:set(re.findall(r'\b(\w+)\s*\(',body)) for n,body in helpers.items()}
    while True:
        extra={name for name,targets in edges.items() if targets & waves}-waves
        if not extra: break
        waves.update(extra)
    calls={e.get('Id'):e for e in root.findall("Element[@Type='FunctionCall']")}
    names=re.findall(r'^trigger\s+(gt_\w+)\s*;',source,re.M)
    nodes=dict(zip(names,gui_order(root)))
    pattern=r'^bool (gt_\w+)_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}'
    installs=[]
    report=[]
    deletes=[]
    for m in re.finditer(pattern,source,re.M|re.S):
        name=m[1]
        if not set(re.findall(r'\b(\w+)\s*\(',m[2])) & waves or name not in nodes: continue
        node=nodes[name]
        refs=node.findall('Event')
        if len(refs)!=1 or refs[0].get('Id') not in calls: continue
        event=calls[refs[0].get('Id')]
        if event.find("FunctionDef[@Library='Ntve'][@Id='6D565EB4']") is None: continue
        init=re.search(r'^void '+name+r'_Init\s*\(\)\s*\{(.*?)^\}',source,re.M|re.S)
        if not init: continue
        tick=re.search(r'(?m)^[ \t]*TriggerAddEventTimePeriodic\('+name+r',\s*(\d+(?:\.\d+)?),\s*c_timeGame\);[ \t]*$',init[1])
        if not tick or float(tick[1])<=0 or 'EventTimer(' in m[2]:
            report.append(f'NativeAttackClock\t0\t{name} (unsupported event)')
            continue
        period=tick[1]
        key='WaveClock'+hashlib.sha256((name+'_'+period).encode()).hexdigest()[:14]
        installs.append(f'    UMSA_Clock({name},"{key}",{period});')
        deletes.append((init.start(1)+tick.start(),init.start(1)+tick.end()))
        node.remove(refs[0])
        report.append(f'AttackClock\t{period}\t{name}')
    if not installs: return code,'',''.join(x+'\n' for x in report)
    for start,end in sorted(deletes,reverse=True): code=code[:start]+code[end:]
    runtime="""
// A real timer owns the phase. The original handler keeps its conditions and enabled state.
void UMSA_Clock(trigger handler,string key,fixed period) {
    timer clock=TimerCreate();
    TriggerAddEventTimer(handler,clock);
    TimerStart(clock,period,true,c_timeGame);
    UMS_RegisterTimerEx(key,clock,true,period,c_timeGame);
}
// Called by the one-time binding guard after load_UMS.
void UMSA_InstallClocks() {
"""+'\n'.join(installs)+'\n}\n'
    return code,runtime,'\n'.join(report)+'\n'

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

def binding_key(path,kind):
    """Match the stable keys used by the typed field adapter."""
    return 'A'+hashlib.sha256((path+kind).encode()).hexdigest()[:16]


def presentation_token(fn,args):
    """Select replayable, constant visual commands. Never execute strings from the bank."""
    body=','.join(args)
    masked=clean(body)
    if re.search(r'\b(?:gv_|lv_|auto|gf_|Event|Random|Trigger|UMS_)\w*',masked):
        return None
    if set(re.findall(r'\b(\w+)\s*\(',masked))-{
        'RegionEntireMap','RegionFromId','ActorFromDoodad','DoodadFromId',
        'PlayerGroupAll','PlayerGroupSingle','Color','ColorWithAlpha','StringExternal',
        'StringToText','ActorScopeFromActor','ActorScopeFromUnit','UnitFromId'}:
        return None
    if fn=='libNtve_gf_ShowHideDoodadsInRegion':
        return 'visibility:'+','.join(args[1:])
    if fn=='libNtve_gf_PlayAnimationOnDoodadsInRegion':
        return 'anim:'+','.join(args[:3])
    if fn=='libNtve_gf_PlayAnimation' and 'ActorFromDoodad(' in body:
        return 'anim:'+','.join(args[:2])
    if fn in ('ActorSend','libVCMI_gf_SendActorMessageToDoodadsInRegion'):
        index=1 if fn=='ActorSend' else 0
        if index and 'ActorFromDoodad(' not in body: return None
        message=re.match(r'"(SetScale|SetTintColor|SetOpacity|SetPosition|SetRotation|SetFacing|SetTimeScale|SetModel|SetVisibility|ModelSwap|AnimPlay|AnimSetTimeScale|AnimSetTime|SetHeight|SetOpacityTime)\b',args[index])
        if message: return message[1]+':'+','.join(args[:index]+args[index+1:])
    if fn in ('GameSetLighting','EnvironmentShow','FogSetDensity','UISetWorldVisible',
              'UISetCursorVisible','CinematicFade','CutsceneFade','UISetUIVisible'):
        audience=next((x for x in args if 'PlayerGroup' in x),'')
        return fn+':'+audience
    return None


def observe_actions(body,recipes,counts,actors):
    """Decorate only top-level statements. Keep argument expressions single-evaluation."""
    lines=body.splitlines(True)
    for i,line in enumerate(lines):
        match=re.fullmatch(r'([ \t]*)(\w+)\((.*)\);[ \t]*\n?',line)
        if not match: continue
        pad,fn,raw=match.groups()
        if fn in ('libNtve_gf_CreateActorAtPoint','ActorCreate') and i+1<len(lines):
            # Require both a stable actor variable and a reconstructible template.
            slot=re.fullmatch(r'\s*(gv_\w+(?:\.\w+|\[\d+\])*)\s*=\s*(?:libNtve_gf_)?ActorLastCreated\(\);\s*',lines[i+1])
            static=re.fullmatch(r'"[a-zA-Z0-9_]+",\s*PointFromId\(\d+\)',raw)
            scoped=re.fullmatch(r'ActorScopeFromActor\(ActorFromDoodad\(DoodadFromId\(\d+\)\)\),\s*"\w+",\s*null,\s*null,\s*null',raw)
            if slot and (static or scoped):
                field=slot[1]
                prop=hashlib.sha256(('actor:'+field).encode()).hexdigest()[:16]
                token=hashlib.sha256((field+line.strip()).encode()).hexdigest()[:16]
                actors[field]=prop
                lines[i+1]=lines[i+1].rstrip()+'\n'+pad+f'UMSX_Observe("{prop}","{token}");\n'
                recipes[token]=line.strip()+' '+slot[0].strip()
                counts['ActorTemplate']=counts.get('ActorTemplate',0)+1
                continue
        if fn=='ActorSend' and raw.endswith('"Destroy"'):
            field=raw.split(',')[0].strip()
            if re.fullmatch(r'gv_\w+(?:\.\w+|\[\d+\])*',field):
                prop=hashlib.sha256(('actor:'+field).encode()).hexdigest()[:16]
                lines[i]=pad+f'if ({field}!=null) {{ ActorSend({field},"Destroy"); {field}=null; }}\n'+pad+f'UMSX_Observe("{prop}","absent");\n'
                counts['ActorRetire']=counts.get('ActorRetire',0)+1
                continue
        if fn in ('DialogControlAddItem','DialogControlRemoveItem','DialogControlRemoveAllItems'):
            lines[i]=line.replace(fn+'(','UMSX_'+fn[13:]+'(',1)
            counts[fn]=counts.get(fn,0)+1
            continue
        if fn in ('DialogControlFadeTransparency','TimerStart','TimerRestart'):
            alias={'DialogControlFadeTransparency':'UMSX_Fade','TimerStart':'UMSX_Start','TimerRestart':'UMSX_Restart'}[fn]
            lines[i]=line.replace(fn+'(',alias+'(',1)
            counts[fn]=counts.get(fn,0)+1
            continue
        if fn=='TimerWindowDestroy' and re.fullmatch(PATH,raw):
            lines[i]=pad+f'if ({raw}>0) {{ TimerWindowDestroy({raw}); {raw}=0; }}\n'
            counts[fn]=counts.get(fn,0)+1
            continue
        if fn.startswith(('libNtve_gf_','libVCMI_gf_','Actor','GameSetLighting','EnvironmentShow',
                          'FogSetDensity','UISet','CinematicFade','CutsceneFade')):
            key=presentation_token(fn,arguments(raw))
            if key is not None:
                token=hashlib.sha256(line.strip().encode()).hexdigest()[:16]
                prop=hashlib.sha256(key.encode()).hexdigest()[:16]
                replay=line.strip()
                # Seeking to the target state must never introduce a blocking fade.
                if fn in ('CinematicFade','CutsceneFade'):
                    values=arguments(raw)
                    values[1]='0.0'
                    values[-1]='false'
                    replay=fn+'('+','.join(values)+');'
                recipes[token]=replay
                lines[i]=line.rstrip()+'\n'+pad+f'UMSX_Observe("{prop}","{token}");\n'
                counts[fn]=counts.get(fn,0)+1
    return observed_calls(''.join(lines))


def gate_events(root,code):
    """Fence event actions in both the editor tree and its matching source export."""
    names=re.findall(r'^trigger\s+(gt_\w+)\s*;',clean(code),re.M)
    nodes=dict(zip(names,gui_order(root)))
    used={e.get("Id") for e in root.findall("Element")}
    changes=[]
    for index,m in enumerate(re.finditer(r'^bool (gt_\w+)_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}',code,re.M|re.S)):
        node=nodes.get(m[1])
        if node is None or node.find('Event') is None or node.find('Action') is None: continue
        if 'LoadUMS(' in m[2] or 'UMSW_Run' in m[2] or 'UMS_On' in m[2]: continue
        mark=re.search(r'// Actions\s*if\s*\(!runActions\)\s*\{\s*return true;\s*\}',m[2])
        if not mark: continue
        uid=f'{0xAB250000+index:08X}'
        if uid in used: raise ValueError('Pause action ID collision')
        check='if (UMSX_Held()) { return true; }'
        node.insert(list(node).index(node.find('Action')),ET.Element('Action',Type='FunctionCall',Id=uid))
        action=ET.SubElement(root,'Element',Type='FunctionCall',Id=uid)
        ET.SubElement(action,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
        ET.SubElement(action,'ScriptCode').text=block(check)
        changes.append(m.start(2)+mark.end())
    for offset in reversed(changes): code=code[:offset]+'\n    '+check+code[offset:]
    return code,len(changes)

def bind_caption_leaves(root,node,actions,after):
    """Keep campaign GUI dependencies when only top-level transmissions changed."""
    if 'lib' not in actions or after.replace('UMSX_TransmissionSendForPlayerSelect(', 'TransmissionSendForPlayerSelect(')!=actions:
        return False
    lines=re.findall(r'(?m)^    (UMSX_TransmissionSendForPlayerSelect\([^\n]*\);)$',after)
    if not lines or len(lines)!=after.count('UMSX_TransmissionSendForPlayerSelect('):
        return False
    # Match the editor's localized text parameters, never just the line number.
    calls=[]
    for ref in node.findall("Action[@Type='FunctionCall']"):
        uid=ref.get('Id')
        call=root.find(f"Element[@Type='FunctionCall'][@Id='{uid}']")
        if call is None or call.find("FunctionDef[@Library='Ntve'][@Id='00B542C6']") is None:
            continue
        if len(root.findall(f"Element/Action[@Id='{uid}']"))!=1: return False
        calls.append(call)
    if len(calls)!=len(lines): return False
    for call,line in zip(calls,lines):
        ids=set(re.findall(r'StringExternal\("Param/Value/(\w+)"\)',line))
        if not ids or not ids.issubset({p.get('Id') for p in call.findall('Parameter')}):
            return False
    for call,line in zip(calls,lines):
        for child in list(call): call.remove(child)
        ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
        ET.SubElement(call,'ScriptCode').text=block(line)
    return True

def visual_bindings(root,code,runtime,cinema):
    """Preserve GUI event definitions and conditions. Touch only selected actions in the copy."""
    recipes={}
    actors={}
    counts={}
    report=[]
    runtime=observe_actions(runtime,recipes,counts,actors)
    listeners=re.findall(r'(?m)^\s*TriggerAddEventCutsceneBookmarkFired\(\s*(gt_\w+)\s*,',clean(code))
    names=re.findall(r'^trigger\s+(gt_\w+)\s*;',clean(code),re.M)
    nodes=dict(zip(names,gui_order(root)))
    patches=[]
    extra=[]
    used={e.get('Id') for e in root.findall('Element')}
    for index,m in enumerate(re.finditer(r'^bool (gt_\w+)_Func\s*\(bool testConds,\s*bool runActions\)\s*\{(.*?)^\}',code,re.M|re.S)):
        name,body=m.groups()
        if name not in nodes or '// Actions' not in body: continue
        pre,actions=body.split('// Actions',1)
        guard=re.match(r'\s*if\s*\(!runActions\)\s*\{\s*return true;\s*\}',actions)
        if not guard or 'UMSW_Run' in actions or 'libA55E0401_gf_LoadUMS(' in actions: continue
        actions=actions[guard.end():]
        # Never duplicate a local initializer with effects or lose a lexical event context.
        prefix=pre.split('// Conditions')[0]
        if re.search(r'=\s*\w+\s*\(',clean(prefix)) or 'Wait(' in clean(actions): continue
        after=observe_actions(actions,recipes,counts,actors)
        if name in listeners and cinema:
            after='\n    if (!UMS_FilmEvent('+str(index)+',EventCutsceneId(),EventCutsceneBookmark(),EventPlayer())) { return true; }\n'+after
            report.append(f'BookmarkGuard\t{listeners.count(name)}\t{name}')
        if after==actions: continue
        uid=f'{0xAB230000+index:08X}'
        if uid in used: raise ValueError('Observation action ID collision')
        worker='UMSX_Action'+str(index)
        node=nodes[name]
        if bind_caption_leaves(root,node,actions,after):
            patches.append((m.end(2)-len(actions),m.end(2),after))
            continue
        # The editor discovers external library includes through native GUI actions.
        # Keep a straight-line block intact when we only need to record its visual writes.
        # Never move observations past a branch, a suspended action or an early return.
        observed=re.findall(r'(?m)^    UMSX_Observe\("[0-9a-f]{16}","[0-9a-f]{16}"\);\n',after)
        plain=re.sub(r'(?m)^    UMSX_Observe\("[0-9a-f]{16}","[0-9a-f]{16}"\);\n','',after)
        tail=re.search(r'(?m)^    return true;\s*\Z',actions)
        # Preserve native dependency discovery when a straight-line block also
        # contains catalog writes. Replace only matching, unshared action nodes.
        if observed and plain!=actions and tail and plain==observed_calls(actions):
            raw=[line.strip() for line in actions[:tail.start()].splitlines() if line.strip()]
            gui=node.findall('Action')
            if len(raw)==len(gui) and all(re.fullmatch(r'\w+\(.*\);',line) for line in raw):
                edits=[(item.get('Id'),observed_calls(line)) for item,line in zip(gui,raw)
                       if observed_calls(line)!=line]
                if all(len(root.findall(f"Element/Action[@Id='{idx}']"))==1 and
                       root.find(f"Element[@Type='FunctionCall'][@Id='{idx}']/FunctionDef[@Library='Ntve']") is not None
                       for idx,_ in edits):
                    for idx,line in edits:
                        action=root.find(f"Element[@Type='FunctionCall'][@Id='{idx}']")
                        for child in list(action): action.remove(child)
                        ET.SubElement(action,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
                        ET.SubElement(action,'ScriptCode').text=block(line)
                    plain=actions
        if observed and plain==actions and tail and not re.search(
                r'[{}]|\b(?:return|if|else|while|for|switch|break|continue|Wait\w*|TriggerExecute)\b',
                clean(actions[:tail.start()])):
            record=''.join(observed)
            ET.SubElement(node,'Action',Type='FunctionCall',Id=uid)
            call=ET.SubElement(root,'Element',Type='FunctionCall',Id=uid)
            ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
            ET.SubElement(call,'ScriptCode').text=block(record.strip())
            offset=m.end(2)-len(actions)+tail.start()
            patches.append((offset,offset,record))
            continue
        for act in node.findall('Action'): node.remove(act)
        ET.SubElement(node,'Action',Type='FunctionCall',Id=uid)
        call=ET.SubElement(root,'Element',Type='FunctionCall',Id=uid)
        ET.SubElement(call,'FunctionDef',Type='FunctionDef',Library='Ntve',Id='00000123')
        ET.SubElement(call,'ScriptCode').text=block(worker+'();')
        extra.append('// Observe reversible presentation changes in this map handler.\nbool '+worker+'() {'+prefix+after+'}')
        patches.append((m.start(2)+body.index('// Actions'),m.end(2),
                        '// Actions\n    if (!runActions) { return true; }\n    '+worker+'();\n    return true;\n'))
    for start,end,patch in reversed(patches): code=code[:start]+patch+code[end:]
    for name,count in sorted(counts.items()): report.append(f'Observed\t{count}\t{name}')
    repaint=['// Replay only constant visual operations generated for this map.',
             'bool UMSX_Repaint(bool testConds,bool runActions) {','    int i=0;','    int n;',
             '    string key;','    bool matched;','    if (!runActions) { return true; }',
             '    UMSX_LoadCoverage();','    n=UMSX_LoadPresentation();','    while (i<n) {','        key=UMSX_Read(i);','        matched=false;']
    for field in sorted(actors):
        repaint.insert(7,f'    if ({field}!=null) {{ ActorSend({field},"Destroy"); {field}=null; }}')
    repaint.append('        if (key=="absent") { matched=true; }')
    for token,line in recipes.items():
        repaint.append(f'        if (key=="{token}") {{ {line} matched=true; }}')
    repaint+=['        UMSX_Result(matched);','        i+=1;','    }','    return true;','}']
    return code,runtime+'\n'+'\n'.join(extra),'\n'.join(repaint),'\n'.join(report)+'\n'


def window_templates(code):
    """Extract timer-window builders whose arguments are stable across map restarts."""
    table={}
    lines=code.splitlines()
    for i,line in enumerate(lines[:-1]):
        if not line.strip().startswith('TimerWindowCreate('): continue
        field=re.fullmatch(r'\s*('+PATH+r')\s*=\s*TimerWindowLastCreated\(\);',lines[i+1])
        if not field: continue
        path=field[1]
        args=arguments(line.strip()[18:-2])
        if len(args)!=4 or not re.fullmatch(PATH,args[0]): continue
        body=[line.strip(),lines[i+1].strip()]
        for x in lines[i+2:i+16]:
            if x.strip() in ('}','return true;') or 'TimerWindowCreate(' in x: break
            if re.match(r'\s*TimerWindow(?:Set\w+|ShowBorder|ShowProgressBar)\(',x) and (path in x or 'TimerWindowLastCreated()' in x):
                body.append(x.strip())
        template=' '.join(body)
        for j,index in enumerate(re.findall(r'\[(\w+)\]',path)):
            template=re.sub(r'\b'+index+r'\b','i'+str(j),template)
        if re.search(r'\b(?:lv_|auto|Event|Trigger|Random|gf_)\w+',re.sub(r'gv_\w+(?:\.\w+|\[\w+\])*','',clean(template))): continue
        if shape(path) in table and table[shape(path)]!=template: table[shape(path)]=None
        else: table[shape(path)]=template
    return table


def dialog_templates(code):
    """Extract plain GUI construction blocks. Reject callbacks, waits and mission side effects."""
    builders={}
    for m in re.finditer(r'^bool gt_\w+_Func\s*\([^;]*?\)\s*\{(.*?)^\}',code,re.M|re.S):
        prefix,_,actions=m[1].partition('// Actions')
        match=re.search(r'(?m)^    DialogCreate\(.*?\);\s+('+PATH+r')\s*=\s*DialogLastCreated\(\);',actions)
        if not match or '[' in match[1]: continue
        prefix=prefix.split('// Conditions')[0]
        if re.search(r'=\s*\w+\s*\(',clean(prefix)): continue
        block=[]
        for line in actions[match.start():].splitlines():
            text=line.strip()
            if not text: continue
            if re.match(r'(?:Dialog(?:Control)?(?:Create|Set|Fade)|libNtve_gf_(?:Create|Set)DialogItem|for\s*\(|\}|(?:lv_|auto)\w+\s*[+-]?=)',text) or re.fullmatch(PATH+r'\s*=\s*Dialog(?:Control)?LastCreated\(\);',text):
                block.append(line)
            else: break
        recipe='\n'.join(block)
        if recipe.count('{')!=recipe.count('}') or recipe.count('DialogCreate(')!=1: continue
        if re.search(r'\b(?:gf_|Event|Trigger|Random|UnitCreate|PlayerModify)\w*\(',clean(recipe)): continue
        builders[match[1]]=prefix+recipe.replace('DialogControlFadeTransparency(','UMSX_Fade(')
    return builders


# Only rename the callee token. Arguments, comments and string offsets are preserved.
OBSERVERS=set("""
CatalogReferenceModify CatalogReferenceSet CatalogFieldValueSet CatalogFieldValueModify
DialogControlSetVisible DialogControlSetEnabled DialogControlSetSize DialogControlSetPropertyAsColor
DialogControlSetPropertyAsText DialogControlHookupStandard DialogControlHookup
DialogControlCreateFromTemplate UIDisplayMessage
DialogControlSetPosition DialogControlSetPositionRelative DialogControlSetFullDialog
CameraApplyInfo CameraPan SoundPause SoundPlayForPlayer TransmissionSendForPlayerSelect SoundtrackPlay SoundtrackStopCurrent SoundtrackStop SoundtrackPause SoundChannelPause
GamePauseAllCharges GamePauseAllCooldowns RegionPlayableMapSet GameSetLighting
""".split())
OBS_CALL=re.compile(r'\b('+'|'.join(sorted(OBSERVERS))+r')(?=\s*\()')

def observed_calls(source):
    """Apply library wrappers once without re-evaluating the original arguments."""
    # Keep unit resolution and random choices single-evaluation, even for empty groups.
    for pattern,replacement in (
        (r'^([ \t]*)CameraPan\((\w+),\s*UnitGetPosition\(([\w.\[\]]+)\),([^\n;]+)\);',
         r'\1UMSX_PanToUnit(\2,\3,\4);'),
        (r'^([ \t]*)UnitIssueOrder\((\w+),\s*OrderTargetingPoint\((AbilityCommand\("[\w]+",\s*\d+\)),\s*UnitGetPosition\((UnitGroupRandomUnit\([^\n;]*\))\)\),\s*(c_orderQueue\w+)\);',
         r'\1UMSX_OrderAtUnit(\2,\3,\4,\5);')):
        masked=clean(source)
        source=re.sub(pattern,lambda m: m.expand(replacement) if masked[m.start():m.end()].strip() else m[0],source,flags=re.M)
    simple=re.compile(r'(?m)^([ \t]*)UnitIssueOrder\((\w+),\s*Order\(AbilityCommand\(("[A-Za-z0-9_]+"),\s*(\d+)\)\),\s*(c_orderQueue\w+)\);')
    # Rewrite standalone orders without duplicating expressions or touching comments.
    tokens=clean(source)
    source=simple.sub(lambda m: m.expand(r'\1UMSX_IssueSimple(\2,\3,\4,\5);') if 'UnitIssueOrder' in tokens[m.start():m.end()] else m[0],source)
    spans=[m.span() for m in OBS_CALL.finditer(clean(source))]
    parts=[]
    last=0
    for start,end in spans:
        parts.extend((source[last:start],'UMSX_'+source[start:end]))
        last=end
    return ''.join(parts)+source[last:]

def local_sources(source):
    """Resolve includes inside the map only. External paths are read-only boundaries."""
    galaxy={p.relative_to(source).as_posix().lower():p for p in source.rglob('*')
            if p.is_file() and p.suffix.lower()=='.galaxy' and p.resolve().is_relative_to(source.resolve())}
    pending=[galaxy['mapscript.galaxy']]
    files={}
    missing=set()
    while pending:
        path=pending.pop()
        if path in files: continue
        data=read(path)
        files[path]=data
        mask=clean(data)
        for match in re.finditer(r'(?mi)^[ \t]*include\s+"([^"\n]+)"',data):
            if 'include' not in mask[match.start():match.end()].lower(): continue
            name=match[1].lower().replace('\\','/')
            if not name.endswith('.galaxy'): name+='.galaxy'
            if name.endswith('liba55e0401.galaxy'): continue
            base=path.parent.relative_to(source).as_posix()
            opts=(str(Path(base,name).as_posix()),name,'base.sc2data/'+name)
            local=next((galaxy[k] for k in opts if k in galaxy),None)
            if local is None: missing.add(name)
            else: pending.append(local)
    return files,sorted(missing)

def coverage(source,dependencies=()):
    """Inventory local scripts and layout frames without modifying the input map."""
    import collections
    files,external=local_sources(source)
    result={'externalIncludes':external,'files':{},'layouts':{},'risks':[]}
    # Resolve declarations for review only. Never copy or instrument dependency code.
    result['externalDeclarations']={}
    for dependency in dependencies:
        for path in sorted(dependency.rglob('*.galaxy')):
            if not path.resolve().is_relative_to(dependency.resolve()):continue
            relative=path.relative_to(dependency).as_posix()
            names=re.findall(r'(?m)^[ \t]*(?:native\s+)?\w+\s+(\w+)\s*\([^;{}]*\)\s*[;{]',clean(read(path)))
            result['externalDeclarations'][dependency.name+'/'+relative]=sorted(set(names))
    result['guiCustomBlocks']=0
    if (source/'Triggers').is_file():
        root=ET.parse(source/'Triggers')
        result['guiCustomBlocks']=len(root.findall('Element/ScriptCode'))
    for path,raw in files.items():
        if path.name.lower()=='mapscript.galaxy' and 'void libA55E0401_InitLib (' in raw:
            pos=raw.find('// Global Structures',raw.index('void libA55E0401_InitLib ('))
            if pos>=0: raw=raw[pos:]
        code=clean(raw)
        funcs={}
        for m in re.finditer(r'(?m)^\w+\s+(\w+)\s*\([^;{}]*\)\s*\{',code):
            depth=1
            for b in re.finditer(r'[{}]',code[m.end():]):
                depth+=1 if b[0]=='{' else -1
                if depth==0:break
            if depth: result['risks'].append('Incomplete function '+m[1]);continue
            calls=re.findall(r'\b(\w+)\s*\(',code[m.end():m.end()+b.start()])
            funcs[m[1]]={'calls':sorted(set(calls)-{'if','while','for','switch'}),'waits':calls.count('Wait')}
        result['files'][path.relative_to(source).as_posix()]={
            'functions':funcs,'globals':sorted(set(re.findall(r'\bgv_\w+',code))),
            'observedCalls':dict(collections.Counter(m[1] for m in OBS_CALL.finditer(code))),
            'aiCalls':sorted(set(re.findall(r'\b(?:AI|lib\w+_gf_AI)\w+(?=\s*\()',code))),
            'bindings':[raw[m.start():m.end()].strip() for m in re.finditer(r'\bDialogControl(?:Hookup\w*|CreateFromTemplate)\s*\([^;\n]*\)',code)]}
    for path in sorted(source.rglob('*')):
        if path.suffix.lower()!='.sc2layout' or not path.is_file(): continue
        try: xml=ET.parse(path)
        except ET.ParseError as exc:
            result['risks'].append(str(path.relative_to(source))+' '+str(exc));continue
        info={'includes':[e.get('path') for e in xml.iter('Include')],'frames':[]}
        def walk(node,parent):
            for e in node:
                current=parent
                if e.tag=='Frame':
                    current=(parent+'/'+e.get('name','')).strip('/')
                    info['frames'].append(dict(path=current,parent=parent,type=e.get('type'),template=e.get('template')))
                walk(e,current)
        walk(xml.getroot(),'')
        result['layouts'][path.relative_to(source).as_posix()]=info
    frame_index={}
    for layout,info in result['layouts'].items():
        for frame in info['frames']:
            full=frame['path']
            for alias in {full,Path(layout).stem+'/'+full,full.split('/')[-1]}:
                frame_index.setdefault(alias,[]).append([layout,full])
    result['layoutBindings']=[]
    for path,info in result['files'].items():
        for binding in info['bindings']:
            target=re.search(r'"([^"]+)"\s*\)$',binding)
            literal=target[1] if target else ''
            matches=frame_index.get(literal.lstrip('$'),[])
            result['layoutBindings'].append({'file':path,'call':binding,'matches':matches,
                'status':'Matched' if len(matches)==1 else 'Ambiguous' if matches else 'External or dynamic'})
    return result

def analyze(source,destination=None,dependencies=()):
    """Run the actual conversion in an isolated folder and retain only JSON."""
    import json
    source=source.resolve()
    target=(destination or source.with_suffix('.analysis.json')).resolve()
    if source in target.parents or target.exists(): raise ValueError('Choose a new report outside the source map.')
    if any(p.is_symlink() for p in source.rglob('*')): raise ValueError('Symbolic links are not supported.')
    result=coverage(source,dependencies)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        probe=Path(temp)/'Check.SC2Map'
        try:
            expand(source,probe,keep=True,expanded=True)
            result['coverage']=[line.split('\t') for line in read(probe.with_suffix('.tsv')).splitlines()]
            result['risks']+=[row for row in result['coverage'] if any(s in row for s in ('Unsupported','Unstable','GuardedWait','NativeWait','Restarted'))]
        except (ValueError,ET.ParseError) as exc: result['risks'].append(str(exc))
    target.write_text(json.dumps(result,ensure_ascii=False,indent=2),'utf8')
    print(target)

def expand(source,target,dialogs=(),controls=(),verify=None,keep=False,expanded=False,banks_only=False,players=None):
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
    match=re.search(init,clean(code),re.M)
    call_text=code[match.start():match.end()]
    map_literal=re.search(r'LoadUMS\s*\(\s*"([a-zA-Z0-9_]{1,48})"\s*,',call_text)
    if not map_literal:
        raise ValueError('Set a literal map ID in load_UMS so the editor can preload both files.')
    map_id=map_literal[1]
    trigger,load=actions[0]
    call=root.find(f"Element[@Type='FunctionCall'][@Id='{load.get('Id')}']")
    param=call.find('Parameter')
    if param is None or root.findtext(f"Element[@Type='Param'][@Id='{param.get('Id')}']/Value")!=map_id:
        raise ValueError('GUI map ID differs from MapScript. Save the original in the editor again.')
    slots=player_slots(source,players)
    literal_preloads(root,trigger,load,map_id,slots)
    bank_review='MapBanks\t'+map_id+'\t'+' '.join(bank_names(map_id))+'\nHumanSlots\t'+','.join(map(str,slots))+'\tMap bank preloads\n'
    if banks_only:
        write_copy(source,target,root,code,map_id,bank_review,False,slots=slots)
        return
    locals_={path.relative_to(source):text for path,text in local_sources(source)[0].items() if path.name.lower()!='mapscript.galaxy'} if expanded else {}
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
    cinema=cinema or any(instrument(v)!=v for v in locals_.values()) or bool(films) or (expanded and bool(re.search(r'\bWaitForCutsceneToEnd\((?:CutsceneLastCreated\(\)|gv_)',clean(code))))
    adapter,review=generate(code+"\n"+"\n".join(locals_.values()),dialogs,controls,read(verify) if verify else None,cinema,expanded,named_variables(source,root))
    if films:
        adapter=adapter.replace(CINEMA,film_source(True))
        review+=f'TrackedPlayback\tCampaign\t{films} calls\n'
    runtime=''
    events=''
    if expanded:
        code,clocks,clock_report=bind_attack_clocks(root,code)
        review+=clock_report
        if clocks:
            adapter=clocks+adapter.replace('    umsAutoBound = true;', '    umsAutoBound = true;\n    UMSA_InstallClocks();')
        code,events,event_report=bind_events(root,code)
        review+=event_report
        if events:
            adapter=adapter.replace('UMS_AutoRefresh(); UMS_AutoSave();','UMS_AutoRefresh(); UMS_AutoSave(); UMSE_IO(true);')
            adapter=adapter.replace('UMS_AutoRestore(); }','UMS_AutoRestore(); UMSE_IO(false); }')
        code,runtime,wait_report=expand_waits(root,code,cinema,'\n'.join(locals_.values()))
        review+=wait_report
        runtime,adapter,ai_calls=ai_workers(runtime,adapter)
        if ai_calls: review+=f'AIWorkerCalls\t{ai_calls}\tObserved startup and rate settings\n'
        if runtime:
            adapter=adapter.replace('    UMS_OnWorldRestored(TriggerCreate("UMS_AutoApply"));', '    UMS_OnWorldRestored(TriggerCreate("UMS_AutoApply"));\n    UMSW_Install();')
        code,runtime,repaint,visual_report=visual_bindings(root,code,runtime,cinema)
        code,gates=gate_events(root,code)
        review+=visual_report+f"PauseGuards\t{gates}\tMap event entry points\n"
        adapter=repaint+'\n'+adapter.replace('    umsAutoBound = true;', '    UMS_SetRestoreMode(2);\n    UMSX_Bind(17,TriggerCreate("UMSX_Repaint"));\n    UMSX_Bind(18,TriggerCreate("UMSX_Prepare"));\n    umsAutoBound = true;')
        adapter=adapter.replace('UMS_AutoRefresh(); UMS_AutoSave();','UMS_AutoRefresh(); UMS_AutoSave(); UMSX_SavePresentation(); UMSX_SaveCoverage();')
        # Automatic hooks also run on backup and rollback. Authored callbacks stay isolated.
        for event,idx in [('BeforeSave',16),('WorldRestored',19),('Loaded',20)]:
            adapter=adapter.replace('UMS_On'+event+'(',f'UMSX_Bind({idx},')
            runtime=runtime.replace('UMS_On'+event+'(',f'UMSX_Bind({idx},')
    trigger,load=actions[0]
    trigger.insert(list(trigger).index(load)+1,ET.Element('Action',Type='FunctionCall',Id='AB170001'))
    root.find('Root').insert(0,ET.Element('Item',Type='CustomScript',Id='AB170000'))
    script=ET.SubElement(root,'Element',Type='CustomScript',Id='AB170000')
    if 'void UMSW_Track(' in runtime:
        adapter=re.sub(r'(void UMS_AutoRefresh\(\) \{\n(?:    (?:int|string) \w+;\n|\n)*)',r'\1    uwButtonCount=0;\n',adapter)
        adapter=re.sub(r'UMS_RegisterControl\(k,([^\n;]+)\);',r'UMS_RegisterControl(k,\1); UMSW_Track(k,\1);',adapter)
    if expanded:
        adapter=adapter.replace("UMS_AutoPrepareFields(); UMS_AutoRefresh();", "UMSX_BeginLayout(); UMS_AutoPrepareFields(); UMS_AutoRefresh(); UMSX_EndLayout();")
        # Keep the loader's own full-screen controls outside map observation.
        if cinema:
            original_film=film_source(films)
            adapter=observed_calls(adapter).replace(observed_calls(original_film),original_film)
        else:
            adapter=observed_calls(adapter)
        for elem in root.findall('Element/ScriptCode'):
            if elem.text: elem.text=observed_calls(elem.text)
        # Exclude embedded libraries, including UMS itself, from call rewriting.
        start=code.find('// Global Structures',max(0,code.find('void libA55E0401_InitLib (')))
        if start<0: start=max(0,code.find('trigger gt_'))
        tail=code[start:]
        import collections
        for fn,n in sorted(collections.Counter(m[1] for m in OBS_CALL.finditer(clean(tail))).items()):
            review+=f'ObservedCall\t{n}\t{fn}\n'
        code=code[:start]+observed_calls(tail)
    if events: runtime=events+runtime
    if runtime:
        # Keep cinematic helpers before the workers that reference them.
        film=film_source(films) if cinema else ""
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
        adapter=adapter.replace(film_source(films), "")
        code=code[:at]+adapter+code[at:]
        # An embedded UMS library must be declared before its consumers.
        library_end=code.find('void libA55E0401_InitLib (')
        at=next(m.start() for m in starts if m.start()>library_end)
        adapter=film_source(films)
    code=code[:at]+adapter+'\n'+code[at:]
    if expanded or films:
        review+=f'Cleanup\tDetached GUI nodes\t{prune_actions(root)}\n'
    for path in locals_: review+=f'LocalScript\t{path.as_posix()}\tRead and instrument local calls\n'
    write_copy(source,target,root,code,map_id,bank_review+review,True,locals_,slots)

def write_copy(source,target,root,code,map_id,review,has_adapter,local_files=None,slots=PLAYER_SLOTS):
    """Publish the components folder only after all XML and scripts were written."""
    report=target.with_suffix('.tsv')
    target.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        out=Path(temp)/target.name
        shutil.copytree(source,out)
        for relative,original in (local_files or {}).items():
            changed=observed_calls(instrument(original))
            if changed!=original: (out/relative).write_text(changed,'utf8')
        # Standalone installation. Preserve every bank owned by the map itself.
        banks=out/'BankList.xml'
        bank_root=ET.parse(banks).getroot() if banks.exists() else ET.Element('BankList')
        register_banks(bank_root,map_id,slots)
        ET.indent(bank_root,space='    ')
        ET.ElementTree(bank_root).write(banks,encoding='utf-8',xml_declaration=True)
        ET.indent(root,space='    ')
        ET.ElementTree(root).write(out/'Triggers',encoding='utf-8',xml_declaration=True)
        (out/'MapScript.galaxy').write_text(code,'utf8')
        for loc in out.glob('*.SC2Data/LocalizedData/TriggerStrings.txt'):
            with loc.open('a',encoding='utf8') as f:
                if root.find("Element[@Type='FunctionDef'][@Id='AB220000']") is not None:
                    f.write('\nFunctionDef/Name/AB220000=UMS - Preload map banks\nFunctionDef/Grammar/AB220000=Preload banks for '+map_id+'\n')
                if has_adapter: f.write('CustomScript/Name/AB170000=UMS - Automatic bindings\n')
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
    parser.add_argument('--players',type=lambda s: [int(x) for x in s.split(',')],help='Override human slot IDs, for example 1,3,4')
    parser.add_argument('--dependency',type=Path,action='append',default=[],help='Read declarations from a dependency folder during analysis')
    parser.add_argument('--analyze',action='store_true',help='Write a read-only JSON coverage report beside the components folder')
    parser.add_argument('--expanded',action='store_true',help='Compile supported trigger waits into resumable actions')
    parser.add_argument('--banks-only',action='store_true',help='Install just the literal bank preloads for this map ID')
    args=parser.parse_args()
    if args.dependency and (not args.analyze or not all(p.is_dir() for p in args.dependency)):
        parser.error('--dependency expects an existing directory and --analyze')
    if args.banks_only and (args.source.suffix.lower()=='.galaxy' or args.expanded or args.retain_ui or args.verify_export or args.dialog or args.control):
        parser.error('--banks-only requires a components folder without scenario options')
    try:
        if args.analyze:
            analyze(args.source,args.destination,args.dependency)
        elif args.source.suffix.lower()=='.galaxy':
            if args.retain_ui or args.expanded: parser.error('Expanded and UI retention require components')
            bind(args.source,args.destination or args.source.with_name('Scenario.galaxy'),args.dialog,args.control,args.verify_export)
        else:
            expand(args.source,args.destination or args.source.with_name(args.source.stem+'_UMS.SC2Map'),
                   args.dialog,args.control,args.verify_export,args.retain_ui,args.expanded,args.banks_only,args.players)
    except (OSError,ValueError,ET.ParseError) as error:
        parser.error(str(error))
