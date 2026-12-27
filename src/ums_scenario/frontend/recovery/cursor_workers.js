// Follow scalar publications across generated asynchronous helpers. A worker
// may run later or never. Only a synchronous creator can end this proof.
function umsWorkerExit(file,{tag,spell,call,defs,hiddenCalls,stockType,native,triggerUses,target}) {
    function independent(root) {
        return umsEveryNode(root,node=>{
            if(tag(node)!=="CallExpression") return true;
            const name=call(node);
            return umsCursorIndependent.has(name) && native(node,name,umsCursorIndependent.get(name));
        });
    }
    // Follow local helper bodies without evaluating any call. A recursive
    // cycle cannot certify itself. Cache only complete dependency sets.
    const summaries=new Map();
    function preserves(root,symbols,depth=0) {
        if(depth>32) return false;
        return umsEveryNode(root,node=>{
            if(tag(node)!=="CallExpression") return true;
            const name=call(node);
            if(!name || hiddenCalls.has(name)) return false;
            const arity=umsGameplayCursor.get(name) ?? umsCursorIndependent.get(name);
            if(arity!==undefined) return native(node,name,arity);
            const fn=defs.get(name);
            if(!fn?.body || fn.parameters.length!==node.arguments.length) return false;
            if(!summaries.has(name)) {
                summaries.set(name,null);
                const dependencies=new Set([name]);
                if(preserves(fn.body,dependencies,depth+1) ||
                   (fn.parameters.length && spell(fn.type)==="void" && lazyWorker(fn,dependencies,depth+1)))
                    summaries.set(name,dependencies);
            }
            const dependencies=summaries.get(name);
            if(!dependencies) return false;
            for(const dependency of dependencies) symbols.add(dependency);
            return true;
        });
    }
    function lazyWorker(fn,symbols,depth=0) {
        const list=fn.body.statements;
        // GUI action wrappers copy parameters to global mailboxes. Only
        // accept direct copies. No computed index, implicit cursor read,
        // nested dispatch or uninspected argument can enter this prefix.
        if(depth>32 || list.length!==2+fn.parameters.length) return false;
        const slots=new Set();
        for(const [i,param] of fn.parameters.entries()) {
            const stmt=list[i], e=stmt.expression;
            if(tag(stmt)!=="ExpressionStatement" || tag(e)!=="BinaryExpression" ||
               spell(e.operatorToken)!=="=" || tag(e.left)!=="Identifier" ||
               tag(e.right)!=="Identifier" || spell(e.right)!==spell(param.name) ||
               slots.has(spell(e.left))) return false;
            slots.add(spell(e.left));
        }
        const [guard,run]=list.slice(-2), test=guard.expression, execute=run.expression;
        if(tag(guard)!=="IfStatement" || guard.elseStatement || tag(test)!=="BinaryExpression" ||
           spell(test.operatorToken)!=="==" || tag(test.left)!=="Identifier" || tag(test.right)!=="NullKeyword" ||
           tag(guard.thenStatement)!=="Block" || guard.thenStatement.statements.length!==1 ||
           tag(run)!=="ExpressionStatement" || !native(execute,"TriggerExecute",3)) return false;
        const id=spell(test.left), set=guard.thenStatement.statements[0].expression;
        if(!set || tag(set)!=="BinaryExpression" || spell(set.operatorToken)!=="=" ||
           spell(set.left)!==id || !native(set.right,"TriggerCreate",1) ||
           tag(set.right.arguments[0])!=="StringLiteral" || spell(execute.arguments[0])!==id ||
           execute.arguments.slice(1).some(x=>tag(x)!=="FalseKeyword")) return false;
        const refs=triggerUses(id);
        const global=refs.find(n=>n.parent.parent===file && tag(n.parent)==="VariableDeclaration" &&
            n.parent.name===n && n.parent.initializer && tag(n.parent.initializer)==="NullKeyword" && spell(n.parent.type)==="trigger");
        if(!global || refs.length!==4 || ![test.left,set.left,execute.arguments[0]].every(n=>refs.includes(n))) return false;
        const callback=spell(set.right.arguments[0]).slice(1,-1), worker=defs.get(callback);
        if(!worker?.body || hiddenCalls.has(callback) || worker.parameters.length!==2 ||
           spell(worker.type)!=="bool" ||
           !(fn.parameters.length ? preserves(worker.body,symbols,depth+1) : independent(worker.body))) return false;
        symbols.add(id);
        symbols.add(callback);
        return true;
    }
    function creates(fn) {
        for(const stmt of fn.body.statements) {
            if(tag(stmt)==="ExpressionStatement" && stockType(stmt.expression))
                return stmt.expression.arguments.every(independent);
            if(!["ExpressionStatement","VariableDeclaration"].includes(tag(stmt)) || !independent(stmt)) return false;
        }
        return false;
    }
    return function exit(list,start) {
        const symbols=new Set();
        for(let i=start;i<list.length;i++) {
            const stmt=list[i], e=stmt.expression;
            if(!["ExpressionStatement","WhileStatement","ForStatement","IfStatement"].includes(tag(stmt))) return null;
            // An early return bypasses the later synchronous creator.
            if(!umsEveryNode(stmt,n=>tag(n)!=="ReturnStatement")) return null;
            if(independent(stmt) || preserves(stmt,symbols)) continue;
            if(tag(stmt)!=="ExpressionStatement" || tag(e)!=="CallExpression") return null;
            if(native(e,"TriggerExecute",3)) {
                const [ref,check,wait]=e.arguments;
                if(tag(ref)!=="Identifier" || ![check,wait].every(x=>["TrueKeyword","FalseKeyword"].includes(tag(x)))) return null;
                const id=spell(ref), callback=target(id,true);
                if(!callback) return null;
                symbols.add(id);
                symbols.add(callback);
                // Only a final dispatch followed immediately by a literal
                // handler return has no continuation in the current body.
                // Never use asynchronous execution as an allocation barrier.
                const last=list[i+1];
                if(i+2===list.length && tag(last)==="ReturnStatement" &&
                   ["TrueKeyword","FalseKeyword"].includes(tag(last.expression)) &&
                   tag(stmt.parent?.parent)==="FunctionDeclaration") return [...symbols];
                continue;
            }
            const name=call(e), fn=defs.get(name);
            if(!fn?.body || hiddenCalls.has(name) || spell(fn.type)!=="void" ||
               fn.parameters.length!==e.arguments.length || !e.arguments.every(independent)) return null;
            symbols.add(name);
            if(creates(fn)) return [...symbols];
            if(!lazyWorker(fn,symbols)) return null;
        }
        return null;
    };
}
