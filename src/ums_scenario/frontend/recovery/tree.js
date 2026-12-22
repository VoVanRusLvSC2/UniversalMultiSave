function umsTree(text, full) {
    const file = new sdk_parser.Parser().parseFile('input.galaxy', text);
    const host = umsHost();
    if (!file.parseDiagnostics.length && text.includes("const") && text.includes("TriggerCreate")) host.add(file);
    return JSON.stringify(umsIndex(file,text,full,host));
}

function umsIndex(file,text,full,host) {
    const functions = [], calls = [], nodes = [], triggers = [];
    const spell = node => text.slice(node.pos, node.end).trim();
    const pending = [[file,-1,-1]];
    while (pending.length) {
        let [n,parent,owner] = pending.pop();
        const kind = sdk_utils.getKindName(n.kind);
        if (kind === 'FunctionDeclaration' && n.body && n.name) {
            owner = functions.length;
            functions.push([n.name.pos, n.body.end, spell(n.name)]);
        }
        if (kind === 'CallExpression' && n.expression && n.arguments.length) {
            const name = spell(n.expression);
            if (name === 'TriggerCreate' || name.startsWith('TriggerAddEvent')) {
                const target = n.arguments[0];
                const parentNode = n.parent;
                const handle = name !== 'TriggerCreate' ? target :
                    parentNode?.right === n ? parentNode.left :
                    parentNode?.initializer === n ? parentNode.name : null;
                const callback = name === 'TriggerCreate' ? umsCallback(target, file, host) : null;
                triggers.push({owner, name, line:n.line+1, handle:handle ? spell(handle) : null,
                    callback, args:n.arguments.map(spell)});
            }
        }
        if (kind === 'CallExpression' && n.expression && owner >= 0) {
            calls.push([n.expression.pos, n.end, owner, spell(n.expression), n.arguments.length]);
        }
        if (full) {
            const id = nodes.length;
            n.umsId = id;
            nodes.push([n.pos, n.end, parent, kind, owner, n.line + 1]);
            parent = id;
        }
        const children = [];
        sdk_utils.forEachChild(n, c => { children.push(c); });
        for (let i=children.length-1;i>=0;i--) pending.push([children[i],parent,owner]);
    }
    const errors = [...file.parseDiagnostics, ...file.additionalSyntacticDiagnostics]
        .map(d => String(d.messageText ?? d.message));
    const includes = file.statements.filter(s=>sdk_utils.getKindName(s.kind)==='IncludeStatement' && s.path)
        .map(s=>spell(s.path).slice(1,-1));
    const result = {functions, calls, nodes, triggers, errors, includes};
    if (full && !errors.length) {
        result.flow = umsFlow(file);
        result.semantic = umsCheck(file, host);
    }
    return result;
}
