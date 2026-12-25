// An editor helper may create once and publish into one of several arrays.
// Resolve the destination and owner from every call, never from array names.
function umsBranchFactories(file,{tag,spell,call,sdkUI,defs,shadows}) {
    const families=[], refs=new Map(), slots=new Set(), globals=new Set();
    function parameter(fn,node,type) {
        return fn.parameters.findIndex(p=>spell(p.name)===spell(node) && spell(p.type)===type);
    }
    function arm(branch,index,selector,arms) {
        const test=branch.expression, block=branch.thenStatement;
        if(tag(test)!=="BinaryExpression" || spell(test.operatorToken)!=="==" ||
           spell(test.left)!==selector || tag(test.right)!=="StringLiteral" ||
           tag(block)!=="Block" || block.statements.length!==1) return false;
        const write=block.statements[0].expression;
        if(tag(write)!=="BinaryExpression" || spell(write.operatorToken)!=="=" ||
           call(write.right)!=="DialogControlLastCreated" || !sdkUI(write.right) ||
           tag(write.left)!=="ElementAccessExpression" || tag(write.left.expression)!=="Identifier") return false;
        const key=spell(test.right), name=spell(write.left.expression), axis=spell(write.left.argumentExpression);
        if(arms.has(key) || !slots.has(name) || shadows.has(name) || axis!==index) return false;
        arms.set(key,[name,write]);
        return true;
    }
    for(const n of file.statements) {
        if(tag(n)!=="VariableDeclaration" || n.initializer) continue;
        if(spell(n.type)==="int") globals.add(spell(n.name));
        if(tag(n.type)==="ArrayType" && /^int\s*\[\s*\d+\s*\]$/.test(spell(n.type))) slots.add(spell(n.name));
    }
    if(!slots.size) return [];
    for(const [name,fn] of defs) {
        if(!fn?.body || spell(fn.type)!=="void") continue;
        const body=fn.body.statements;
        // A helper argument may be reassigned before the constructor.
        // Only accept direct, read-only uses of its formal parameters.
        const params=new Set(fn.parameters.map(p=>spell(p.name)));
        if(!umsEveryNode(fn.body,n=>{
            if(tag(n)!=="Identifier" || !params.has(spell(n))) return true;
            const p=n.parent;
            return (tag(p)==="CallExpression" && p.expression!==n) ||
                (tag(p)==="BinaryExpression" && p.right===n && spell(p.operatorToken)==="=") ||
                (tag(p)==="ElementAccessExpression" && p.argumentExpression===n);
        })) continue;
        for(let i=3;i<body.length;i++) {
            let branch=body[i];
            if(tag(branch)!=="IfStatement") continue;
            const make=body[i-3].expression,hide=body[i-2].expression,copy=body[i-1].expression;
            if(!["libNtve_gf_CreateDialogItemButton","libNtve_gf_CreateDialogItemImage"].includes(call(make)) ||
               !sdkUI(make) || call(hide)!=="DialogControlSetVisible" || !sdkUI(hide) ||
               call(hide.arguments[0])!=="DialogControlLastCreated" || !sdkUI(hide.arguments[0]) ||
               call(hide.arguments[1])!=="PlayerGroupAll" || hide.arguments[1].arguments.length ||
               defs.has("PlayerGroupAll") || tag(hide.arguments[2])!=="FalseKeyword" ||
               tag(copy)!=="BinaryExpression" || spell(copy.operatorToken)!=="=" ||
               tag(copy.left)!=="Identifier") continue;
            const selector=spell(copy.left);
            if(!body.some(s=>tag(s)==="VariableDeclaration" && spell(s.name)===selector && spell(s.type)==="string")) continue;
            const axis=branch.thenStatement?.statements?.[0]?.expression?.left?.argumentExpression;
            if(tag(axis)!=="Identifier" || parameter(fn,axis,"int")<0) continue;
            const parent=parameter(fn,make.arguments[0],"int"), choice=parameter(fn,copy.right,"string");
            if(parent<0 || choice<0) continue;
            const arms=new Map();
            while(tag(branch)==="IfStatement" && arm(branch,spell(axis),selector,arms))
                branch=branch.elseStatement;
            if(arms.size<2 || tag(branch)!=="Block" || branch.statements.length) continue;
            families.push({name,fn,arms,parent,choice,maker:call(make)});
            refs.set(name,[]);
            for(const [n] of arms.values()) refs.set(n,[]);
        }
    }
    if(!families.length) return [];
    umsEveryNode(file,n=>{
        if(tag(n)==="Identifier") refs.get(spell(n))?.push(n);
        return true;
    });
    const result=[];
    // Reject helpers with unaccounted cursor writes or a trailing alias.
    const complete=new Set();
    for(const {fn} of families) {
        const statements=fn.body.statements.filter(s=>tag(s)!=="VariableDeclaration" || s.initializer);
        if(statements.length!==4*families.filter(f=>f.fn===fn).length) continue;
        if(!umsEveryNode(fn.body,n=>tag(n)!=="CallExpression" ||
            (["StringToText","Color","PlayerGroupAll"].includes(call(n)) && !defs.has(call(n))) ||
            (["DialogControlLastCreated","DialogControlSetVisible","libNtve_gf_CreateDialogItemButton",
              "libNtve_gf_CreateDialogItemImage"].includes(call(n)) && sdkUI(n)))) continue;
        complete.add(fn);
    }
    for(const {name,fn,arms,parent,choice,maker} of families) {
        if(!complete.has(fn)) continue;
        let host, count=0;
        const labels=new Set();
        if(!refs.get(name).every(n=>{
            const site=n.parent;
            if(tag(site)==="FunctionDeclaration") return site.name===n;
            if(call(site)!==name || site.expression!==n || site.arguments.length!==fn.parameters.length) return false;
            const owner=spell(site.arguments[parent]), key=spell(site.arguments[choice]);
            if(!globals.has(owner) || shadows.has(owner) || host && host!==owner || !arms.has(key)) return false;
            host=owner; labels.add(key); count++;
            return true;
        }) || labels.size!==arms.size) continue;
        for(const [field,write] of arms.values()) {
            if(!refs.get(field).every(n=>{
                const ref=n.parent, use=ref.parent;
                if(tag(ref)==="VariableDeclaration") return ref.parent===file && ref.name===n;
                if(tag(ref)!=="ElementAccessExpression" || ref.expression!==n) return false;
                if(use===write) return true;
                if(tag(use)==="BinaryExpression" && use.left===ref && spell(use.operatorToken)==="=" &&
                   spell(use.right)==="c_invalidDialogControlId") return true;
                return ["DialogControlSetEnabled","DialogControlSetVisible"].includes(call(use)) &&
                    sdkUI(use) && use.arguments[0]===ref;
            })) continue;
            const effects=new Set(["DialogControlSetVisible"]);
            for(const ref of refs.get(field)) {
                const operation=call(ref.parent.parent);
                if(operation) effects.add(operation);
            }
            result.push([field+"[]",host,maker,name,count,[...effects].sort()]);
        }
    }
    return result;
}
