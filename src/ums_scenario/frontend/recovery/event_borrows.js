// A generated switch can copy the event handle to an integer temporary.
// A comparison is a borrow. Passing it to an unknown helper, returning it,
// or carrying it through a suspension can make the old ID observable later.
function umsEventBorrows(uses,{tag,text,call,binary,shadow,collisions}) {
    if(!uses.length || shadow.has("EventDialogControl") || collisions.has("EventDialogControl")) return null;
    const comparisons=new Set();
    function reaches(test,assignment) {
        const scope=assignment.parent.parent;
        if(tag(scope)!=="Block") return false;
        // A call inside the other branch cannot suspend this comparison.
        const skipped=new Set();
        for(let child=test;child!==scope;) {
            const parent=child.parent;
            if(!parent || ["ForStatement","DoStatement","WhileStatement"].includes(tag(parent))) return false;
            if(tag(parent)==="IfStatement" && child===parent.elseStatement) skipped.add(parent.thenStatement);
            child=parent;
        }
        const stack=[scope];
        while(stack.length) {
            const n=stack.pop();
            if(skipped.has(n) || n.end<=assignment.end || n.pos>=test.end) continue;
            if(tag(n)==="CallExpression" &&
               (shadow.has(call(n)) || !["EventPlayer","PlayerGroupAll","PlayerGroupSingle","DialogSetVisible",
                  "libNtve_gf_SetDialogItemColor","Color","ColorWithAlpha"].includes(call(n)))) return false;
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        return true;
    }
    for(const read of uses) {
        const assignment=read.parent, left=assignment.left;
        if(read.arguments.length || binary(assignment)!=="=" || assignment.right!==read ||
           tag(left)!=="Identifier" || tag(assignment.parent)!=="ExpressionStatement") return null;
        const key=text(left);
        let fn=assignment;
        while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if(!fn?.body || fn.parameters.some(p=>text(p.name)===key)) return null;
        const local=fn.body.statements.filter(s=>tag(s)==="VariableDeclaration" && text(s.name)===key);
        if(local.length!==1 || local[0].initializer || text(local[0].type)!=="int" ||
           local[0].pos>=assignment.pos) return null;
        const stack=[fn.body];
        while(stack.length) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(["Wait","TriggerWaitForTrigger","SoundWait","BankWait"].includes(call(n))) return null;
            if(tag(n)!=="Identifier" || text(n)!==key || n===local[0].name || n===left) continue;
            const p=n.parent;
            if(n.pos<assignment.pos && binary(p)==="=" && p.left===n &&
               text(p.right)==="c_invalidDialogControlId") continue;
            if(n.pos<assignment.end) return null;
            if(["==","!="].includes(binary(p))) {
                if(reaches(p,assignment)) comparisons.add(p);
                continue;
            }
            // This setter is journaled even when the target is a temporary.
            if(call(p)==="libNtve_gf_SetDialogItemColor" && !shadow.has(call(p)) &&
               !collisions.has(call(p)) && p.arguments.length===3 && p.arguments[0]===n) continue;
            return null;
        }
    }
    return comparisons;
}
