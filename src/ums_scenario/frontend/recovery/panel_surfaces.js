// A named XML panel has its own visibility defaults. Only accept a single
// startup publication with a closed set of subsequent visible/fade writes.
// No native getter is safe for a property still inherited from the layout.
function umsPanelSurfaces(file, tag, word, local, recipes, entry) {
    const panel="c_triggerControlTypePanel", hook="DialogControlHookupStandard";
    const cursor="DialogControlLastCreated", show="DialogControlSetVisible";
    const fade="DialogControlFadeTransparency", position="DialogControlSetPosition";
    const candidates=new Map(), roots=new Set(), paths=new Map();
    const api=(n,name,argc)=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" &&
        word(n.expression)===name && n.arguments.length===argc && !local.has(name);
    const reserved=new Set([panel,hook,cursor,show,fade,position,"c_invalidDialogControlId",
        "PlayerGroupAll","TriggerExecute","TriggerCreate","TriggerAddEventMapInit"]);
    for (const [key, rules] of recipes) {
        if (rules.length!==1 || rules[0][0].length || rules[0][1]!==panel ||
            !/^\w+(?:\.\w+)?$/.test(key) || !/^"[\w/$.:@ -]+"$/.test(rules[0][2])) continue;
        const root=key.split(".")[0];
        roots.add(root);
        candidates.set(key,{root,path:rules[0][2],uses:[],hook:null,invalid:false});
    }
    if (!candidates.size) return [];
    const globals=new Map(), resetSites=[], unsafe=new Set(), bodies=new Map();
    const stack=[file];
    while(stack.length) {
        const n=stack.pop(), p=n.parent;
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="FunctionDeclaration" && n.body) {
            const id=word(n.name);
            if(bodies.has(id)) return [];
            bodies.set(id,n);
        }
        if(tag(n)==="StringLiteral") {
            const s=word(n).toLowerCase();
            paths.set(s,(paths.get(s)||0)+1);
        }
        if(tag(n)!=="Identifier") continue;
        const id=word(n);
        if(id===entry.entry || id===entry.globals) {
            if(tag(p)!=="FunctionDeclaration" || p.name!==n) {
                if(id===entry.entry || tag(p)!=="CallExpression" || p.arguments.length || p.expression!==n) return [];
                resetSites.push(p);
            }
        }
        if(id===hook && (!api(p,hook,2) || tag(p.arguments[1])!=="StringLiteral")) return [];
        if((id==="DialogControlDestroyAll" || id==="DialogDestroyAll") && tag(p)==="CallExpression") return [];
        if(reserved.has(id) && ["VariableDeclaration","ParameterDeclaration","FunctionDeclaration"].includes(tag(p))
            && p.name===n) return [];
        if(!roots.has(id)) continue;
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
           !p.initializer && !globals.has(id)) {globals.set(id,p);continue;}
        if(["VariableDeclaration","ParameterDeclaration"].includes(tag(p)) && p.name===n) {
            unsafe.add(id);continue;
        }
        const ref=tag(p)==="PropertyAccessExpression" && p.expression===n ? p : n;
        const key=word(ref);
        if(candidates.has(key)) candidates.get(key).uses.push(ref);
        else if(ref===n) unsafe.add(id);
    }
    if(resetSites.length!==1 || tag(resetSites[0].parent)!=="ExpressionStatement" ||
       resetSites[0].parent.parent!==bodies.get(entry.entry)?.body) return [];
    const init=bodies.get(entry.globals);
    if(!init || paths.has('"'+entry.globals.toLowerCase()+'"')) return [];
    // At-most-once registration is insufficient here. Missing the hookup
    // would leave no baseline for a rollback before its first mutation.
    // Accept the GUI action guard, but reject other early exits and waits.
    function reaches(fn,statement) {
        const statements=fn.body.statements, index=statements.indexOf(statement);
        if(index<0) return false;
        for(const s of statements.slice(0,index)) {
            const test=s.expression;
            if(tag(s)==="IfStatement" && !s.elseStatement && tag(test)==="PrefixUnaryExpression" &&
               word(test.operator)==="!" && fn.parameters.length===2 &&
               tag(test.operand)==="Identifier" && word(test.operand)===word(fn.parameters[1].name) &&
               s.thenStatement.statements?.length===1 && tag(s.thenStatement.statements[0])==="ReturnStatement") continue;
            const pending=[s];
            while(pending.length) {
                const child=pending.pop();
                if(tag(child)==="ReturnStatement") return false;
                if(tag(child)==="CallExpression") {
                    const name=word(child.expression);
                    if(local.has(name) || name==="Wait" || name.startsWith("libNtve_gf_Wait") ||
                       name==="TriggerStop" || (name==="TriggerExecute" &&
                        (!api(child,name,3) || word(child.arguments[2])!=="false"))) return false;
                }
                sdk_utils.forEachChild(child,n=>{pending.push(n);});
            }
        }
        return true;
    }
    const links=new Map(umsStartupEdges(file,tag,word,local).map(
        ([handle,name,caller])=>[name,{handle,caller}]));
    function guaranteed(owner) {
        const visited=new Set();
        let name=word(owner.name);
        while(links.has(name) && !visited.has(name)) {
            visited.add(name);
            const {handle,caller}=links.get(name);
            if(!caller) return true;
            const parent=bodies.get(caller);
            const site=parent?.body.statements.find(s=>tag(s)==="ExpressionStatement" &&
                api(s.expression,"TriggerExecute",3) && word(s.expression.arguments[0])===handle &&
                word(s.expression.arguments[2])==="false");
            if(!site || !reaches(parent,site)) return false;
            name=caller;
        }
        return false;
    }
    // The local name of the panel is explicitly initialized before any
    // callbacks. A map-authored writer or a second alias vetoes the proof.
    const result=[];
    for(const [key,c] of candidates) {
        if(unsafe.has(c.root) || !globals.has(c.root) || paths.get(c.path.toLowerCase())!==1) continue;
        let reset=0, visible=0, fades=0;
        for(const ref of c.uses) {
            const p=ref.parent;
            if(api(p,show,3) && p.arguments[0]===ref) { visible++;continue; }
            if(api(p,fade,4) && p.arguments[0]===ref) { fades++;continue; }
            if(tag(p)!=="BinaryExpression" || p.left!==ref || word(p.operatorToken)!=="=" ||
               tag(p.parent)!=="ExpressionStatement") { c.invalid=true;break; }
            const list=p.parent.parent, owner=list?.parent;
            if(tag(owner)!=="FunctionDeclaration" || owner.body!==list) {c.invalid=true;break;}
            if(word(p.right)==="c_invalidDialogControlId" && owner===init) {reset++;continue;}
            if(c.hook) {c.invalid=true;break;}
            const i=list.statements.indexOf(p.parent), direct=api(p.right,hook,2);
            const binding=direct?p.right:list.statements[i-1]?.expression;
            if(!api(binding,hook,2) || word(binding.arguments[0])!==panel || word(binding.arguments[1])!==c.path ||
               (!direct && (!api(p.right,cursor,0) || tag(list.statements[i-1])!=="ExpressionStatement"))) {
                c.invalid=true;break;
            }
            c.hook={i,owner,direct,statements:list.statements};
        }
        if(c.invalid || !c.hook || !visible) continue;
        const {i,owner,direct,statements}=c.hook;
        const all=n=>api(n,"PlayerGroupAll",0);
        const targets=(n,name,nargs)=>api(n,name,nargs) && api(n.arguments[0],cursor,0) && all(n.arguments[1]);
        // A cursor borrowed later in the same function can silently change
        // this object. Only an unconditional replacement ends the range.
        function closed(start) {
            for(let j=start;j<statements.length;j++) {
                const s=statements[j];
                if(tag(s)==="ExpressionStatement" && api(s.expression,hook,2)) return true;
                const todo=[s];
                while(todo.length) {
                    const x=todo.pop();
                    if(api(x,cursor,0)) return false;
                    sdk_utils.forEachChild(x,c=>{todo.push(c);});
                }
            }
            return true;
        }
        if(direct) {
            if(owner===init && !reset && !fades && closed(i+1) && reaches(owner,statements[i]))
                result.push([key,c.path,"layout",word(owner.name),visible,0]);
            continue;
        }
        if(reset!==1 || owner===init || !guaranteed(owner) || !reaches(owner,statements[i])) continue;
        const [f,v,move]=statements.slice(i+1,i+4).map(n=>tag(n)==="ExpressionStatement" && n.expression);
        if(!targets(f,fade,4) || !targets(v,show,3) || !targets(move,position,5) ||
           !["true","false"].includes(word(v.arguments[2])) || !/^0(?:\.0+)?$/.test(word(f.arguments[2])) ||
           !/^(?:\d+(?:\.\d+)?)$/.test(word(f.arguments[3])) || Number(word(f.arguments[3]))>100 ||
           !closed(i+4)) continue;
        // Position can depend on live dialog geometry. Never evaluate that
        // expression a second time. Reject callbacks inside its arguments.
        const tail=move.arguments.slice(2);
        let valid=true;
        while(tail.length) {
            const n=tail.pop();
            if(tag(n)==="CallExpression" && !api(n,"DialogGetOffsetX",1) &&
               !api(n,"DialogGetOffsetY",1) && !api(n,"DialogLastCreated",0)) {valid=false;break;}
            sdk_utils.forEachChild(n,child=>{tail.push(child);});
        }
        if(valid) result.push([key,c.path,"seeded",word(owner.name),visible+1,fades+1]);
    }
    return result;
}
