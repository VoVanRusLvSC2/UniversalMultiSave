"""Translate the UMS Galaxy subset to editable SC2 TriggerData. Fail on unknown syntax."""
import os,ast
from pycparser import c_parser,c_ast as A
def convert(ns):
    globals().update({k:v for k,v in ns.items() if not k.startswith('__')})
    native=E.parse(os.environ['NATIVE'])
    defs={x.findtext('Identifier'):x for x in native.iter('Element') if x.get('Type')=='FunctionDef'}
    presets={x.findtext('Value'):x.get('Id') for x in native.iter('Element') if x.get('Type')=='PresetValue'}
    txt=Path(os.environ['NAT']).read_text('utf-8-sig')
    # The editor exposes unit wave flags in NativeLib, with signatures in AI.galaxy.
    ai=Path(os.environ['NATIVE']).with_name('AI.galaxy')
    if ai.is_file():
        txt+='\n'+ai.read_text('utf-8-sig')
    signatures={n:(r,[tuple(p.split()[:2]) for p in a.split(',') if p.strip()]) for r,n,a in re.findall(r'native\s+(\w+)\s+(\w+)\s*\(([^)]*)\)',txt)}
    constants={n:t for t,n in re.findall(r'const\s+(\w+)\s+(\w+)',txt)}
    constants.update(true='bool',false='bool',null='null')
    folders={}
    for i,(name,role) in enumerate(zip(['State','Core','Automatic','Combat','Advanced','Registry','Fog','Presentation','Report','Values','Scenario','Scheduler','Director','World','Bank','Interface','Events','Engine bindings'],[7,13,7,4,14,19,18,20,21,25,22,23,28,6,3,10,11,90])):
        folders[name]=make('Category','GUI'+name,f'{i+1:02}. {name}',cats[90])
        label(folders[name],role)
    types='marker soundlink unitfilter camerainfo region byte unitref abilcmd bank bool color doodad fixed order playergroup point string text timer trigger unit unitgroup'
    header=''.join('typedef int '+t+'; ' for t in types.split())
    def parse(src):
        src=re.sub(r'//[^\n]*','',src)
        src=re.sub(r'(\w+)((?:\[\w+\])+)\s+(\w+);',r'\1 \3\2;',src)
        return c_parser.CParser().parse(header+'\n'+src).ext[len(types.split()):]
    def typ(x):
        while not isinstance(x,A.IdentifierType):x=x.type
        return x.names[0]
    def args(fn):return [(typ(x),x.name) for x in fn.decl.type.args.params] if fn.decl.type.args else []
    elements={(e.get('Type'),e.get('Id')):e for e in doc.findall('Element')}
    funcs={}
    refs={}
    aliases=[]
    state={}
    serial=0
    def new(tag):
        nonlocal serial
        serial+=1
        return make(tag,'gui/'+str(serial))
    def var(d,scope,ownerfn=None):
        v=make('Variable',scope+'.'+d.name,d.name,folders['State'] if ownerfn is None else None)
        if ownerfn is not None:ref(ownerfn,'Variable','Variable',v.get('Id'))
        sub(v,'Identifier',d.name)
        vt=sub(v,'VariableType')
        sub(vt,'Type',Value=typ(d))
        a=d.type
        j=0
        while isinstance(a,A.ArrayDecl):
            size=16 if isinstance(a.dim,A.ID) and a.dim.name=='c_maxPlayers' else int(a.dim.value)
            sub(vt,'ArraySize',Dim=str(j),Value=str(size-1))
            j+=1
            a=a.type
        return (typ(d),'Variable',v.get('Id'))
    def define(name,ret,params,folder,ident,display):
        f=make('FunctionDef','gui/'+name,display,folders[folder])
        sub(f,'Identifier',ident)
        label(f,90)
        if folder=="Events":
            loc(f,"Hint","Register a callback. "+hints[name[4:]][1]+".")
        if folder=="Engine bindings":
            engine={"UnitFromId":"Resolve an editor placement ID to its live unit",
                    "StringToText":"Convert a string to display text",
                    "UnitFilter":"Build a native filter from attribute masks",
                    "IntToFixed":"Convert a whole number to a real value",
                    "UIGameMenuItemVisible":"Check whether the chosen F10 slot is already occupied",
                    "UMSOpRemainder":"Return the remainder after integer division",
                    "UMSOpShiftLeft":"Shift the first operand left by the requested bit count",
                    "UMSOpBitOr":"Merge two bit masks",
                    "UMSOpBitAnd":"Keep only flags present in both bit masks"}
            if ident.startswith("TriggerAddEvent"):
                event=re.sub(r"([a-z])([A-Z])",r"\1 \2",ident.removeprefix("TriggerAddEvent")).lower()
                engine[ident]="Listen for the "+event+" event on the specified trigger"
            if ident=="UMSX_ListRows":
                engine[ident]="Save list labels or restore them in order before selecting the saved row"
            if ident in engine:
                loc(f,"Hint",engine[ident]+".")
        sub(f,'FlagAction' if ret=='void' else 'FlagCondition' if ret=='bool' else 'FlagCall')
        if ret!='void':sub(sub(f,'ReturnType'),'Type',Value=ret)
        ps=[]
        for t,k in params:
            p=make('ParamDef','gui/'+name+'/'+k,k)
            sub(p,'Identifier',k)
            sub(sub(p,'ParameterType'),'Type',Value=t)
            ref(f,'Parameter','ParamDef',p.get('Id'))
            ps.append((p.get('Id'),t))
        loc(f,'Grammar',display+'('+', '.join('~'+k+'~' for t,k in params)+')')
        refs[name]=(L,f.get('Id'),ps,ret)
        return f
    for part,src in sources.items():
        for d in parse(src):
            if isinstance(d,A.Decl):
                if isinstance(d.type,A.FuncDecl):continue
                if 'const' in d.quals:
                    aliases.append(src.splitlines()[d.coord.line-2])
                    constants[d.name]=typ(d)
                    continue
                state[d.name]=var(d,'global')
                if d.init:
                    p=new('Param')
                    ref(elements.get(('Variable',state[d.name][2]),doc[-2]),'Value','Param',p.get('Id'))
                    sub(p,'Value',ast.literal_eval(d.init.value) if typ(d)=='string' else d.init.name if isinstance(d.init,A.ID) else d.init.value)
                    sub(p,'ValueType',Type=typ(d))
                continue
            n=d.decl.name
            ret=typ(d.decl)
            params=args(d)
            ident='Gui'+n[4:5].upper()+n[5:]
            if n in info and part!='Events':
                fid,ps=info[n]
                f=elements['FunctionDef',fid]
                f.remove(f.find('FlagNative'))
                f.find('Identifier').text=ident
                refs[n]=(L,fid,ps,ret)
            else:
                f=define(n,ret,params,part,ident,n)
            if n in internal: loc(f,"Hint",internal[n])
            funcs[n]=(f,d)
            if n.startswith('UMS_') or n in ('ums_onClick','ums_onLeave','ums_onMenu','ums_observe','ums_expire','ums_tick','ums_scheduleTick'):
                aliases.append(f"{ret} {n}("+', '.join(t+' '+k for t,k in params)+') { '+('return ' if ret!='void' else '')+'lib'+L+'_gf_'+ident+'('+', '.join(k for t,k in params)+'); }')
    bridge=sub(make('CustomScript','compat','Galaxy API and callback names',folders['Engine bindings']),'ScriptCode','\n'+'\n'.join(aliases)+'\n')
    # NativeLib exposes unit references as units in the GUI. Resolve explicitly in Galaxy.
    signatures['UMSReadReference']=('unit',[('string','name')])
    signatures['UMSWriteReference']=('void',[('string','name'),('unit','value')])
    bridge.text+='''// Resolve a Data Table reference before saving its unit.
unit UMSReadReference(string name) { return UnitRefToUnit(DataTableGetUnitRef(true,name)); }
// Rebind a reference only after the restored unit is available.
void UMSWriteReference(string name,unit value) { DataTableSetUnitRef(true,name,UnitRefFromUnit(value)); }
// Store the current target of a map-owned unit reference.
void UMS_SaveReference(string key,unitref value) { UMS_SaveUnit(key,UnitRefToUnit(value)); }
// Rebuild a reference from a stable snapshot index.
unitref UMS_LoadReference(string key) { return UnitRefFromUnit(UMS_LoadUnit(key)); }
'''
    # Low-level live handle adapters are included in both the mod and standalone SC2Lib.
    from tracked_source import tracked_source
    tracked=tracked_source(base)+'\n'+(base/'mod/VisualState.galaxy').read_text('utf8')+'\n'+(base/'mod/Animation.galaxy').read_text('utf8')+'\n'+(base/'mod/Boards.galaxy').read_text('utf8')
    # Share retirement rules with the map script. The mod also sees controls
    # recreated by the map itself, outside the rewind path.
    reset=(base/'ums_scenario/galaxy/ForgetControl.galaxy').read_text('utf8')
    tracked=reset.rstrip().replace('UMSL47_ForgetControl','ums_resetControl')+'\n'+tracked
    from ums_scenario.semantics.bridge import verify_adapter_globals
    from ui_strings import adapter
    tracked+='\n'+adapter()
    verify_adapter_globals(tracked,state)
    bridge.text+='\n'+tracked+'\n'
    # Typed internal adapters callable from the generated GUI.
    for ret,name,params in re.findall(r'^(bool|void|string|text|int|bank) (UMSX_\w+)\(([^)]*)\) \{',tracked,re.M):
        signatures[name]=(ret,[tuple(a.strip().split()) for a in params.split(',') if a.strip()])
    # Share the original editor's parameter definitions with our hidden native adapters.
    from ums_scenario.analysis.actions import ACTION_IDS,adapter_id
    for name,native_id in ACTION_IDS.items():
        native_node=defs[name.removeprefix('libNtve_gf_')]
        assert native_node.get('Id')==native_id
        ident='UMSX_'+name
        f=make('FunctionDef','observe30/'+name,ident,folders['Engine bindings'])
        assert f.get('Id')==adapter_id(name)
        sub(f,'Identifier',ident)
        label(f,90)
        sub(f,'FlagEvent' if native_node.find('FlagEvent') is not None else 'FlagAction')
        sub(f,'FlagNative')
        sub(f,'FlagHidden')
        result_type=native_node.find('ReturnType')
        if result_type is not None:
            from copy import deepcopy
            f.append(deepcopy(result_type))
        for node in native_node.findall('Parameter'):
            ref(f,'Parameter','ParamDef',node.get('Id'),'Ntve')
        loc(f,'Grammar',ident+'('+', '.join('~'+native.findtext("Element[@Type='ParamDef'][@Id='"+node.get('Id')+"']/Identifier",default='arg')+'~' for node in native_node.findall('Parameter'))+')')
    def resolve(n):
        if n in refs:return refs[n]
        r,ps=signatures.get(n,('void',[]))
        e=defs.get(n)
        if e is not None and (n not in signatures or (e.find('FlagNative') is not None and e.find('FlagEvent') is None and len(e.findall('Parameter'))==len(ps))):
            refs[n]=('Ntve',e.get('Id'),[(p.get('Id'),ps[i][0] if ps else None) for i,p in enumerate(e.findall('Parameter'))],r)
        else:
            assert n in signatures,n
            f=define(n,r,ps,'Engine bindings',n,n)
            sub(f,'FlagNative')
            sub(f,'FlagHidden')
        return refs[n]
    def template(key,ret,expr,params=[]):
        if key not in refs:
            ident='UMSOp'+{'%':'Remainder','<<':'ShiftLeft','|':'BitOr','&':'BitAnd'}[key.split()[-1]]
            f=define(key,ret,params,'Engine bindings',ident,ident[5:])
            sub(f,'FlagHidden')
            sub(f,'FlagNative')
            bridge.text+='int '+ident+'(int a, int b) { return '+expr.replace('#PARAM(a)','a').replace('#PARAM(b)','b')+'; }\n'
        return key
    def typeof(x):
        if isinstance(x,A.ArrayRef):return typeof(x.name)
        if isinstance(x,A.ID):return symbols[x.name][0] if x.name in symbols else constants.get(x.name,'int')
        if isinstance(x,A.Constant):return {'string':'string','double':'fixed','int':'int'}[x.type]
        if isinstance(x,A.FuncCall):return resolve(x.name.name)[3]
        if isinstance(x,A.UnaryOp):return 'bool' if x.op=='!' else typeof(x.expr)
        if isinstance(x,A.BinaryOp):
            if x.op in ['==','!=','<','>','<=','>=','&&','||']:return 'bool'
            a,b=typeof(x.left),typeof(x.right)
            return 'fixed' if 'fixed' in (a,b) else a
        raise ValueError(x)
    def emit(parent,n,values,branch=None):
        lib,fid,ps,_=resolve(n)
        assert len(values)==len(ps),(n,ps,values)
        c=new('FunctionCall')
        ref(parent,'FunctionCall','FunctionCall',c.get('Id'))
        ref(c,'FunctionDef','FunctionDef',fid,lib)
        if branch:ref(c,'SubFunctionType','SubFuncType',branch,'Ntve')
        for (pid,t),x in zip(ps,values):
            p=new('Param')
            ref(c,'Parameter','Param',p.get('Id'))
            ref(p,'ParameterDef','ParamDef',pid,lib)
            if isinstance(x,A.ID) and x.name=='null':
                if n=='Comparison' or n.startswith('SetVariable'):t=typeof(values[0])
                if n=='Return':t=typ(d.decl)
            value(p,x,t)
        return c
    def value(p,x,t=None,branch=None):
        if isinstance(x,str):
            ref(p,'Preset','PresetValue',presets[x],'Ntve')
        elif isinstance(x,(A.ID,A.ArrayRef)) and (isinstance(x,A.ArrayRef) or x.name in symbols):
            indices=[]
            while isinstance(x,A.ArrayRef):
                indices.insert(0,x.subscript)
                x=x.name
            _,kind,idx=symbols[x.name]
            ref(p,'Parameter' if kind=='ParamDef' else 'Variable',kind,idx)
            for i in indices:
                arg=new('Param')
                ref(p,'Array','Param',arg.get('Id'))
                value(arg,i,'int')
        elif isinstance(x,A.ID):
            if x.name in ('true','false'):
                sub(p,'Value',x.name)
                sub(p,'ValueType',Type='bool')
            elif x.name=='null':
                ref(p,'Preset','PresetValue',{'marker':'21ECAF71','camerainfo':'B7F3795B','region':'F5E3F3AD','unitref':'00000092','timer':'80CC2F64','trigger':'00000542','playergroup':'7D49CEF9','unit':'00000092','point':'568CBBF1','bank':'BFF08621','order':'99AB77FB','unitgroup':'7EDF376B','string':'72E1E8E7'}[t],'Ntve')
            elif x.name in presets:ref(p,'Preset','PresetValue',presets[x.name],'Ntve')
            else:raise ValueError(x.name)
        elif isinstance(x,A.Constant):
            sub(p,'Value',ast.literal_eval(x.value) if x.type=='string' else x.value)
            sub(p,'ValueType',Type=typeof(x))
        elif isinstance(x,A.FuncCall):
            emit(p,x.name.name,x.args.exprs if x.args else [],branch)
        elif isinstance(x,A.UnaryOp):
            if x.op=='!':value(p,A.BinaryOp('==',x.expr,A.ID('false')),branch=branch)
            elif x.op=='-':value(p,A.BinaryOp('-',A.Constant('int','0'),x.expr),branch=branch)
            else:raise ValueError(x)
        elif isinstance(x,A.BinaryOp):
            op=x.op
            a,b=x.left,x.right
            if op in ['==','!=','<','>','<=','>=']:
                emit(p,'Comparison',[a,op,b],branch)
            elif op in ['&&','||']:emit(p,'AndOr',[a,op,b],branch)
            elif typeof(x) in ('string','text'):
                emit(p,'CombineStrings' if typeof(x)=='string' else 'CombineText',[a,b],branch)
            elif op in ('+','-','*','/'):
                emit(p,'ArithmeticReal' if typeof(x)=='fixed' else 'ArithmeticInt',[a,op,b],branch)
            else:
                emit(p,template('Integer '+op,'int','(#PARAM(a) '+op+' #PARAM(b))',[('int','a'),('int','b')]),[a,b],branch)
        else:raise ValueError(x)

    def statements(parent,x,branch=None):
        if x is None:return
        if isinstance(x,A.Compound):
            for y in x.block_items or []:statements(parent,y,branch)
        elif isinstance(x,A.Decl):
            symbols[x.name]=var(x,n,f)
            if x.init:statements(parent,A.Assignment('=',A.ID(x.name),x.init),branch)
        elif isinstance(x,A.Assignment):
            right=x.rvalue if x.op=='=' else A.BinaryOp(x.op[:-1],x.lvalue,x.rvalue)
            emit(parent,'SetVariableParam' if isinstance(x.lvalue,A.ID) and symbols[x.lvalue.name][1]=='ParamDef' else 'SetVariable',[x.lvalue,right],branch)
        elif isinstance(x,A.FuncCall):value(parent,x,branch=branch)
        elif isinstance(x,A.Return):emit(parent,'Return' if x.expr else 'SkipRemaining',[x.expr] if x.expr else [],branch)
        elif isinstance(x,(A.If,A.While)):
            loop=isinstance(x,A.While)
            c=emit(parent,'While' if loop else 'IfThenElse',[],branch)
            cond=x.cond
            if not isinstance(cond,A.BinaryOp) or cond.op in ('&&','||'):
                cond=A.BinaryOp('==',cond,A.ID('true'))
            value(c,cond,branch='20298AEC' if loop else '00000003')
            if loop:statements(c,x.stmt,'A1B37466')
            else:
                statements(c,x.iftrue,'00000004')
                statements(c,x.iffalse,'00000005')
        else:raise ValueError(x)
    for n,(f,d) in funcs.items():
        symbols=state.copy()
        for (t,k),(idx,_) in zip(args(d),refs[n][2]):symbols[k]=(t,'ParamDef',idx)
        statements(f,d.body)
    print(len(funcs),'GUI bodies',len(state),'global variables',serial,'call and parameter nodes')

