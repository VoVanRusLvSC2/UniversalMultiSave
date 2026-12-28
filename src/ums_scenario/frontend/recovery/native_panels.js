// Match an author factory, then prove that each published panel is only
// moved or inspected. Other controls created by the same helper are distinct.
function umsNativePanels(source, requested) {
    const file=new sdk_parser.Parser().parseFile("native-panels.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? text(n.expression) : "";
    const set=n=>tag(n)==="BinaryExpression" && text(n.operatorToken)==="=";
    const direct=(n,name,k)=>call(n)===name && n.arguments.length===k;
    const body=new Map(), shadow=new Set(), ids=new Map(), result=[];
    const literal=n=>tag(n)==="NumericLiteral" || tag(n)==="FalseKeyword" ||
        tag(n)==="TrueKeyword" || tag(n)==="Identifier" ||
        tag(n)==="PrefixUnaryExpression" && text(n.operator)==="-" && literal(n.operand);
    for(const n of file.statements) if(tag(n)==="FunctionDeclaration") {
        const name=text(n.name);
        shadow.add(name);
        if(n.body) body.set(name,body.has(name)?null:n);
    }
    function walk(node,fn) {
        const stack=[node];
        while(stack.length) {
            const n=stack.pop();
            fn(n);
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
    }
    walk(file,n=>{
        if(tag(n)==="Identifier") {
            const name=text(n);
            if(!ids.has(name)) ids.set(name,[]);
            ids.get(name).push(n);
        }
        if(["ParameterDeclaration","VariableDeclaration"].includes(tag(n)) && n.parent!==file)
            shadow.add(text(n.name));
    });
    const native=["DialogControlCreate","DialogControlSetPosition","DialogControlSetSize",
        "DialogControlLastCreated","PlayerGroupAll","FixedToInt","c_triggerControlTypePanel",
        "libNtve_gf_SetDialogItemImageType2","DialogControlGetOffsetX","DialogControlGetOffsetY",
        "c_invalidDialogControlId","DialogControlDestroyAll","DialogDestroyAll"];
    if(native.some(name=>shadow.has(name)) || ids.has("DialogControlDestroyAll") || ids.has("DialogDestroyAll")) return "[]";
    function factory(fn,slot) {
        if(!fn || !fn.parameters[slot] || fn.body.statements.some(s=>tag(s)!=="ExpressionStatement")) return false;
        const params=new Set(fn.parameters.map(p=>text(p.name)));
        const simple=n=>literal(n) && (tag(n)!=="Identifier" || params.has(text(n)) || text(n).startsWith("c_")) ||
            direct(n,"FixedToInt",1) && params.has(text(n.arguments[0]));
        const [first,...rest]=fn.body.statements.map(s=>s.expression);
        if(!direct(first,"DialogControlCreate",2) || text(first.arguments[0])!==text(fn.parameters[slot].name) ||
           text(first.arguments[1])!=="c_triggerControlTypePanel") return false;
        const required=new Map([["DialogControlSetPosition",5],["DialogControlSetSize",4]]);
        let image=false;
        for(const e of rest) {
            if(!call(e) || !direct(e.arguments[0],"DialogControlLastCreated",0)) return false;
            if(direct(e,"libNtve_gf_SetDialogItemImageType2",3) && !image &&
               tag(e.arguments[1])==="FalseKeyword" && direct(e.arguments[2],"PlayerGroupAll",0)) {
                image=true;
                continue;
            }
            if(required.get(call(e))!==e.arguments.length || !direct(e.arguments[1],"PlayerGroupAll",0) ||
               !e.arguments.slice(2).every(simple)) return false;
            required.delete(call(e));
        }
        return !required.size;
    }
    // A scratch alias is safe only when a consumer creates another control
    // first and uses the parameter exclusively in comparisons.
    function borrow(n,helpers) {
        const e=n.parent, fn=body.get(call(e));
        if(!fn || fn.parameters.length!==e.arguments.length ||
           tag(fn.body.statements[0])!=="ExpressionStatement" ||
           !direct(fn.body.statements[0].expression,"DialogControlCreate",2) ||
           !fn.body.statements[0].expression.arguments.every(literal)) return false;
        const at=e.arguments.indexOf(n);
        if(at<0) return false;
        const key=text(fn.parameters[at].name);
        let safe=true;
        walk(fn.body,v=>{
            if(tag(v)==="Identifier" && text(v)===key && !(tag(v.parent)==="BinaryExpression" &&
                ["==","!=",">","<",">=","<="].includes(text(v.parent.operatorToken)))) safe=false;
        });
        helpers.add(call(e));
        return safe;
    }
    // Prove takeover on the first iteration. Evaluate only comparisons of
    // literal local initializers. A zero-trip loop leaves the panel exposed.
    function loopConsumer(list,at,local,helpers) {
        const locals=new Set(list.filter(s=>tag(s)==="VariableDeclaration" &&
            text(s.type)==="int").map(s=>text(s.name)));
        const known=new Map();
        while(at<list.length && tag(list[at])==="ExpressionStatement" && set(list[at].expression)) {
            const e=list[at++].expression, key=text(e.left);
            if(!locals.has(key) || key===local || tag(e.right)!=="NumericLiteral") return false;
            const value=Number(text(e.right));
            if(!Number.isInteger(value) || value<0 || value>2147483647) return false;
            known.set(key,value);
        }
        const loop=list[at];
        if(tag(loop)!=="ForStatement" || loop.initializer || tag(loop.statement)!=="Block") return false;
        function evaluate(n) {
            if(tag(n)==="ParenthesizedExpression") return evaluate(n.expression);
            if(tag(n)==="NumericLiteral" && text(n)==="0") return 0;
            if(tag(n)==="Identifier") return known.get(text(n));
            if(tag(n)!=="BinaryExpression") return;
            const a=evaluate(n.left), b=evaluate(n.right), op=text(n.operatorToken);
            if(typeof a==="boolean" && typeof b==="boolean") {
                if(op==="&&") return a && b;
                if(op==="||") return a || b;
            }
            if(typeof a==="number" && typeof b==="number") {
                if(op==="<=") return a<=b;
                if(op===">=") return a>=b;
                if(op==="<") return a<b;
                if(op===">") return a>b;
            }
        }
        if(evaluate(loop.condition)!==true) return false;
        for(const stmt of loop.statement.statements) {
            if(tag(stmt)!=="ExpressionStatement") return false;
            const e=stmt.expression;
            if(call(e)) {
                const alias=e.arguments.find(arg=>text(arg)===local);
                return !!alias && e.arguments.every(literal) && borrow(alias,helpers);
            }
            if(!set(e) || !locals.has(text(e.left))) return false;
            const pure=n=>tag(n)==="NumericLiteral" ||
                (tag(n)==="Identifier" && locals.has(text(n))) ||
                (tag(n)==="ParenthesizedExpression" && pure(n.expression)) ||
                (tag(n)==="BinaryExpression" && ["+","-","*"].includes(text(n.operatorToken)) &&
                    pure(n.left) && pure(n.right));
            if(!pure(e.right)) return false;
        }
        return false;
    }
    // The parent certificate already proves the exact MapInit constructor.
    // Accept its direct publication before the panel, without replaying it.
    function ownerPrefix(list,at,owner,preset,slot,helpers) {
        const invoke=list[at-1].expression;
        if(!preset || body.get(preset)?.parameters.length!==0 || text(invoke.arguments[slot])!==owner) return;
        const deps=["DialogLastCreated","DialogSetVisible","PlayerGroupAll"];
        if(deps.some(name=>shadow.has(name))) return;
        const first=list.findIndex(s=>tag(s)==="ExpressionStatement" && direct(s.expression,preset,0));
        if(first<0 || first>=at-1) return;
        let published=false;
        for(const stmt of list.slice(first+1,at-1)) {
            const e=stmt.expression;
            if(tag(stmt)!=="ExpressionStatement") return;
            if(direct(e,"DialogSetVisible",3) && direct(e.arguments[0],"DialogLastCreated",0) &&
               direct(e.arguments[1],"PlayerGroupAll",0) && ["TrueKeyword","FalseKeyword"].includes(tag(e.arguments[2]))) continue;
            if(!set(e) || !direct(e.right,"DialogLastCreated",0)) return;
            if(text(e.left)===owner && !published) published=true;
            else if(tag(e.left)!=="Identifier" || !list.some(n=>tag(n)==="VariableDeclaration" &&
                text(n.type)==="int" && text(n.name)===text(e.left))) return;
        }
        if(!published || !invoke.arguments.every((n,i)=>i===slot || literal(n))) return;
        for(const dep of [...deps,preset]) helpers.add(dep);
        return first;
    }
    for(const [field,maker,slot,callback,trigger,owner,preset] of JSON.parse(requested)) {
        const [root]=field.split("."), fn=body.get(callback);
        if(!fn || shadow.has(root) || !factory(body.get(maker),slot)) continue;
        const helpers=new Set([...native,maker,callback,trigger]);
        const uses=ids.get(trigger)||[];
        if(uses.length!==3 || !uses.some(n=>direct(n.parent,"TriggerAddEventMapInit",1)) ||
           !uses.some(n=>set(n.parent) && n.parent.left===n &&
             direct(n.parent.right,"TriggerCreate",1) && text(n.parent.right.arguments[0])===JSON.stringify(callback)) ||
           (ids.get(callback)||[]).some(n=>tag(n.parent)!=="FunctionDeclaration")) continue;
        let valid=true, publication=null, writes=0, init=0;
        for(const id of ids.get(root)||[]) {
            if(tag(id.parent)==="VariableDeclaration" && id.parent.name===id && id.parent.parent===file) continue;
            let x=id;
            while(tag(x.parent)==="PropertyAccessExpression" && x.parent.expression===x) x=x.parent;
            if(text(x)!==field) {
                if(x===id || field.startsWith(text(x)+".")) valid=false;
                continue;
            }
            const e=x.parent;
            if(set(e) && e.left===x) {
                if(text(e.right)==="c_invalidDialogControlId" && e.parent.parent===body.get("InitGlobals")?.body) init++;
                else if(!publication && direct(e.right,"DialogControlLastCreated",0) && e.parent.parent===fn.body)
                    publication=e.parent;
                else valid=false;
            } else if(direct(e,"DialogControlSetPosition",5) && e.arguments[0]===x) writes++;
            else if(!(direct(e,"DialogControlGetOffsetX",2) || direct(e,"DialogControlGetOffsetY",2)) ||
                    e.arguments[0]!==x) valid=false;
        }
        if(!valid || !publication || init!==1) continue;
        const list=fn.body.statements, at=list.indexOf(publication);
        if(at<1 || !direct(list[at-1].expression,maker,body.get(maker).parameters.length)) continue;
        // Do not cross a suspension or an opaque initializer before creation.
        const prefix=ownerPrefix(list,at,owner,preset,slot,helpers);
        for(const stmt of list.slice(0,prefix??at-1)) walk(stmt,n=>{
            if(tag(n)==="CallExpression" || tag(n)==="ReturnStatement" &&
               tag(stmt)!=="IfStatement") valid=false;
        });
        if(!valid || (prefix===undefined && !list[at-1].expression.arguments.every(literal))) continue;
        if(list.slice(0,at).some(s=>!["ExpressionStatement","VariableDeclaration"].includes(tag(s)) &&
            !(tag(s)==="IfStatement" && text(s.expression)==="!"+text(fn.parameters[1]?.name) &&
              !s.elseStatement && s.thenStatement.statements?.length===1 &&
              tag(s.thenStatement.statements[0])==="ReturnStatement"))) continue;
        const alias=list[at+1]?.expression;
        if(!set(alias) || !direct(alias.right,"DialogControlLastCreated",0) || tag(alias.left)!=="Identifier") continue;
        const local=text(alias.left);
        if(!list.some(s=>tag(s)==="VariableDeclaration" && text(s.name)===local && text(s.type)==="int")) continue;
        walk(fn.body,n=>{
            if(tag(n)!=="Identifier" || text(n)!==local || n===alias.left) return;
            const p=n.parent;
            if(tag(p)==="VariableDeclaration" && p.name===n) return;
            if(set(p) && p.left===n && text(p.right)==="c_invalidDialogControlId" && p.pos<alias.pos) return;
            if(!borrow(n,helpers)) valid=false;
        });
        const next=list[at+2]?.expression;
        if(!valid) continue;
        if(call(next)) {
            if(!next.arguments.some(arg=>text(arg)===local) || !next.arguments.every(literal)) continue;
        } else if(!loopConsumer(list,at+2,local,helpers)) continue;
        result.push([field,writes,[...helpers].sort()]);
    }
    return JSON.stringify(result);
}
