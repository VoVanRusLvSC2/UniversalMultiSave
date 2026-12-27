// Children of an engine-owned panel are recreated by a unique startup
// callback. Prove the publication, relative attachment and every later use
// before trusting the new session's handles. Never replay that callback.
function umsStockParts(file,startup,panels,slots,ctx) {
    if(!panels.length || !slots.length) return [];
    const {tag,spell,call,defs,localNames,hiddenCalls,sdkUI,refs,strings,shadowedConstants,preservesLast}=ctx;
    const plans=new Map(), collisions=new Set(), roots=new Set();
    const available=name=>!defs.has(name) && !hiddenCalls.has(name) && !shadowedConstants.has(name);
    const builtin=(n,id,count)=>call(n)===id && available(id) && n.arguments.length===count;
    const cursor=n=>builtin(n,"IntLoopCurrent",0) || builtin(n,"IntLoopCurrentDeprecated",0);
    const last=n=>builtin(n,"DialogControlLastCreated",0) && sdkUI(n);
    const plain=n=>tag(n)==="Identifier" ||
        (tag(n)==="PropertyAccessExpression" && tag(n.expression)==="Identifier");
    const number=n=>tag(n)==="NumericLiteral" && /^(0|[1-9][0-9]{0,2})$/.test(spell(n))?Number(spell(n)):-1;
    const all=n=>builtin(n,"PlayerGroupAll",0);
    const root=x=>x.split(".")[0];
    const current=(n,name,k)=>builtin(n,name,k) && last(n.arguments[0]);
    const image="libNtve_gf_SetDialogItemImage", label="libNtve_gf_SetDialogItemText";
    const setter=(n,type)=>builtin(n,type==="Image"?image:label,3);
    const assign=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=";
    function anchor(n,loop) {
        while(tag(n)==="ParenthesizedExpression") n=n.expression;
        if(!loop) return number(n);
        if(cursor(n)) return 0;
        if(tag(n)==="BinaryExpression" && spell(n.operatorToken)==="+" && cursor(n.left)) return number(n.right);
        return -1;
    }
    // A hook in another startup callback must be registered first on the
    // same straight-line call chain. Check the actual target again at load.
    function earlier(provider,chain) {
        if(provider[0]===chain[0]) return true;
        let i=provider.length-1, j=chain.length-1;
        if(provider[i]!==chain[j]) return false;
        while(i>1 && j>1 && provider[i]===chain[j]) {i--;j--;}
        return i>=2 && j>=2 && refs.get(provider[i])?.[0]?.pos<refs.get(chain[j])?.[0]?.pos;
    }
    function collect(stmts,chain,loop) {
        for(let i=0;i<stmts.length;i++) {
            const make=stmts[i].expression;
            if(!builtin(make,"DialogControlCreateInPanel",2) || !sdkUI(make) || !plain(make.arguments[0])) continue;
            const host=spell(make.arguments[0]), kind=spell(make.arguments[1]);
            if(!["c_triggerControlTypeImage","c_triggerControlTypeLabel"].includes(kind) || !available(kind) ||
               !panels.some(([p,,,fn,handle])=>p===host && fn===chain[0] && handle===chain[1])) continue;
            const type=kind.slice("c_triggerControlType".length);
            let pos=null,size=false,base=false;
            for(let j=i+1;j<stmts.length;j++) {
                const e=stmts[j].expression;
                if(assign(e) && last(e.right)) {
                    const next=stmts[j+1]?.expression;
                    const replaces=["DialogControlCreateInPanel","DialogControlCreate"].includes(call(next)) &&
                       sdkUI(next) && plain(next.arguments[0]) && tag(next.arguments[1])==="Identifier";
                    if(!pos || !size || type==="Image" && !base ||
                       !(replaces || (!loop && umsLoopTakesCursor(stmts,j+1,ctx,true)))) break;
                    const dest=loop?e.left.expression:e.left;
                    if(!plain(dest) || loop && (tag(e.left)!=="ElementAccessExpression" ||
                       !cursor(e.left.argumentExpression))) break;
                    const key=spell(dest);
                    if(localNames.has(root(key)) || plans.has(key)) collisions.add(key);
                    roots.add(root(key));
                    plans.set(key,{key,host,kind,type,chain,loop,pos,bind:e,cleared:false,writes:0});
                    break;
                }
                if(current(e,"DialogControlSetPositionRelative",7) && !pos && all(e.arguments[1])) {
                    const target=e.arguments[3];
                    if(tag(target)!=="ElementAccessExpression" || !plain(target.expression)) break;
                    const slot=spell(target.expression), offset=anchor(target.argumentExpression,loop);
                    if(offset<0 || !slots.some(([k,,,,...provider])=>slot===k && earlier(provider,chain))) break;
                    pos=[slot,offset];
                } else if(current(e,"DialogControlSetSize",4) && !size && all(e.arguments[1])) size=true;
                else if(setter(e,type) && last(e.arguments[0]) && all(e.arguments[2])) base=true;
                else if(!(type==="Image" && (current(e,"libNtve_gf_SetDialogItemDesaturated",3) ||
                        current(e,"libNtve_gf_SetDialogItemImageType",3)) && all(e.arguments[2]))) break;
                // A user call in a setter argument can silently replace LastCreated.
                if(!umsEveryNode(e,n=>n===e || tag(n)!=="CallExpression" ||
                    all(n) || last(n) || cursor(n))) break;
            }
        }
    }
    for(const [block,chain] of startup) {
        const body=block.statements;
        if(!body.some(s=>call(s.expression)==="DialogControlCreateInPanel")) continue;
        if(!umsEveryNode(block,n=>tag(n)!=="CallExpression" ||
                preservesLast(call(n)) || sdkUI(n) || (available(call(n)) &&
                [umsDialogNeutral,umsControlArguments,umsControlTail].some(a=>a.get(call(n))===n.arguments.length)))) continue;
        // An early return would leave a different subset of handles live on
        // another run. Only the standard run-actions guard may bypass setup.
        const run=spell(block.parent.parameters[1].name);
        const guard=body.filter(s=>tag(s)==="IfStatement" && !s.elseStatement &&
            tag(s.expression)==="PrefixUnaryExpression" && spell(s.expression).startsWith("!") &&
            spell(s.expression.operand)===run && s.thenStatement.statements?.length===1 &&
            tag(s.thenStatement.statements[0])==="ReturnStatement" &&
            s.thenStatement.statements[0].expression && spell(s.thenStatement.statements[0].expression)==="true");
        if(guard.length>1 || !umsEveryNode(block,n=>{
            if(["ContinueStatement","BreakStatement"].includes(tag(n))) return false;
            if(tag(n)!=="ReturnStatement") return true;
            return n===body.at(-1) || guard.length===1 && n.parent?.parent===guard[0];
        })) continue;
        collect(body,chain,null);
        for(let i=1;i<body.length-1;i++) {
            const loop=body[i], begin=body[i-1].expression;
            if(tag(loop)!=="ForStatement" || loop.initializer || !builtin(begin,"IntLoopBegin",2) ||
               !builtin(body[i+1].expression,"IntLoopEnd",0) || !builtin(loop.incrementor,"IntLoopStep",0) ||
               tag(loop.condition)!=="PrefixUnaryExpression" || !spell(loop.condition).startsWith("!") ||
               !builtin(loop.condition.operand,"IntLoopDone",0) || tag(loop.statement)!=="Block") continue;
            const [low,high]=begin.arguments.map(number);
            if(low<0 || high<low || high>=512 || !umsEveryNode(loop.statement,n=>tag(n)!=="CallExpression" ||
                  !["IntLoopBegin","IntLoopEnd","IntLoopStep"].includes(call(n)))) continue;
            collect(loop.statement.statements,chain,[low,high+1]);
        }
    }
    if(!plans.size || !available("c_invalidDialogControlId")) return [];
    function init(stmt,plan) {
        if(plan.loop) {
            const loop=stmt.parent?.parent;
            if(tag(loop)!=="ForStatement" || loop.statement?.statements?.length!==1) return false;
            stmt=loop;
        }
        const fn=stmt.parent?.parent;
        if(tag(fn)!=="FunctionDeclaration") return false;
        const id=spell(fn.name), sites=refs.get(id);
        if(sites?.length!==1 || defs.get(id)!==fn || plan.chain.includes(id) || strings.has(id)) return false;
        const invoke=sites[0].parent, parent=invoke.parent?.parent?.parent;
        const pos=plan.chain.findIndex((key,i)=>i>=3 && defs.get(key)===parent);
        return pos>=3 && call(invoke)===id && invoke.expression===sites[0] &&
            tag(invoke.parent)==="ExpressionStatement" && invoke.parent.parent===parent.body &&
            invoke.end<refs.get(plan.chain[pos-1])?.[0]?.pos;
    }
    umsEveryNode(file,n=>{
        if(tag(n)!=="Identifier" || !roots.has(spell(n))) return true;
        const p=n.parent;
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file && !p.initializer) return true;
        const base=tag(p)==="PropertyAccessExpression" && p.expression===n?p:n;
        const plan=plans.get(spell(base));
        if(!plan) {
            if(base===n) for(const key of plans.keys()) if(root(key)===spell(n)) collisions.add(key);
            return true;
        }
        const value=plan.loop?base.parent:base, use=value.parent;
        if(plan.loop && (tag(value)!=="ElementAccessExpression" || value.expression!==base)) collisions.add(plan.key);
        else if(use===plan.bind && use.left===value) return true;
        else if(assign(use) && use.left===value && spell(use.right)==="c_invalidDialogControlId" &&
                !plan.cleared && init(use.parent,plan)) plan.cleared=true;
        else if(setter(use,plan.type) && use.arguments[0]===value) plan.writes++;
        else collisions.add(plan.key);
        return true;
    });
    return [...plans.values()].filter(p=>!collisions.has(p.key) && p.cleared && p.writes)
        .map(p=>[p.key,p.host,p.kind,...p.pos,p.loop,p.writes,...p.chain]);
}
