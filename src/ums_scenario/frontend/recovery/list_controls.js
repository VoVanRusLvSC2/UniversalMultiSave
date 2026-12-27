// A list can be populated through LastCreated before its first event.
// Only consecutive all-seat additions with observed localized text count.
// Follow the enclosing branch too: falling out of a block keeps the cursor.
function umsListExit({tag,spell,call,sdkUI,defs,hiddenCalls,safeArguments,
                      shadowedConstants,cursorExit,dispatchTail}) {
    function plain(node,name,size) {
        return call(node)===name && !defs.has(name) && !hiddenCalls.has(name) &&
            node.arguments.length===size;
    }
    function layout(e) {
        return ["DialogControlSetPosition","DialogControlSetSize"].includes(call(e)) &&
            sdkUI(e) && plain(e.arguments[0],"DialogControlLastCreated",0) &&
            plain(e.arguments[1],"PlayerGroupAll",0) && safeArguments(e.arguments.slice(2));
    }
    // A following conditional may skip its allocation. Prove the prefix
    // independently and still inspect the entire fallthrough suffix.
    function guardedSibling(stmt) {
        if(tag(stmt)!=="IfStatement" || stmt.elseStatement ||
           !safeArguments([stmt.expression]) || tag(stmt.thenStatement)!=="Block") return false;
        for(const step of stmt.thenStatement.statements) {
            if(tag(step)!=="ExpressionStatement") return false;
            const e=step.expression;
            if(call(e)==="DialogControlCreate" && sdkUI(e)) return safeArguments(e.arguments);
            if(tag(e)==="BinaryExpression" && spell(e.operatorToken)==="=" &&
               plain(e.right,"DialogLastCreated",0) && safeArguments([e.left])) continue;
            if(!["DialogCreate","DialogSetVisible","DialogSetImageVisible"].includes(call(e)) ||
               !sdkUI(e) || !safeArguments(e.arguments)) return false;
        }
        return false;
    }
    return function proof(n,creator,list,i) {
        const at=list.indexOf(n.parent);
        if(at<=i || shadowedConstants.has(spell(creator.arguments[1])) ||
           !safeArguments(creator.arguments) || !list.slice(i+1,at).every(s=>
                tag(s)==="ExpressionStatement" && layout(s.expression))) return null;
        let end=at+1, selected=0;
        const labels=[];
        for(;end<list.length;end++) {
            const stmt=list[end], e=stmt.expression;
            if(tag(stmt)!=="ExpressionStatement" || !sdkUI(e) ||
               !plain(e.arguments[0],"DialogControlLastCreated",0) ||
               !plain(e.arguments[1],"PlayerGroupAll",0)) break;
            if(call(e)==="DialogControlAddItem" && plain(e.arguments[2],"StringExternal",1) &&
               tag(e.arguments[2].arguments[0])==="StringLiteral") labels.push(spell(e.arguments[2].arguments[0]));
            else if(call(e)==="DialogControlSelectItem" && tag(e.arguments[2])==="NumericLiteral" &&
                    /^[1-9][0-9]*$/.test(spell(e.arguments[2])) && Number(spell(e.arguments[2]))<=labels.length) {
                selected=Number(spell(e.arguments[2]));
                end++;
                break;
            } else return null;
        }
        if(!labels.length) return null;
        const owner=n.parent.parent.parent;
        if(tag(owner)==="FunctionDeclaration" && cursorExit(list,end,n.left,true)) return {end,symbols:[],labels,selected};
        if(end!==list.length || tag(owner)!=="IfStatement" || owner.thenStatement!==n.parent.parent ||
           tag(owner.parent.parent)!=="FunctionDeclaration") return null;
        const outer=owner.parent.statements;
        let next=outer.indexOf(owner)+1;
        if(!next) return null;
        while(next<outer.length && guardedSibling(outer[next])) next++;
        if(cursorExit(outer,next,n.left,true)) return {end,symbols:[],labels,selected};
        const symbols=dispatchTail(outer,next,false,false);
        return symbols ? {end,symbols,labels,selected}:null;
    };
}
