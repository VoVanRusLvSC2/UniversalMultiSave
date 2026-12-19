"""Audit generated code by comparing normalized Galaxy expression trees."""
import sys,re,ast
from pathlib import Path
from pycparser import c_parser,c_ast as A
src='\n'.join(Path(n+'.galaxy').read_text('utf8') for n in ('Core','Automatic','Combat','Advanced','Registry','Fog','Presentation','Report','Values','Scenario','Scheduler','Director','World','Bank','Interface'))
src+='\n'+'\n'.join('void UMS_On%s(trigger t) { ums_hook(t,%d); }'%(s,i) for i,s in enumerate('Ready BeforeSave Saved BeforeLoad WorldRestored Loaded Error Exit ScenarioRestoreStarted TriggerStatesRestored VariablesRestored MissionPhaseRestored SequencesRestored AIRestoreRequested SceneRestoreRequested ScenarioRestored'.split()))
out=Path(sys.argv[1]).read_text('utf-8-sig')
names={('libA55E0401_gf_Gui'+n[4].upper()+n[5:]):n for n in re.findall(r'^\w+ ((?:UMS|ums)_\w+)\(',src,re.M)}
types='marker soundlink unitfilter camerainfo region byte unitref abilcmd bank bool color doodad fixed order playergroup point string text timer trigger unit unitgroup'
header=''.join('typedef int '+t+'; ' for t in types.split())
def functions(s):
    s=re.sub(r'//[^\n]*','',s)
    s=re.sub(r'(\w+)((?:\[\w+\])+)\s+(\w+);',r'\1 \3\2;',s)
    s=re.sub(r'^include.*','',s,flags=re.M)
    return {f.decl.name:f for f in c_parser.CParser().parse(header+'\n'+s).ext if isinstance(f,A.FuncDef)}
def norm(x):
    if x is None:return None
    if isinstance(x,A.If):
        negative=norm(x.iffalse)
        if isinstance(x.iffalse,A.If):negative=(negative,)
        return ('If',norm(x.cond),norm(x.iftrue),negative)
    if isinstance(x,A.Compound):
        return tuple(v for a in x.block_items or [] if (v:=norm(a))!=None)
    if isinstance(x,A.Decl):return ('=',x.name,norm(x.init)) if x.init else None
    if isinstance(x,A.ID):
        if x.name=='ums_bankName':return '"UniversalMultiSave"'
        return names.get(x.name,re.sub('^(libA55E0401_gv_|lp_|lv_)','',x.name))
    if isinstance(x,A.Constant):return ('real',__import__('decimal').Decimal(x.value)) if x.type=='double' else x.value
    if isinstance(x,A.Assignment):
        a,b=norm(x.lvalue),norm(x.rvalue)
        return ('=',a,b if x.op=='=' else (x.op[:-1],a,b))
    if isinstance(x,A.BinaryOp):
        a,b=norm(x.left),norm(x.right)
        if x.op=='==' and b=='true':return a
        return (x.op,a,b)
    if isinstance(x,A.UnaryOp):
        return ('==',norm(x.expr),'false') if x.op=='!' else ('-','0',norm(x.expr))
    if isinstance(x,A.FuncCall):
        name=norm(x.name)
        ops={'UMSOpRemainder':'%','UMSOpShiftLeft':'<<','UMSOpBitAnd':'&','UMSOpBitOr':'|'}
        return (ops.get(name,name),*(norm(a) for a in (x.args.exprs if x.args else [])))
    return (type(x).__name__,*(norm(y) for _,y in x.children()))
a,b=functions(src),functions(out)
bad=0
def diff(x,y):
    if x==y:return
    if type(x)==type(y)==tuple and len(x)==len(y):
        for l,r in zip(x,y):
            if l!=r:return diff(l,r)
    print(str(x)[:95],'=>',str(y)[:95])
for k,n in names.items():
    x,y=norm(a[n].body),norm(b[k].body)
    if x!=y:
        print(n,end=' ')
        diff(x,y)
        bad+=1
print(len(names),'bodies checked.',bad,'differences')
assert not bad and len(names)>=152 and len(names)==len(a)


