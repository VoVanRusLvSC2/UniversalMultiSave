// A generated switch can copy the event handle to an integer temporary.
// A comparison is a borrow. Passing it to an unknown helper, returning it,
// or carrying it through a suspension can make the old ID observable later.
function umsEventBorrows(uses,{tag,text,call,binary,shadow,collisions,imports=new Set()}, terminalWait=false, splitArms=false) {
    if(!uses.length || shadow.has("EventDialogControl") || collisions.has("EventDialogControl")) return null;
    const comparisons=new Set();
    // A comparison inside a player grid can be revisited on a back edge.
    // Check the whole outer loop, including calls AFTER that comparison.
    // Unknown calls, waits and storing the handle still disqualify the site.
    function gridUse(test,assignment) {
        if(!splitArms) return false;
        const scope=assignment.parent.parent;
        if(tag(scope)!=="Block") return false;
        let outer=null;
        for(let child=test;child!==scope;child=child.parent) {
            if(!child || ["WhileStatement","DoStatement"].includes(tag(child))) return false;
            if(tag(child)==="ForStatement") outer=child;
        }
        if(!outer) return false;
        const getters=new Map([["PlayerGroupSingle",1],["PlayerGroupAll",0],["EventPlayer",0],
            ["Color",3],["ColorWithAlpha",4],["libNtve_gf_SetDialogItemColor",3]]);
        return umsEveryNode(scope,n=>n.end<=assignment.end || n.pos>=outer.end ||
            tag(n)!=="CallExpression" || (getters.get(call(n))===n.arguments.length &&
            !shadow.has(call(n)) && !collisions.has(call(n)) && !imports.has(call(n))));
    }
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
               (shadow.has(call(n)) || collisions.has(call(n)) || imports.has(call(n)) || !["EventPlayer","PlayerGroupAll","PlayerGroupSingle","DialogSetVisible",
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
        // A yield after the final use cannot carry a live local to the
        // next statement unless a loop can lead back to a comparison.
        let lastUse=assignment.end, firstWait=Infinity, allLocal=true, compared=false;
        const stack=[fn.body];
        while(stack.length) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(["Wait","TriggerWaitForTrigger","SoundWait","BankWait"].includes(call(n))) {
                if(!terminalWait) return null;
                firstWait=Math.min(firstWait,n.pos);
            }
            if(tag(n)!=="Identifier" || text(n)!==key || n===local[0].name || n===left) continue;
            lastUse=Math.max(lastUse,n.end);
            const p=n.parent;
            if(n.pos<assignment.pos && binary(p)==="=" && p.left===n &&
               text(p.right)==="c_invalidDialogControlId") continue;
            if(n.pos<assignment.end) return null;
            if(["==","!="].includes(binary(p))) {
                if(reaches(p,assignment) || gridUse(p,assignment)) comparisons.add(p);
                else allLocal=false;
                compared=true;
                continue;
            }
            // The immediate setter is synchronous, but it can only borrow
            // the temporary when its own argument list cannot suspend.
            if(splitArms && call(p)==="libNtve_gf_SetDialogItemColor" &&
               p.arguments.length===3 && p.arguments[0]===n && reaches(p,assignment) &&
               !collisions.has(call(p)) && !shadow.has(call(p)) && !imports.has(call(p))) continue;
            allLocal=false;
            // This setter is journaled even when the target is a temporary.
            if(call(p)==="libNtve_gf_SetDialogItemColor" && !shadow.has(call(p)) &&
               !collisions.has(call(p)) && p.arguments.length===3 && p.arguments[0]===n) continue;
            return null;
        }
        if(splitArms && !allLocal) return null;
        if(firstWait!==Infinity) {
            // Only the paths that reach a comparison can keep the local alive.
            // A wait before the assignment belongs to the event frame. A wait
            // inside a taken arm cannot reach another arm of the same switch.
            if(firstWait<lastUse && !(splitArms && allLocal && compared)) return null;
            for(let block=assignment;block && block!==fn;block=block.parent)
                if(["WhileStatement","ForStatement","DoStatement"].includes(tag(block))) return null;
        }
    }
    return comparisons;
}

// Direct getters and non-handle setters consume an event control without
// retaining its ID. This is a lifetime proof only, never property coverage.
function umsRetainedBorrows(uses,ctx) {
    const {tag,text,call,binary,shadow,collisions,functions}=ctx;
    const borrows=new Set(["DialogControlSetEnabled","DialogControlSetVisible","DialogControlGetAnchor","DialogControlGetOffsetX","DialogControlGetOffsetY",
        "libNtve_gf_DialogItemIsChecked","libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemImage2",
        "libNtve_gf_SetDialogItemImageType","libNtve_gf_SetDialogItemDesaturated",
        "libNtve_gf_SetDialogItemDesaturationColor"]);
    const direct=(n,p)=>borrows.has(call(p)) && !shadow.has(call(p)) && !collisions.has(call(p)) &&
        p.arguments[0]===n && p.arguments.length===umsUIArities.get(call(p));
    if(shadow.has("EventDialogControl") || collisions.has("EventDialogControl")) return null;
    const locals=[];
    for(const n of uses) {
        const p=n.parent;
        if(n.arguments.length) return null;
        if(binary(p)==="=") {locals.push(n);continue;}
        if(direct(n,p)) continue;
        if(!call(p) || collisions.has(call(p))) return null;
        const defs=functions.filter(fn=>text(fn.name)===call(p));
        if(defs.length!==1 || defs[0].parameters.length!==p.arguments.length) return null;
        const arg=defs[0].parameters[p.arguments.indexOf(n)];
        if(!arg || text(arg.type)!=="int") return null;
        if(!umsEveryNode(defs[0].body,x=>tag(x)!=="Identifier" || text(x)!==text(arg.name) ||
            direct(x,x.parent))) return null;
    }
    return locals.length ? umsEventBorrows(locals,ctx,true,ctx.splitArms) : new Set();
}
