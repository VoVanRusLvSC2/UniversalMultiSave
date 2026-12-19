"""Generate typed Galaxy handlers from a map script before embedding UMS."""
import re,hashlib,sys
from pathlib import Path
from collections import Counter

def generate(code,report):
    decl=r'^ *(\w+)((?:\[\d+\])*) +(%s)\s*(?:=[^;\n]*)?;'
    structs={k:re.findall(decl%r'lv_\w+',body,re.M)
             for k,body in re.findall(r'^struct (\w+) \{(.*?)^\};',code,re.M|re.S)}
    roots=re.findall(decl.replace('^ *','^')%r'gv_\w+',code,re.M)
    assert roots,'No GUI global declarations'
    handles={name:kind for name,kind in re.findall(r'\b((?:gv|lv)_\w+)(?:\[[^\n;]*?\])* = (DialogControl|Dialog|TimerWindow|Ping|Cutscene|Objective)LastCreated\(',code)}
    handles.update(re.findall(r'\b((?:gv|lv)_\w+)(?:\[[^\n;]*?\])* = c_invalid(DialogControl|Dialog|Objective|Ping)Id;',code))
    handles.update((x,'Cutscene') for x in re.findall(r'\b(lv_\w+) = c_cutsceneNone;',code))
    types=dict(int='Int',fixed='Real',string='String',bool='Bool',unit='Unit',unitgroup='Group',point='Point')
    rows=[]
    def visit(t,dims,name,path,loops):
        path+=name
        loops=list(loops)
        for size in re.findall(r'\d+',dims):
            i='i'+str(len(loops))
            loops.append((i,size))
            path+='['+i+']'
        if t in structs:
            for field in structs[t]: visit(*field,path+'.',loops)
            return
        if t=='int' and name in handles: t=handles[name]
        rows.append((path,t,loops))
    for root in roots: visit(*root,'',[])
    supported=set(types)|{'Objective','playergroup','timer'}
    report.write_text('Mode\tType\tField\n'+''.join(('Auto' if t in supported else 'Skip')+'\t'+t+'\t'+p+'\n' for p,t,_ in rows),'utf-8-sig')
    print('Auto',Counter(t for _,t,_ in rows if t in supported),'Skip',Counter(t for _,t,_ in rows if t not in supported))
    lines=[]
    for save in (True,False):
        lines+=['// Generated map state adapter.','void UMS_Auto'+('Save' if save else 'Restore')+'() {','    string k;','    int p;','    int mask;','    fixed left;' if not save else '']
        lines+=['    int i%d;'%i for i in range(max((len(a) for _,_,a in rows),default=0))]
        keys=set()
        for path,t,loops in rows:
            if t not in supported: continue
            key='A'+hashlib.sha256((path+t).encode()).hexdigest()[:12]
            assert key not in keys
            keys.add(key)
            pad='    '
            for i,size in loops:
                lines += [pad+i+'=0;',pad+f'while ({i}<{size}) {{']
                pad+='    '
            v=path
            lines.append(pad+'k="'+key+'"'+''.join('+"_"+IntToString('+i+')' for i,_ in loops)+';')
            if t=='point':
                stmt=(f'UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ UMS_SavePoint(k,{v}); }}' if save else f'if (UMS_LoadBool(k)) {{ {v}=UMS_LoadPoint(k); }} else {{ {v}=null; }}')
            elif t in types:
                fn=types[t]
                stmt=f'UMS_Save{fn}(k,{v});' if save else f'{v}=UMS_Load{fn}(k);'
            elif t=='Objective':
                stmt=(f'if ({v}>0) {{ UMS_SaveInt(k,ObjectiveGetState({v})+1); }}' if save else
                      f'if ({v}>0 && UMS_LoadInt(k)>0) {{ ObjectiveSetState({v},UMS_LoadInt(k)-1); }}')
            elif t=='timer':
                stmt=(f'if ({v}!=null) {{ UMS_SaveReal(k,TimerGetRemaining({v})); UMS_SaveBool(k,TimerIsPaused({v})); }}' if save else
                      f'if ({v}!=null) {{ left=UMS_LoadReal(k); if (left>0.0) {{ TimerStart({v},left,false,c_timeGame); }} TimerPause({v},left<=0.0 || UMS_LoadBool(k)); }}')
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
bool UMS_AutoCapture(bool testConds, bool runActions) {
    if (runActions) { UMS_AutoSave(); }
    return true;
}
bool UMS_AutoApply(bool testConds, bool runActions) {
    if (runActions) { UMS_AutoRestore(); }
    return true;
}
bool umsAutoBound = false;
void UMS_AutoBind() {
    if (umsAutoBound) { return; }
    umsAutoBound = true;
    UMS_OnBeforeSave(TriggerCreate("UMS_AutoCapture"));
    UMS_OnWorldRestored(TriggerCreate("UMS_AutoApply"));
}
""")
    return '\n'.join(lines)+'\n' 

if __name__=='__main__':
    if len(sys.argv)!=3:
        sys.exit('Usage: python autostate.py MapScript.galaxy AutoState.galaxy')
    dest=Path(sys.argv[2])
    if dest.resolve()==Path(sys.argv[1]).resolve():
        sys.exit('Choose a separate output file')
    dest.write_text(generate(Path(sys.argv[1]).read_text('utf-8-sig'),dest.with_suffix('.tsv')),'utf8')
