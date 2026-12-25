// An anchor created by a private map initializer may outlive its local
// variable. Project only direct scalar handoffs and their layout consumers.
function umsStartupAnchors(file,{tag,spell,call,defs,hiddenCalls,sdkUI,stockType,strings,referenced,claimTail,controlParent,startupCaptions,safeArguments,startupWindows,shadowedConstants,localNames,startupPositions}) {
    const result=[];
    if (["TriggerCreate","TriggerAddEventMapInit"].some(n=>defs.has(n)||hiddenCalls.has(n))) return result;
    const eq=n=>tag(n)==="BinaryExpression" && tag(n.operatorToken)==="EqualsToken";
    const refs=new Map();
    function track(name) { if (!refs.has(name)) refs.set(name,[]); }
    const candidates=[];
    for (const [name,fn] of defs) {
        const literal=strings.get(name);
        if (!fn || !literal || referenced.has(name) || spell(fn.type)!=="bool" ||
            fn.parameters.length!==2 || !fn.parameters.every(p=>spell(p.type)==="bool") ||
            !fn.body.statements.some(s=>tag(s)==="ForStatement" || ["DialogControlSetPositionRelative","DialogControlHookupStandard"].includes(call(s.expression)))) continue;
        const create=literal.parent, assign=create.parent, block=assign?.parent?.parent;
        if (call(create)!=="TriggerCreate" || create.arguments.length!==1 || !eq(assign) ||
            assign.right!==create || tag(assign.left)!=="Identifier" ||
            tag(assign.parent)!=="ExpressionStatement" || tag(block?.parent)!=="FunctionDeclaration") continue;
        const handle=spell(assign.left);
        track(handle);
        candidates.push({name,fn,handle,assign,block});
    }
    if (!candidates.length) return result;
    // A once-only event is insufficient if its registration can run twice.
    // Trace direct top-level calls all the way to the engine entry point.
    for (const name of defs.keys()) track(name);
    const stack=[file];
    while(stack.length) {
        const node=stack.pop();
        if (tag(node)==="Identifier") {
            if (tag(node.parent)!=="FunctionDeclaration" || node.parent.name!==node)
                refs.get(spell(node))?.push(node);
        }
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
    }
    function startup(fn,chain) {
        while (tag(fn)==="FunctionDeclaration") {
            const name=spell(fn.name), sites=refs.get(name);
            if (defs.get(name)!==fn || strings.has(name) || chain.includes(name)) return false;
            chain.push(name);
            if (name==="InitMap") return !sites.length;
            if (sites.length!==1) return false;
            const invoke=sites[0].parent, statement=invoke.parent;
            if (call(invoke)!==name || invoke.expression!==sites[0] ||
                tag(statement)!=="ExpressionStatement" || tag(statement.parent)!=="Block") return false;
            fn=statement.parent.parent;
        }
        return false;
    }
    for (const {name,fn,handle,assign,block} of candidates) {
        const chain=[name,handle], uses=refs.get(handle);
        const decl=uses.find(n=>tag(n.parent)==="VariableDeclaration" && n.parent.parent===file &&
            n.parent.name===n && spell(n.parent.type)==="trigger" && !n.parent.initializer);
        const event=uses.find(n=>call(n.parent)==="TriggerAddEventMapInit" && n.parent.arguments.length===1 &&
            tag(n.parent.parent)==="ExpressionStatement" && n.parent.parent.parent===block);
        if (!decl || !event || uses.length!==3 || event.pos<assign.end || !startup(block.parent,chain)) continue;
        const body=fn.body.statements, locals=new Map();
        for(const s of body) {
            if (tag(s)==="VariableDeclaration" && spell(s.type)==="int" && !s.initializer)
                locals.set(spell(s.name),{decl:s.name,uses:[]});
        }
        umsStartupPositions(file,body,chain,startupPositions,
            {tag,spell,call,sdkUI,defs,hiddenCalls,refs,localNames,shadowedConstants,strings});
        umsStartupWindows(file,body,chain,refs,startupWindows,
            {tag,spell,call,defs,hiddenCalls,sdkUI,stockType,shadowedConstants,localNames,strings});
        umsStartupCaptions(body,chain,decl.parent.end,startupCaptions,
            {tag,spell,call,sdkUI,stockType,safeArguments});
        result.push(...umsLoopAnchors(body,locals,chain,decl.parent.end,
            {tag,spell,call,sdkUI,defs,hiddenCalls,stockType,controlParent}));
        const work=[fn];
        while(work.length) {
            const n=work.pop();
            if(tag(n)==="Identifier") {
                const local=locals.get(spell(n));
                if(local && n!==local.decl) local.uses.push(n);
            }
            sdk_utils.forEachChild(n,c=>{work.push(c);});
        }
        for(const [id,local] of locals) {
            let claim=null, valid=true, linked=false;
            const positions=[];
            for(const use of local.uses.sort((a,b)=>a.pos-b.pos)) {
                const expr=use.parent, s=expr.parent;
                if(tag(s)!=="ExpressionStatement" || s.parent!==fn.body) {valid=false;break;}
                if(!claim && eq(expr) && expr.left===use) {
                    if(spell(expr.right)==="c_invalidDialogControlId") continue;
                    const i=body.indexOf(s);
                    let before=i-1;
                    while (before>=0) {
                        const setter=body[before].expression;
                        if (!["DialogControlSetVisible","DialogControlSetPositionRelative"].includes(call(setter)) ||
                            !sdkUI(setter) || call(setter.arguments[0])!=="DialogControlLastCreated" ||
                            !sdkUI(setter.arguments[0])) break;
                        if (tag(body[before])!=="ExpressionStatement" ||
                            claimTail([body[before]],0,use,new Set())!==1) break;
                        if (call(setter)==="DialogControlSetPositionRelative") linked=true;
                        before--;
                    }
                    if(call(expr.right)!=="DialogControlLastCreated" || !sdkUI(expr.right) ||
                        before<0 || tag(body[before])!=="ExpressionStatement" || !stockType(body[before].expression)) {valid=false;break;}
                    claim=use;
                    const next=body[i+1]?.expression;
                    linked=linked || (call(next)==="DialogControlSetPositionRelative" && sdkUI(next) &&
                        call(next.arguments[0])==="DialogControlLastCreated" && sdkUI(next.arguments[0]));
                } else if(claim && call(expr)==="DialogControlSetPositionRelative" &&
                        sdkUI(expr) && expr.arguments[3]===use) linked=true;
                else {valid=false;break;}
                positions.push(use.pos);
            }
            if(valid && claim && linked && decl.parent.end<claim.pos)
                result.push([chain,id,decl.parent.end,positions]);
        }
    }
    return result;
}

// A caption can be positioned against a named control without ever being
// assigned a variable. Capture its handle while it is still LastCreated.
// Never rerun the constructor, style setter, or the player's callback.
function umsStartupCaptions(body,chain,decl,output,{tag,spell,call,sdkUI,stockType,safeArguments}) {
    const direct=(i,name)=>{
        const stmt=body[i], expr=stmt?.expression;
        return stmt && tag(stmt)==="ExpressionStatement" && tag(expr)==="CallExpression" &&
            call(expr)===name && sdkUI(expr) ? expr : null;
    };
    const usesLast=expr=>expr && call(expr.arguments[0])==="DialogControlLastCreated" &&
        sdkUI(expr.arguments[0]) && safeArguments(expr.arguments.slice(1));
    let ordinal=0;
    for(let i=0;i<body.length;i++) {
        const label=direct(i,"libNtve_gf_CreateDialogItemLabel");
        if(!label) continue;
        ordinal++;
        if(decl>=body[i].end || !safeArguments(label.arguments)) continue;
        let j=i+1;
        const style=direct(j,"libNtve_gf_SetDialogItemStyle");
        if(style) {
            if(!usesLast(style) || tag(style.arguments[1])!=="StringLiteral") continue;
            j++;
        }
        const place=direct(j,"DialogControlSetPositionRelative");
        if(!usesLast(place) || tag(place.arguments[3])!=="Identifier") continue;
        // A later handoff could give the same handle two owners. Stop at
        // a fresh constructor whose arguments cannot access this label.
        const next=body[j+1];
        if(!next || tag(next)!=="ExpressionStatement" || tag(next.expression)!=="CallExpression" ||
            !stockType(next.expression) || !safeArguments(next.expression.arguments)) continue;
        output.push({chain,ordinal,decl,stop:body[i].end});
    }
}

// A field can escape through the implicit last-created cursor even when its
// explicit references are private. Prove both lifetimes before certification.
function umsDecorations(file,names,{tag,spell,call,sdkUI,localNames}) {
    const uses=new Map(names.filter(n=>!localNames.has(n)).map(n=>[n,[]]));
    if (!uses.size) return [];
    const work=[file], result=[];
    while(work.length) {
        const node=work.pop();
        if(tag(node)==="Identifier") uses.get(spell(node))?.push(node);
        sdk_utils.forEachChild(node,c=>{work.push(c);});
    }
    const setters=new Set(["DialogControlSetVisible","DialogControlSetPositionRelative",
        "libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemStyle"]);
    function safeUse(expr,node) {
        return sdkUI(expr) && setters.has(call(expr)) &&
            (expr.arguments[0]===node || (call(expr)==="DialogControlSetPositionRelative" && expr.arguments[3]===node));
    }
    function last(expr) {return call(expr)==="DialogControlLastCreated" && sdkUI(expr);}
    function readsLast(n) {
        if(last(n)) return true;
        let found=false;
        sdk_utils.forEachChild(n,c=>{if(readsLast(c)) found=true;});
        return found;
    }
    for (const [name,nodes] of uses) {
        let claim, valid=true;
        const effects=new Set();
        for(const node of nodes) {
            const p=node.parent;
            if(tag(p)==="VariableDeclaration" && p.name===node && !p.initializer) continue;
            if(tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=" &&
               tag(p.parent)==="ExpressionStatement") {
                if(spell(p.right)==="c_invalidDialogControlId") continue;
                if(!claim && last(p.right)) {claim=p.parent;continue;}
            }
            if(safeUse(p,node)) { effects.add(call(p)); continue; }
            valid=false;break;
        }
        if(!valid || !claim || tag(claim.parent)!=="Block") continue;
        const body=claim.parent.statements, at=body.indexOf(claim);
        function implicit(stmt) {
            const e=stmt?.expression;
            if(!e || !sdkUI(e) || !setters.has(call(e)) || !last(e.arguments[0]) ||
               e.arguments.slice(1).some(readsLast)) return false;
            effects.add(call(e));return true;
        }
        let i=at-1, j=at+1;
        while(i>=0 && implicit(body[i])) i--;
        while(j<body.length && implicit(body[j])) j++;
        const make=body[i]?.expression, next=body[j]?.expression;
        if(!make || !next || !sdkUI(make) || !sdkUI(next) ||
           !/^libNtve_gf_CreateDialogItem(Image|Button|Label|CheckBox)$/.test(call(next)) ||
           next.arguments.some(readsLast)) continue;
        const image=call(make)==="libNtve_gf_CreateDialogItemImage";
        if(!image && !(call(make)==="libNtve_gf_CreateDialogItemLabel" && spell(make.arguments[8])==="false")) continue;
        if(image && spell(make.arguments[6])!=='StringToText("")') continue;
        if([...effects].some(n=>n.startsWith("libNtve") && n!==(image?"libNtve_gf_SetDialogItemImage":"libNtve_gf_SetDialogItemText"))) continue;
        result.push([name,image?"Image":"Label",[...effects].sort()]);
    }
    return result;
}
