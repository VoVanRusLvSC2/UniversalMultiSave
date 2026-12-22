// Bind real source files before adding declarations for missing SDK routines.
function umsHost() {
    const globals = new Map();
    const host = {
        documents:new Map(), qualifiedDocuments:new Map(),
        resolveGlobalSymbol:name=>globals.get(name),
        add(file) {
            // Preserve Recovery declaration order and container scopes without
            // recursive descent through deeply nested generated expressions.
            const stack = [[file,undefined]];
            while (stack.length) {
                let [n,scope] = stack.pop();
                if (sdk_utils.isDeclarationKind(n.kind))
                    sdk_binder.declareSymbol(n, host, scope);
                if (sdk_utils.isContainerKind(n.kind)) scope = n.symbol;
                const children = [];
                sdk_utils.forEachChild(n,c=>{ children.push(c); });
                for (let i=children.length-1;i>=0;i--) stack.push([children[i],scope]);
            }
            host.documents.set(file.fileName, file);
            for (const [name, symbol] of file.symbol.members) {
                if (!(symbol.flags & sdk_types.SymbolFlags.Static)) globals.set(name, symbol);
            }
        }
    };
    return host;
}

function umsCallback(target, file, host) {
    // A variable with a mutable initializer is not a fixed callback.
    const seen = new Set();
    while (target && !seen.has(target)) {
        seen.add(target);
        const kind = sdk_utils.getKindName(target.kind);
        if (kind === 'StringLiteral') return target.value;
        if (kind === 'ParenthesizedExpression') { target = target.expression; continue; }
        if (kind !== 'Identifier' || !file.symbol) break;
        const symbol = new sdk_checker.TypeChecker(host).resolveName(target, target.name);
        const decl = symbol?.valueDeclaration;
        if (!decl?.modifiers?.some(t=>sdk_utils.getKindName(t.kind)==='ConstKeyword')) break;
        target = decl.initializer;
    }
    return null;
}

function umsProject(input, api) {
    const host = umsHost(), modules = JSON.parse(api), catalog = modules.core, used = new Set();
    const docs = JSON.parse(input).map(([name,text])=>{
        const file = new sdk_parser.Parser().parseFile(name,text);
        if (!file.parseDiagnostics.length && !file.additionalSyntacticDiagnostics.length) {
            host.add(file);
            const collect = [file];
            while (collect.length) {
                const n = collect.pop();
                const kind = sdk_utils.getKindName(n.kind);
                if (kind==='Identifier') used.add(n.name);
                if (kind==='IncludeStatement' && n.path) {
                    const path = sdk_checker.normalizeGalaxyIncludeIdentity(n.path.value);
                    if (Object.hasOwn(modules,path)) Object.assign(catalog,modules[path]);
                }
                sdk_utils.forEachChild(n,c=>{ collect.push(c); });
            }
        }
        return [file,text];
    });
    let prelude = '';
    for (const name of used) {
        if (host.resolveGlobalSymbol(name) || !Object.hasOwn(catalog,name)) continue;
        if (typeof catalog[name]==='string') {
            if (/^\w+$/.test(catalog[name])) prelude += catalog[name]+' '+name+';\n';
            continue;
        }
        const [result,...params] = catalog[name];
        if (![name,result,...params].every(t=>/^[a-zA-Z_]\w*$/.test(t))) continue;
        prelude += 'native '+result+' '+name+'('+params.map((t,i)=>t+' arg'+i).join(',')+');\n';
    }
    if (prelude) {
        const sdk = new sdk_parser.Parser().parseFile('<catalog>',prelude);
        if (!sdk.parseDiagnostics.length) host.add(sdk);
        else throw Error('Invalid Galaxy signature in catalog');
    }
    return JSON.stringify(docs.map(([file,text])=>umsIndex(file,text,true,host)));
}

function umsCheck(file, host) {
    const types = [], references = [], diagnostics = [], declarations = [];
    const checker = new sdk_checker.TypeChecker(host);
    const printer = new sdk_printer.Printer();
    const ref = (n,sym)=>{
        const decl = sym?.valueDeclaration ?? sym?.declarations[0];
        if (!decl) return;
        const source = sdk_utils.getSourceFileOfNode(decl);
        references.push([n.umsId, source.fileName, decl.line+1, sym.escapedName]);
    };
    const seen = new Set();
    function record(n,t) {
        if (t && !(t.flags & 1) && !seen.has(n)) {
            seen.add(n);
            types.push([n.umsId,t.getName()]);
        }
    }
    const check = checker.checkExpression.bind(checker);
    checker.checkExpression = (n,mode)=>{
        const t = check(n,mode);
        record(n,t);
        return t;
    };
    const ident = checker.checkIdentifier.bind(checker);
    checker.checkIdentifier = (n,...args)=>{
        const pair = ident(n,...args);
        ref(n,pair[0]);
        record(n,pair[1]);
        return pair;
    };
    const member = checker.checkPropertyAccessExpression.bind(checker);
    checker.checkPropertyAccessExpression = n=>{
        const type = member(n);
        ref(n.name,checker.getNodeLinks(n).resolvedSymbol);
        record(n.name,type);
        return type;
    };
    // Keep unavailable dependency names separate from concrete type conflicts.
    // Unknown operands cannot prove a binary operation is invalid.
    const unresolved = new Map(), uncertain = [];
    checker.report = (n,message)=>{
        if (message.startsWith("Undeclared symbol:") && n.name) {
            if (!unresolved.has(n.name)) unresolved.set(n.name,[]);
            unresolved.get(n.name).push(n.umsId);
        } else if (message.includes("UnknownType")) {
            uncertain.push([n.umsId,n.line+1,message]);
        } else diagnostics.push([n.umsId,n.line+1,message]);
    };
    // Resolution and missing includes are reported by the Python include resolver.
    checker.checkIncludeStatement = ()=>{};
    for (const node of file.statements) {
        try {
            if (node.type && node.name)
                declarations.push([node.umsId,node.name.name,printer.printNode(node.type)]);
            checker.checkSourceElement(node);
        } catch (e) {
            diagnostics.push([node.umsId,node.line+1,'Incomplete type analysis: '+String(e)]);
        }
    }
    return {types,references,declarations,diagnostics,unresolved:[...unresolved],uncertain};
}
