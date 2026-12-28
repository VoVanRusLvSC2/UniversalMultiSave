// Only a direct startup handoff can create a placement plan. Collect
// its possible field spellings first, then reuse the anchor walk to retain
// every consumer in the original DFS order, including unrelated functions.
// Destruction and duplicate hookup checks still apply to the entire file.
function umsPositionIndex(file,candidates,{tag,spell,call}) {
    const sites=new Map(), fields=new Set(), records=new Map(), nodes=[];
    for(const {fn} of candidates) {
        const body=fn.body.statements;
        if(sites.has(body)) continue;
        const offsets=[];
        for(let i=1;i<body.length;i++) {
            if(call(body[i-1].expression)!=="DialogControlHookupStandard") continue;
            const assign=body[i].expression;
            if(tag(assign)!=="BinaryExpression" ||
               !["Identifier","PropertyAccessExpression"].includes(tag(assign.left))) continue;
            offsets.push(i);
            const field=spell(assign.left);
            fields.add(field);
            fields.add(field.split(".")[0]);
        }
        sites.set(body,offsets);
    }
    if(!fields.size) return {sites,records,nodes};
    for(const node of file.statements) {
        if(tag(node)==="StructDeclaration") records.set(spell(node.name),node.members);
    }
    function collect(node,kind) {
        if(kind==="CallExpression") {
            const id=call(node);
            if(id==="DialogControlDestroyAll" || id==="DialogDestroyAll" ||
               id==="DialogControlHookupStandard") nodes.push(node);
        } else if((kind==="Identifier" || kind==="PropertyAccessExpression") &&
                  fields.has(spell(node))) nodes.push(node);
    }
    return {sites,records,nodes,collect};
}

// A stock template can have many engine-owned properties. Certify the
// authored state only when the script exclusively moves a unique panel.
function umsStartupPositions(file, body, chain, output, ctx) {
    const {tag,spell,call,sdkUI,defs,hiddenCalls,refs,localNames,shadowedConstants,strings}=ctx;
    const plans=new Map(), paths=new Map(), prefixes=new Set();
    const {records,nodes,sites}=ctx.positionIndex;
    // A computed decimal suffix cannot name a frame outside its literal
    // prefix. Arbitrary string producers could contain path separators.
    function numericPath(node) {
        while(tag(node)==="ParenthesizedExpression") node=node.expression;
        if(tag(node)!=="BinaryExpression" || spell(node.operatorToken)!=="+" ||
           tag(node.left)!=="StringLiteral") return "";
        const right=node.right;
        if(spell(right)!=='""' && !(call(right)==="IntToString" &&
           right.arguments.length===1 && !defs.has("IntToString") && !hiddenCalls.has("IntToString"))) return "";
        if(call(right)==="IntToString") {
            const arg=right.arguments[0], fn=call(arg);
            if(!["NumericLiteral","Identifier"].includes(tag(arg)) &&
               !(["IntLoopCurrent","IntLoopCurrentDeprecated"].includes(fn) &&
                 !defs.has(fn) && !hiddenCalls.has(fn) && !arg.arguments.length)) return "";
        }
        const prefix=spell(node.left).slice(1,-1);
        return /^[a-zA-Z0-9_/$:@ -]+$/.test(prefix) ? prefix.toLowerCase() : "";
    }
    const direct=(expr,id)=>call(expr)===id && sdkUI(expr);
    const attaches=n=>direct(n,"DialogControlCreateInPanel") &&
        tag(n.parent)==="ExpressionStatement" && tag(n.arguments[1])==="Identifier" &&
        /^c_triggerControlType(?:Image|Label|Button|CheckBox)$/.test(spell(n.arguments[1])) &&
        !shadowedConstants.has(spell(n.arguments[1]));
    // Within a straight-line startup prefix the implicit cursor still
    // names the panel. Never follow it across a branch or author call.
    function plain(n) {
        if(tag(n)==="NumericLiteral") return true;
        if(tag(n)==="PrefixUnaryExpression" && spell(n.operator)==="-" &&
            tag(n.operand)==="NumericLiteral") return true;
        if(tag(n)==="Identifier") return spell(n).startsWith("c_anchor") &&
            !localNames.has(spell(n)) && !shadowedConstants.has(spell(n));
        return call(n)==="PlayerGroupAll" && !n.arguments.length &&
            !hiddenCalls.has("PlayerGroupAll") && !defs.has("PlayerGroupAll");
    }
    if(shadowedConstants.has("c_triggerControlTypePanel") ||
        shadowedConstants.has("c_invalidDialogControlId")) return;
    for(const i of sites.get(body)||[]) {
        const hook=body[i-1].expression, assign=body[i].expression;
        if(tag(body[i-1])!=="ExpressionStatement" || tag(body[i])!=="ExpressionStatement" ||
           !direct(hook,"DialogControlHookupStandard") || !["c_triggerControlTypePanel","c_triggerControlTypeButton"].includes(spell(hook.arguments[0])) ||
           shadowedConstants.has(spell(hook.arguments[0])) ||
           tag(hook.arguments[1])!=="StringLiteral" || tag(assign)!=="BinaryExpression" ||
           spell(assign.operatorToken)!=="=" || !["Identifier","PropertyAccessExpression"].includes(tag(assign.left)) ||
           !direct(assign.right,"DialogControlLastCreated")) continue;
        const field=spell(assign.left);
        const root=field.split(".")[0];
        if(localNames.has(root) || (field!==root && tag(assign.left.expression)!=="Identifier")) continue;
        // A second read of the last-created slot would escape the named
        // handle before the next constructor takes ownership of that slot.
        let escaped=false, sized=false, writes=0;
        const panel=spell(hook.arguments[0])==="c_triggerControlTypePanel";
        let fresh=panel;
        for(let j=i+1;j<body.length;j++) {
            const action=body[j].expression;
            if(direct(action,"DialogControlHookupStandard")) break;
            if(fresh && tag(body[j])==="ExpressionStatement" &&
               direct(action?.arguments?.[0],"DialogControlLastCreated")) {
                if(attaches(action)) break;
                if((direct(action,"DialogControlSetPosition") || direct(action,"DialogControlSetSize")) &&
                   action.arguments.slice(1).every(plain)) {
                    if(call(action)==="DialogControlSetPosition") writes++;
                    else sized=true;
                    continue;
                }
            }
            fresh=false;
            const pending=[body[j]];
            while(pending.length) {
                const child=pending.pop();
                if(call(child)==="DialogControlLastCreated") {
                    // A nested loop might never run. Within its body only
                    // an adjacent standard hookup dominates the next read.
                    const set=child.parent, stmt=set.parent, list=stmt?.parent?.statements;
                    const prev=list && list[list.indexOf(stmt)-1]?.expression;
                    if(tag(set)!=="BinaryExpression" || spell(set.operatorToken)!=="=" ||
                       set.right!==child || stmt.expression!==set ||
                       !direct(prev,"DialogControlHookupStandard")) escaped=true;
                }
                sdk_utils.forEachChild(child,c=>{pending.push(c);});
            }
            if(escaped) break;
        }
        if(escaped) continue;
        plans.set(field,{field,root,assign,sized,panel,path:spell(hook.arguments[1]),writes,declared:false});
    }
    if(!plans.size) return;
    for(const n of nodes) {
        if(tag(n)==="CallExpression") {
            if(["DialogControlDestroyAll","DialogDestroyAll"].includes(call(n))) return;
            if(call(n)==="DialogControlHookupStandard") {
                if(!sdkUI(n)) return;
                if(tag(n.arguments[1])!=="StringLiteral") {
                    const prefix=numericPath(n.arguments[1]);
                    if(!prefix) return;
                    prefixes.add(prefix);
                    continue;
                }
                const key=spell(n.arguments[1]).toLowerCase();
                paths.set(key,(paths.get(key)||0)+1);
            }
        }
        if(tag(n)==="Identifier" && tag(n.parent)!=="PropertyAccessExpression") {
            for(const plan of plans.values()) {
                if(plan.root===plan.field || plan.root!==spell(n)) continue;
                const d=n.parent;
                const fields=tag(d)==="VariableDeclaration" && d.parent===file &&
                    d.name===n && !d.initializer && records.get(spell(d.type));
                if(!plan.declared && fields && fields.some(m=>spell(m.type)==="int" &&
                    spell(m.name)===plan.field.split(".")[1])) plan.declared=true;
                else plans.delete(plan.field);
            }
        }
        if(!["Identifier","PropertyAccessExpression"].includes(tag(n))) continue;
        const plan=plans.get(spell(n)), p=n.parent;
        if(!plan || plan.assign.left===n) continue;
        if(tag(p)==="VariableDeclaration" && p.parent===file && !p.initializer && p.name===n &&
            spell(p.type)==="int" && !plan.declared) {plan.declared=true;continue;}
        // Relative placement mutates argument 0. Argument 3 only supplies
        // the anchor. A repeated target or any escaping use fails separately.
        if(direct(p,"DialogControlSetPositionRelative") && p.arguments[3]===n) continue;
        if(plan.panel && attaches(p) && p.arguments[0]===n) continue;
        if(direct(p,"DialogControlSetSize") && p.arguments[0]===n) {plan.sized=true;continue;}
        if(direct(p,"DialogControlSetPosition") && p.arguments[0]===n) {plan.writes++;continue;}
        if(tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=" &&
           spell(p.right)==="c_invalidDialogControlId" && tag(p.parent)==="ExpressionStatement") {
            const fn=p.parent.parent?.parent;
            // The component exporter can rename initializers. Prove a single
            // direct call before registration on the same startup chain.
            const name=fn?.name && spell(fn.name), sites=refs.get(name);
            if(tag(fn)==="FunctionDeclaration" && fn===defs.get(name) &&
               sites?.length===1 && !hiddenCalls.has(name) && !chain.includes(name) &&
               !strings.has(name)) {
                const invoke=sites[0].parent, statement=invoke.parent;
                const caller=statement?.parent?.parent;
                const at=chain.findIndex((id,j)=>j>=3 && defs.get(id)===caller);
                if(at>=3 && call(invoke)===name && invoke.expression===sites[0] &&
                   tag(statement)==="ExpressionStatement" && statement.parent===caller.body &&
                   statement.end<=refs.get(chain[at-1])[0].pos) continue;
            }
        }
        plans.delete(plan.field);
    }
    for(const plan of plans.values()) {
        if(plan.declared && (plan.writes || !plan.sized) && paths.get(plan.path.toLowerCase())===1 &&
           ![...prefixes].some(prefix=>plan.path.slice(1,-1).toLowerCase().startsWith(prefix)))
            output.push([plan.field,plan.path,plan.writes,chain[0],chain[1],plan.sized]);
    }
}
