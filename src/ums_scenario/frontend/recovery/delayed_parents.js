// A named sibling after a suspension identifies the intended panel. A yield
// alone is never evidence. Stop at branches, unknown effects and owner writes.
function umsDelayedParents(file,{tag,spell,call,sdkUI,keepsDialog,hiddenCalls,defs}) {
    const result=[];
    if (hiddenCalls.has("Wait") || defs.has("Wait")) return result;
    const direct=n=>tag(n)==="ExpressionStatement" ? n.expression : null;
    const assigns=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=";
    const creates=new Set(["libNtve_gf_CreateDialogItemImage","libNtve_gf_CreateDialogItemLabel",
                           "libNtve_gf_CreateDialogItemButton","libNtve_gf_CreateDialogItemCheckBox"]);
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        const list=fn.body.statements;
        let key="", bind, waited=false, sibling=false;
        for (let i=0;i<list.length;i++) {
            const expr=direct(list[i]), name=call(expr);
            if (name==="DialogCreate") {
                key="";
                const next=direct(list[i+1]);
                if (!sdkUI(expr) || !assigns(next) || tag(next.left)!=="Identifier" ||
                    call(next.right)!=="DialogLastCreated" ||
                    !sdkUI(next.right)) continue;
                key=spell(next.left);
                bind=next.right.pos;
                waited=false;
                sibling=false;
                i++;
                continue;
            }
            if (!key) continue;
            if (name==="Wait" && expr.arguments.length===2 &&
                tag(expr.arguments[0])==="NumericLiteral" &&
                ["c_timeReal","c_timeGame"].includes(spell(expr.arguments[1]))) {
                waited=true;
                continue;
            }
            if (!expr || (assigns(expr) && spell(expr.left)===key) || !keepsDialog(expr)) {
                key="";
                continue;
            }
            if (!waited || !creates.has(name) || !sdkUI(expr)) continue;
            const target=expr.arguments[0];
            if (spell(target)===key) {
                sibling=true;
            } else if (call(target)==="DialogLastCreated" && sdkUI(target)) {
                if (sibling) result.push([key,bind,target.pos,target.end,spell(fn.name)]);
            } else {
                // A different explicit parent makes the family ambiguous.
                key="";
            }
        }
    }
    return result;
}
