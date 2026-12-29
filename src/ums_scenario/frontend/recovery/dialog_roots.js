// Track reverse call edges to the only events that can start a dialog creator.
// This proves reachability inside one script. A library closure is still needed.
function umsDialogRoots(text, sources="{}", required="[]", allowed="[]", link=false) {
    const file=umsAnalysisFile("dialog-roots.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    let source=text;
    const spell=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const externalNames=new Set();
    const neutral=new Map(JSON.parse(allowed)), callbacks=new Set();
    const leaves=link && neutral;
    const requested=new Set(), readers=new Set(), blocked=new Set();
    const refs=new Map(), literals=new Map(), bodies=new Set(), makers=new Set();
    function add(map,key,entry) {
        if(!map.has(key)) map.set(key,[]);
        map.get(key).push(entry);
    }
    const providers=JSON.parse(sources);
    const imports=new Set(["TriggerLibs/NativeLib","TriggerLibs/natives",...Object.keys(providers)]);
    const edges=new Map(), foreign=new Set(), signatures=new Map();
    const stack=[[file,"",false]];
    for(const [id,body] of Object.entries(providers)) {
        const lib=umsAnalysisFile(id+".galaxy",body);
        if(lib.parseDiagnostics.length || lib.additionalSyntacticDiagnostics.length) return null;
        stack.push([lib,"",body]);
    }
    while(stack.length) {
        let [n,owner,external]=stack.pop();
        source=external || text;
        if(tag(n)==="IncludeStatement" &&
           !imports.has(n.path.value.replace(/(?:_h)?(?:\.galaxy)?$/,""))) return null;
        const p=n.parent;
        if(tag(n)==="FunctionDeclaration" && n.body) {
            owner=spell(n.name);
            if(bodies.has(owner)) return null;
            bodies.add(owner);
            if(!external && spell(n.type)==="bool" && n.parameters.length===2 &&
               n.parameters.every(param=>spell(param.type)==="bool")) callbacks.add(owner);
            if(external) {
                foreign.add(owner);
                signatures.set(owner,n.parameters.length);
            }
        }
        if(external && (tag(n)==="Identifier" || tag(n)==="StringLiteral")) externalNames.add(spell(n).replace(/^"|"$/g,""));
        if(!external && tag(n)==="Identifier" && !(tag(p)==="FunctionDeclaration" && p.name===n))
            add(refs,spell(n),[n,owner]);
        if(!external && tag(n)==="StringLiteral") add(literals,spell(n).slice(1,-1),n);
        if(leaves && tag(n)==="Identifier") {
            const id=spell(n);
            if(id==="DialogControlLastCreated") {
                if(external || call(p)!==id || p.arguments.length!==0) return null;
                readers.add(owner);
            }
            if(p.name===n && tag(p)!=="FunctionDeclaration") blocked.add(id);
        }
        if(tag(n)==="CallExpression") {
            if(tag(n.expression)!=="Identifier") return null;
            if(call(n)==="TriggerCreate" && tag(n.arguments[0])!=="StringLiteral") return null;
            const id=call(n);
            if(id==="ExecuteFunc" || id==="TriggerCreateFromName" ||
               id==="DialogCreateFromTemplate" || id==="DialogDisplay") return null;
            if(["DialogDestroy","DialogDestroyAll","libNtve_gf_DisplayScreenButton",
                "libNtve_gf_DisplayScreenLabel","libNtve_gf_DisplayScreenImage",
                "libNtve_gf_DisplayBossBar"].includes(id)) return null;
            if(id==="DialogCreate") {
                if(external) return null;
                makers.add(owner);
            }
            if(external) add(edges,owner,[id,n.arguments.length]);
            else if(leaves) requested.add(id);
        }
        sdk_utils.forEachChild(n,c=>{stack.push([c,owner,external]);});
    }
    source=text;
    for(const name of neutral.keys()) if(bodies.has(name)) return null;
    const pending=JSON.parse(required).map(spec=>spec.split("/"));
    const checked=new Set();
    while(pending.length) {
        const [id,count]=pending.pop();
        if(!bodies.has(id) && neutral.has(id) && neutral.get(id)===Number(count)) continue;
        if(!foreign.has(id) || signatures.get(id)!==Number(count)) return null;
        if(checked.has(id)) continue;
        checked.add(id);
        pending.push(...(edges.get(id)||[]));
    }
    for(const name of ["DialogCreate","TriggerCreate","TriggerAddEventMapInit","TriggerExecute"])
        if(bodies.has(name)) return null;
    const bindings=new Map();
    const active=new Set(), verified=new Set(), events=new Set();
    function visit(name) {
        if(verified.has(name)) return true;
        if(externalNames.has(name) || active.has(name) || !name || !bodies.has(name)) return false;
        active.add(name);
        let edges=0;
        for(const [ref,owner] of refs.get(name)||[]) {
            if(ref.parent.expression!==ref || call(ref.parent)!==name || !visit(owner)) return false;
            edges++;
        }
        if((literals.get(name)||[]).length>1) return false;
        for(const lit of literals.get(name)||[]) {
            if(!callbacks.has(name)) return false;
            const create=lit.parent, bind=create.parent;
            if(call(create)!=="TriggerCreate" || create.arguments.length!==1 ||
               tag(bind)!=="BinaryExpression" || bind.right!==create || spell(bind.operatorToken)!=="=" ||
               tag(bind.left)!=="Identifier") return false;
            const key=spell(bind.left);
            if(externalNames.has(key)) return false;
            bindings.set(key,name);
            let declarations=0;
            for(const [ref,owner] of refs.get(key)||[]) {
                const p=ref.parent;
                if(ref===bind.left) continue;
                if(tag(p)==="VariableDeclaration" && p.name===ref && p.parent===file &&
                   spell(p.type)==="trigger" && !p.initializer) { declarations++; continue; }
                if(!call(p) || p.arguments[0]!==ref) return false;
                if(call(p)==="TriggerAddEventMapInit" && p.arguments.length===1) {
                    if(events.has(key)) return false;
                    events.add(key);
                }
                else if(call(p)!=="TriggerExecute" || p.arguments.length!==3 || !visit(owner)) return false;
                edges++;
            }
            if(declarations!==1) return false;
        }
        if(!edges) return false;
        active.delete(name);
        verified.add(name);
        return true;
    }
    if(!makers.size || ![...makers].every(visit) || !events.size) return null;
    if(leaves) {
        // Bank operations can dispatch events. No such callback may read
        // the cursor. Every author read must have an init-only call chain.
        if(!readers.size || ![...readers].every(visit)) return null;
        const safe=new Map(), activeCalls=new Set();
        function closure(id) {
            if(safe.has(id)) return safe.get(id);
            if(blocked.has(id) || activeCalls.has(id) || activeCalls.size>=32) return null;
            if(!foreign.has(id)) return !bodies.has(id) && leaves.has(id) ? [id] : null;
            activeCalls.add(id);
            const names=new Set([id]);
            for(const [target,argc] of edges.get(id)||[]) {
                const child=closure(target);
                if(!child || (signatures.get(target)??leaves.get(target))!==argc) {
                    activeCalls.delete(id);
                    return null;
                }
                for(const name of child) names.add(name);
            }
            activeCalls.delete(id);
            const result=[...names].sort();
            safe.set(id,result);
            return result;
        }
        const contracts=[];
        for(const name of requested) {
            if(!foreign.has(name)) continue;
            const deps=closure(name);
            if(deps) contracts.push([name,[signatures.get(name),deps]]);
        }
        return JSON.stringify({contracts,creators:[...readers].sort(),callbacks:[...verified].sort(),
                               bindings:[...bindings].sort(),events:[...events].sort()});
    }
    return JSON.stringify({creators:[...makers].sort(),callbacks:[...verified].sort(),
                           bindings:[...bindings].sort(),events:[...events].sort()});
}
