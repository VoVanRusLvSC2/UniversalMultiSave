// A named sibling after a suspension identifies the intended panel. A yield
// alone is never evidence. Stop at branches, unknown effects and owner writes.
function umsDelayedParents(file,{tag,spell,call,sdkUI,keepsDialog,hiddenCalls,defs,children,explicitChildren,localNames}) {
    const result=[];
    if (hiddenCalls.has("Wait") || defs.has("Wait")) return result;
    const direct=n=>tag(n)==="ExpressionStatement" ? n.expression : null;
    const assigns=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=";
    const creates=new Set(["libNtve_gf_CreateDialogItemImage","libNtve_gf_CreateDialogItemLabel",
                           "libNtve_gf_CreateDialogItemButton","libNtve_gf_CreateDialogItemCheckBox"]);
    // A resumed child must be independently constructible. Do not copy
    // mutable arguments, calls to author code or earlier setup actions.
    const pure=new Map([["StringToText",1],["StringExternal",1],["Color",3],["ColorWithAlpha",4]]);
    function constant(n) {
        if (["StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))) return true;
        if (tag(n)==="Identifier") return /^c_(anchor|triggerImageType|triggerBlendMode)[A-Za-z]+$/.test(spell(n))
            && !hiddenCalls.has(spell(n)) && !defs.has(spell(n));
        if (tag(n)==="PrefixUnaryExpression") return /^-\d+(?:\.\d+)?$/.test(spell(n));
        if (tag(n)==="ParenthesizedExpression") return constant(n.expression);
        const name=call(n);
        return pure.has(name) && !hiddenCalls.has(name) && !defs.has(name) &&
            n.arguments.length===pure.get(name) && n.arguments.every(constant);
    }
    // Explicit, global owner references survive intervening calls. Record
    // adjacent claims separately from the implicit LastCreated proof.
    const globals=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        spell(n.type)==="int").map(n=>spell(n.name)));
    const global=n=>tag(n)==="Identifier" && globals.has(spell(n)) && !localNames.has(spell(n));
    // Keep literal subscripts in delayed bindings. Rust resolves array types,
    // sizes and the complete set of writer positions against the same tree.
    const declared=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration").map(n=>spell(n.name)));
    function cell(n) {
        if (tag(n)!=="ElementAccessExpression" || tag(n.expression)!=="Identifier" ||
            tag(n.argumentExpression)!=="NumericLiteral") return "";
        const base=spell(n.expression), index=spell(n.argumentExpression);
        if (!declared.has(base) || localNames.has(base) || !/^(?:0|[1-9][0-9]*)$/.test(index)) return "";
        return base+"["+index+"]";
    }
    // A zero-duration fade cannot yield or replace LastCreated. Replay
    // this initializer only when every argument is independent of the map.
    function childBinding(list,index) {
        const fade=direct(list[index]);
        if (call(fade)!=="DialogControlFadeTransparency") return [fade,""];
        const [control,group,duration,value]=fade.arguments;
        if (fade.arguments.length!==4 || !sdkUI(fade) ||
            call(control)!=="DialogControlLastCreated" || !sdkUI(control) ||
            call(group)!=="PlayerGroupAll" || group.arguments.length ||
            hiddenCalls.has("PlayerGroupAll") || defs.has("PlayerGroupAll") ||
            tag(duration)!=="NumericLiteral" || Number(spell(duration))!==0 ||
            tag(value)!=="NumericLiteral") return [null,""];
        return [direct(list[index+1]),spell(fade)+"; "];
    }
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        const list=fn.body.statements;
        let key="", bind, waited=false, sibling=false;
        for (let i=0;i<list.length;i++) {
            const expr=direct(list[i]), name=call(expr);
            if (creates.has(name) && sdkUI(expr) &&
                expr.arguments.slice(1).every(constant)) {
                const [child,initializer]=childBinding(list,i+1);
                if (assigns(child) && call(child.right)==="DialogControlLastCreated" &&
                    sdkUI(child.right)) {
                    const owner=cell(expr.arguments[0]);
                    const id=global(child.left)?spell(child.left):cell(child.left);
                    if (id && (owner || (global(expr.arguments[0]) && global(child.left)))) {
                        const recipe=[owner||spell(expr.arguments[0]),id,child.right.expression.pos,
                            spell(expr)+"; "+initializer+id+"=DialogControlLastCreated();"];
                        if (!owner) explicitChildren.push(recipe);
                        // Never copy intervening scenario actions into a factory.
                        // Rust validates literal siblings as a single group.
                        if (owner || initializer) children.push(recipe);
                    }
                }
            }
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
            const implicit=call(target)==="DialogLastCreated" && sdkUI(target);
            if (spell(target)===key || (implicit && sibling)) {
                const bindChild=direct(list[i+1]);
                if (assigns(bindChild) && call(bindChild.right)==="DialogControlLastCreated" &&
                    sdkUI(bindChild.right) && expr.arguments.slice(1).every(constant)) {
                    const id=spell(bindChild.left);
                    const args=[key,...expr.arguments.slice(1).map(spell)];
                    children.push([key,id,bindChild.right.pos,name+"("+args.join(", ")+"); "+
                        id+"=DialogControlLastCreated();"]);
                }
            }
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
