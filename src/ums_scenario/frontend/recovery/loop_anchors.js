// Mirror a temporary handle once per bounded GUI integer-loop cell.
// Preserve the original local because later statements may reuse it.
function umsLoopAnchors(body,locals,chain,decl,{tag,spell,call,sdkUI,defs,hiddenCalls,stockType,controlParent}) {
    const result=[];
    const builtin=(n,id)=>call(n)===id && !defs.has(id) && !hiddenCalls.has(id) &&
        umsDialogNeutral.get(id)===n.arguments.length;
    const cursor=n=>builtin(n,"IntLoopCurrent") || builtin(n,"IntLoopCurrentDeprecated");
    const claim=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=" &&
        call(n.right)==="DialogControlLastCreated" && sdkUI(n.right);
    for(let i=1;i<body.length-1;i++) {
        const loop=body[i], begin=body[i-1].expression;
        if(tag(loop)!=="ForStatement" || loop.initializer || !builtin(begin,"IntLoopBegin") ||
            tag(body[i-1])!=="ExpressionStatement" || tag(body[i+1])!=="ExpressionStatement" ||
            !builtin(body[i+1].expression,"IntLoopEnd") || !builtin(loop.incrementor,"IntLoopStep") ||
            tag(loop.condition)!=="PrefixUnaryExpression" || !spell(loop.condition).startsWith("!") ||
            !builtin(loop.condition.operand,"IntLoopDone") || tag(loop.statement)!=="Block") continue;
        const [start,end]=begin.arguments.map(n=>/^(0|[1-9]\d{0,2})$/.test(spell(n))?Number(spell(n)):-1);
        if(!Number.isInteger(start) || !Number.isInteger(end) || start<0 || end<start || end>=256) continue;
        const list=loop.statement.statements;
        if(list.some(s=>tag(s)!=="ExpressionStatement"))continue;
        // Only ordinary control operations may occur in this loop. In
        // particular a nested integer-loop action could change the cursor.
        const allowed=n=>stockType(n) || (sdkUI(n) && call(n)==="DialogControlCreate") ||
            (sdkUI(n) && /^(DialogControlSet|libNtve_gf_SetDialogItem)/.test(call(n))) ||
            cursor(n) ||
            (!defs.has(call(n)) && !hiddenCalls.has(call(n)) && umsControlArguments.get(call(n))===n.arguments.length);
        const stack=[...list];
        let safe=true;
        while(stack.length) {
            const n=stack.pop();
            if(tag(n)==="CallExpression" && !(call(n)==="DialogControlLastCreated" && sdkUI(n)) && !allowed(n)) {
                // A wrapper may create and style a control. Inspect the
                // implementation as well, so it cannot move the loop cursor.
                const fn=defs.get(call(n));
                if (!fn || !controlParent(n)?.kind || n.parent.parent!==loop.statement) {
                    safe=false;break;
                }
                stack.push(fn.body);
            }
            if(tag(n)==="BinaryExpression" && ["=","+=","-=","*=","/=","%="].includes(spell(n.operatorToken)) && !claim(n)) {
                safe=false;break;
            }
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        if(!safe) continue;
        for(let j=1;j<list.length-1;j++){
            const assign=list[j].expression;
            if(!claim(assign) || tag(assign.left)!=="Identifier") continue;
            const id=spell(assign.left);
            if(!locals.has(id))continue;
            let before=j-1;
            while(before>=0 && sdkUI(list[before].expression) &&
                call(list[before].expression)==="libNtve_gf_SetDialogItemImage") before--;
            const creator=list[before]?.expression;
            if(!creator || !(stockType(creator) || controlParent(creator)?.kind)) continue;
            if (claim(list[j+1].expression)) continue;
            const hosts=[];
            for(let k=j+1;k<list.length-1;k++){
                const expr=list[k].expression, dest=list[k+1].expression;
                if(claim(expr) && spell(expr.left)===id)break;
                if(call(expr)==="DialogControlSetPositionRelative" && sdkUI(expr) && spell(expr.arguments[3])===id &&
                    claim(dest) && tag(dest.left)==="ElementAccessExpression" && cursor(dest.left.argumentExpression))
                    hosts.push(call(dest.left.argumentExpression));
            }
            if(hosts.length && new Set(hosts).size===1 && decl<list[j].end)
                result.push([chain,id,decl,[],[list[j].end,end+1,hosts[0]]]);
        }
    }
    return result;
}

// A positive, non-empty editor loop replaces LastCreated before the
// previous handle can be borrowed. Reject shadowed SDK calls, dynamic
// bounds and any use of the old cursor in the first constructor.
function umsLoopTakesCursor(list,i,{tag,spell,call,defs,hiddenCalls,stockType,controlParent,safeArguments},allowZero=false) {
    const begin=list[i]?.expression, loop=list[i+1], end=list[i+2]?.expression;
    const builtin=(n,id)=>call(n)===id && !defs.has(id) && !hiddenCalls.has(id) &&
        umsDialogNeutral.get(id)===n.arguments.length;
    if(tag(list[i])!=="ExpressionStatement" || !builtin(begin,"IntLoopBegin") ||
       tag(loop)!=="ForStatement" || loop.initializer || tag(loop.statement)!=="Block" ||
       tag(list[i+2])!=="ExpressionStatement" || !builtin(end,"IntLoopEnd") ||
       !builtin(loop.incrementor,"IntLoopStep") ||
       tag(loop.condition)!=="PrefixUnaryExpression" || !spell(loop.condition).startsWith("!") ||
       !builtin(loop.condition.operand,"IntLoopDone")) return false;
    const bounds=begin.arguments.map(spell);
    if(!bounds.every(v=>(allowZero && v==="0") || /^[1-9][0-9]{0,4}$/.test(v)) || Number(bounds[0])>Number(bounds[1])) return false;
    const first=loop.statement.statements[0];
    // Use the same single-allocation proof as a straight-line successor.
    // Arguments run before the helper and may still borrow the old handle.
    return tag(first)==="ExpressionStatement" && !!call(first.expression) &&
        !!(stockType(first.expression) || controlParent(first.expression)?.kind) &&
        safeArguments(first.expression.arguments);
}
