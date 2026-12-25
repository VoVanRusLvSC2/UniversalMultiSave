// A stock template can have many engine-owned properties. Certify the
// authored state only when the script exclusively moves a unique panel.
function umsStartupPositions(file, body, chain, output, ctx) {
    const {tag,spell,call,sdkUI,defs,hiddenCalls,refs,localNames,shadowedConstants,strings}=ctx;
    const plans=new Map(), paths=new Map();
    const direct=(expr,id)=>call(expr)===id && sdkUI(expr);
    if(shadowedConstants.has("c_triggerControlTypePanel") ||
        shadowedConstants.has("c_invalidDialogControlId")) return;
    for(let i=1;i<body.length;i++) {
        const hook=body[i-1].expression, assign=body[i].expression;
        if(tag(body[i-1])!=="ExpressionStatement" || tag(body[i])!=="ExpressionStatement" ||
           !direct(hook,"DialogControlHookupStandard") || spell(hook.arguments[0])!=="c_triggerControlTypePanel" ||
           tag(hook.arguments[1])!=="StringLiteral" || tag(assign)!=="BinaryExpression" ||
           spell(assign.operatorToken)!=="=" || tag(assign.left)!=="Identifier" ||
           !direct(assign.right,"DialogControlLastCreated")) continue;
        const field=spell(assign.left);
        if(localNames.has(field)) continue;
        // A second read of the last-created slot would escape the named
        // handle before the next constructor takes ownership of that slot.
        let escaped=false;
        for(let j=i+1;j<body.length;j++) {
            if(direct(body[j].expression,"DialogControlHookupStandard")) break;
            const pending=[body[j]];
            while(pending.length) {
                const child=pending.pop();
                if(call(child)==="DialogControlLastCreated") escaped=true;
                sdk_utils.forEachChild(child,c=>{pending.push(c);});
            }
            if(escaped) break;
        }
        if(escaped) continue;
        plans.set(field,{field,assign,path:spell(hook.arguments[1]),writes:0,declared:false});
    }
    if(!plans.size) return;
    const stack=[file];
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="CallExpression") {
            if(["DialogControlDestroyAll","DialogDestroyAll"].includes(call(n))) return;
            if(call(n)==="DialogControlHookupStandard") {
                if(!sdkUI(n) || tag(n.arguments[1])!=="StringLiteral") return;
                const key=spell(n.arguments[1]).toLowerCase();
                paths.set(key,(paths.get(key)||0)+1);
            }
        }
        if(tag(n)!=="Identifier") continue;
        const plan=plans.get(spell(n)), p=n.parent;
        if(!plan || plan.assign.left===n) continue;
        if(tag(p)==="VariableDeclaration" && p.parent===file && !p.initializer && p.name===n &&
            spell(p.type)==="int" && !plan.declared) {plan.declared=true;continue;}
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
        if(plan.declared && plan.writes && paths.get(plan.path.toLowerCase())===1)
            output.push([plan.field,plan.path,plan.writes,chain[0],chain[1]]);
    }
}
