// Shared by top-level and conditional include projections.
function umsWindowStatements(original,expr,call,tag,text,locals,shadow) {
        // A zero tick belongs to the running handler. It must remain in the
        // worker. A constructor for already-bound handles cannot yield during
        // Prepare or advance the restored handler a second time.
        return original.filter(n=>{
            const e=expr(n);
            return !(call(e)==="Wait" && !shadow.has("Wait") && !locals.has("Wait") &&
                e.arguments.length===2 && tag(e.arguments[0])==="NumericLiteral" &&
                Number(text(e.arguments[0]))===0 && text(e.arguments[1])==="c_timeGame");
        });
}

// Rebuild only a family already stamped by the original handler. The
// condition belongs to the running game and must never be evaluated again.
function umsConditionalWindows(fn,visit,ctx) {
    const {tag,text,call,binary,expr,shadow,collisions,bindable,writes,create,windows,controls}=ctx;
    const available=name=>!shadow.has(name) && !collisions.has(name);
    const sdk=node=>available(call(node)) && umsUIArities.get(call(node))===node.arguments.length;
    const arity=new Map([["PlayerGroupAll",0],["Color",3],["ColorWithAlpha",4],
        ["StringExternal",1],["StringToText",1]]);
    const literal=n=>{
        switch(tag(n)) {
        case "NumericLiteral":case "StringLiteral":case "TrueKeyword":case "FalseKeyword":return true;
        case "Identifier":return text(n).startsWith("c_") && available(text(n));
        case "PrefixUnaryExpression":return text(n.operator)==="-" && literal(n.operand);
        case "ParenthesizedExpression":return literal(n.expression);
        case "CallExpression":{
            return arity.get(call(n))===n.arguments.length && available(call(n)) && n.arguments.every(literal);
        }
        default:return false;
        }
    };
    function project(branch) {
        const statements=branch.statements;
        const first=expr(statements[0]);
        if (call(first)!=="DialogCreate" || !sdk(first) || !first.arguments.every(literal)) return;
        let pending="DialogLastCreated", owner="", fresh=false, list=false, end=statements.length;
        const assigned=new Set();
        for (let i=1;i<statements.length;i++) {
            const node=expr(statements[i]);
            if (binary(node)==="=") {
                const key=text(node.left);
                if (!pending || call(node.right)!==pending || !sdk(node.right) ||
                    !bindable(key) || !available(key.split(/[.\[]/)[0]) ||
                    writes.get(key)!==1 || assigned.has(key)) return;
                if (!owner) {
                    if (key.includes("[")) return;
                    owner=key;
                }
                assigned.add(key);
                pending="";
                continue;
            }
            const name=call(node);
            if (!name || !sdk(node)) return;
            const [target,...args]=node.arguments;
            if (!args.every(literal)) return;
            if (windows.has(name) || create.has(name)) {
                if (!(owner && text(target)===owner) &&
                    !(call(target)==="DialogLastCreated" && sdk(target))) return;
                if (create.has(name)) {
                    if (pending || !owner) return;
                    pending="DialogControlLastCreated";
                    fresh=true;
                    list=name==="DialogControlCreate" &&
                        ["c_triggerControlTypePulldown","c_triggerControlTypeListBox"].includes(text(args[0]));
                }
            } else {
                if (!fresh || call(target)!=="DialogControlLastCreated" || !sdk(target)) return;
                // The live row journal supplies labels and selection, including
                // later player-specific edits. Never append constructor rows.
                if (list && !pending && ["DialogControlAddItem","DialogControlSelectItem"].includes(name)) {
                    end=Math.min(end,i);
                    continue;
                }
                if (!controls.has(name)) return;
            }
            if (end!==statements.length) return;
        }
        if (!pending && assigned.size>=2) visit(fn,statements.slice(0,end));
    }
    for (const stmt of fn.body.statements) {
        let n=stmt;
        while (tag(n)==="IfStatement") {
            if (tag(n.thenStatement)==="Block") project(n.thenStatement);
            n=n.elseStatement;
            if (tag(n)==="Block") project(n);
        }
    }
}
