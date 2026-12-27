// Recover only the decoration surrounding a panel loop. Never run the
// original callback, its counters, or the dynamic dimension expressions.
function umsPanelShell(create, panel, {tag,spell,call,sdkUI,defs,hiddenCalls,shadowedConstants}) {
    const loop=create.parent?.parent?.parent;
    if(tag(loop)!=="WhileStatement" || tag(loop.parent)!=="Block") return;
    const steps=loop.parent.statements, pivot=steps.indexOf(loop);
    const expr=node=>tag(node)==="ExpressionStatement" ? node.expression : undefined;
    const host=spell(create.arguments[0]);
    const image="libNtve_gf_CreateDialogItemImage";
    const fade="DialogControlFadeTransparency";
    const available=name=>!defs.has(name) && !hiddenCalls.has(name);
    const primitive=new Map([["PlayerGroupAll",0],["Color",3],["ColorWithAlpha",4],["StringToText",1],
                             ["StringExternal",1]]);
    const stable=n=>{
        switch(tag(n)) {
        case "StringLiteral":case "NumericLiteral":case "FalseKeyword":case "TrueKeyword":return true;
        case "Identifier":return spell(n).startsWith("c_") && !shadowedConstants.has(spell(n));
        case "PrefixUnaryExpression":return spell(n.operator)==="-" && stable(n.operand);
        case "CallExpression":return primitive.get(call(n))===n.arguments.length &&
            available(call(n)) && n.arguments.every(stable);
        default:return false;
        }
    };
    const published=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=" &&
        call(n.right)==="DialogLastCreated" && sdkUI(n.right);
    let at=pivot-1;
    while(at>=0 && call(expr(steps[at]))!=="DialogCreate") at--;
    if(at<0) return;
    const make=expr(steps[at]), root=expr(steps[at+1]), copy=expr(steps[at+2]);
    if(!sdkUI(make) || !["TrueKeyword","FalseKeyword"].includes(tag(make.arguments[5])) ||
       !published(root) || spell(root.left)!==host || !published(copy) ||
       tag(copy.left)!=="ElementAccessExpression" || tag(copy.left.expression)!=="Identifier" ||
       !/^(0|[1-9][0-9]*)$/.test(spell(copy.left.argumentExpression))) return;
    const alias=spell(copy.left.expression), index=spell(copy.left.argumentExpression);
    const before=[], after=[];
    for(const [list,where] of [[steps.slice(at+3,pivot),before],[steps.slice(pivot+1),after]]) {
        for(const node of list) {
            const e=expr(node), name=call(e);
            if(where===after && tag(node)==="ReturnStatement" && tag(node.expression)==="TrueKeyword") continue;
            if(where===before && tag(e)==="BinaryExpression" && spell(e.operatorToken)==="=" &&
               tag(e.left)==="Identifier" && (stable(e.right) || (call(e.right)==="PlayerGroupActive" &&
               !e.right.arguments.length && available("PlayerGroupActive")))) continue;
            if(!name || !sdkUI(e)) return;
            const [id,...args]=e.arguments;
            if(!args.every(stable)) return;
            if(name==="DialogSetImageVisible" && spell(id)===host) continue;
            if(name===image && spell(id)===host) where.push([name,args.map(spell)]);
            else if(name===fade && where.at(-1)?.[0]===image && call(id)==="DialogControlLastCreated" &&
                    sdkUI(id) && call(args[0])==="PlayerGroupAll" && tag(args[1])==="NumericLiteral" &&
                    Number(spell(args[1]))===0) where.push([name,args.map(spell)]);
            else return;
        }
    }
    return [panel,host,alias,index,spell(make.arguments[5]),before,after];
}
