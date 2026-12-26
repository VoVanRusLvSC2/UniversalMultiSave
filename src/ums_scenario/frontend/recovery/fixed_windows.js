// A top-level map-init assignment can identify a persistent window slot.
// Do not replay the surrounding trigger: siblings can include rewards and waits.
function umsFixedWindows(body,chain,output,preset,actions,{tag,spell,call,localNames}) {
    if(!output) return;
    const setter=e=>preset.setter(e);
    for(let i=0;i<body.length;i++) {
        const stmt=body[i], bind=stmt.expression;
        if(tag(stmt)!=="ExpressionStatement" || tag(bind)!=="BinaryExpression" ||
           spell(bind.operatorToken)!=="=" || !preset.api(bind.right,"DialogLastCreated")) continue;
        let left=bind.left;
        while(tag(left)==="PropertyAccessExpression" || tag(left)==="ElementAccessExpression") {
            if(tag(left)==="ElementAccessExpression" && !/^\d+$/.test(spell(left.argumentExpression))) break;
            left=left.expression;
        }
        if(tag(left)!=="Identifier" || localNames.has(spell(left))) continue;
        let j=i-1;
        while(j>=0 && tag(body[j])==="ExpressionStatement" && setter(body[j].expression)) j--;
        if(j<0 || tag(body[j])!=="ExpressionStatement") continue;
        const make=body[j].expression;
        const helper=preset.get(make);
        if(!helper && !(preset.api(make,"DialogCreate") && make.arguments.every(preset.literal))) continue;
        // A suspension or optional return before publication would allow a
        // bank where the slot is genuinely absent. Leave such sites open.
        let stable=true;
        for(let k=0;k<j;k++) {
            const step=body[k];
            if(tag(step)==="VariableDeclaration" && !step.initializer) continue;
            if(tag(step)==="IfStatement" && !step.elseStatement &&
               tag(step.expression)==="PrefixUnaryExpression" && spell(step.expression.operator)==="!" &&
               tag(step.expression.operand)==="Identifier" && spell(step.expression.operand)===spell(actions) &&
               step.thenStatement?.statements?.length===1 &&
               tag(step.thenStatement.statements[0])==="ReturnStatement" &&
               tag(step.thenStatement.statements[0].expression)==="TrueKeyword") continue;
            if(tag(step)!=="ExpressionStatement") {stable=false;break;}
            const e=step.expression;
            if(setter(e) || preset.get(e) || (preset.api(e,"DialogCreate") && e.arguments.every(preset.literal))) continue;
            if(tag(e)!=="BinaryExpression" || spell(e.operatorToken)!=="=" ||
               !(preset.api(e.right,"DialogLastCreated") ||
                 (tag(e.left)==="Identifier" && localNames.has(spell(e.left)) &&
                  (preset.literal(e.right) || ["c_invalidDialogControlId","c_invalidDialogId"].includes(spell(e.right)))))) {
                stable=false;break;
            }
        }
        if(stable) output.push([spell(bind.left),chain,call(make),bind.pos]);
    }
}

// Prove that a local copy of a startup dialog is borrowed solely as
// the parent of new controls. This proves nothing about those controls'
// own persistence, so only the fixed-window verifier consumes this fact.
function umsWindowBorrow(ref,{tag,spell,call,defs,sdkUI,hiddenCalls}) {
    const set=ref.parent, stmt=set.parent;
    if(set.right!==ref || spell(set.operatorToken)!=="=" || tag(set.left)!=="Identifier" ||
       tag(stmt)!=="ExpressionStatement" || stmt.expression!==set) return false;
    const fn=stmt.parent?.parent, alias=spell(set.left);
    if(tag(fn)!=="FunctionDeclaration" || fn.parameters.some(p=>spell(p.name)===alias)) return false;
    const local=fn.body.statements.find(s=>tag(s)==="VariableDeclaration" && spell(s.name)===alias);
    if(!local || local.initializer || spell(local.type)!=="int" || local.pos>=stmt.pos) return false;
    const helpers=new Set();
    const valid=umsEveryNode(fn.body,n=>{
        if(tag(n)!=="Identifier" || spell(n)!==alias || n===local.name || n===set.left) return true;
        const invoke=n.parent;
        if(n.pos<set.end || tag(invoke)!=="CallExpression") return false;
        if(!umsDirectWindowParent(n,{tag,spell,call,defs,sdkUI,hiddenCalls})) return false;
        helpers.add(call(invoke));
        return true;
    });
    return valid && helpers.size ? [...helpers] : null;
}

function umsDirectWindowParent(ref,{tag,spell,call,defs,sdkUI,hiddenCalls}) {
    const invoke=ref.parent;
    if(tag(invoke)!=="CallExpression") return false;
    const name=call(invoke), helper=defs.get(name), slot=invoke.arguments.indexOf(ref);
    if(slot<0 || !helper?.body || hiddenCalls.has(name) ||
       helper.parameters.length!==invoke.arguments.length || spell(helper.type)!=="void") return false;
    const param=helper.parameters[slot];
    if(spell(param.type)!=="int") return false;
    let uses=0;
    const safe=umsEveryNode(helper.body,use=>{
        if(tag(use)!=="Identifier" || spell(use)!==spell(param.name)) return true;
        const make=use.parent;
        if(call(make)!=="DialogControlCreate" || !sdkUI(make) || make.arguments[0]!==use) return false;
        uses++;
        return true;
    });
    return safe && uses>0;
}
