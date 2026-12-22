function umsTree(text, full) {
    const file = new sdk_parser.Parser().parseFile('input.galaxy', text);
    const host = umsHost();
    if (!file.parseDiagnostics.length && text.includes("const") && text.includes("TriggerCreate")) host.add(file);
    return JSON.stringify(umsIndex(file,text,full,host));
}

function umsIndex(file,text,full,host) {
    const functions = [], calls = [], nodes = [], triggers = [];
    const spell = node => text.slice(node.pos, node.end).trim();
    const uses = new Map(), declarations = new Set(), candidates = [];
    const kindOf = node => node && sdk_utils.getKindName(node.kind);
    const preambles = [];
    const intConstants = [];
    const hooked = new Set(), escaped = new Set();
    const pending = [[file,-1,-1]];
    while (pending.length) {
        let [n,parent,owner] = pending.pop();
        const kind = sdk_utils.getKindName(n.kind);
        if (kind === 'Identifier') {
            const id = spell(n);
            uses.set(id, (uses.get(id) || 0) + 1);
            // Stock layout handles are safe only if no assignment, alias,
            // direct destroy or opaque argument can change their lifetime.
            if (id.startsWith("gv_")) {
                const p = n.parent;
                const tag = kindOf(p);
                if (tag === "BinaryExpression" && p.left === n && kindOf(p.operatorToken)==="EqualsToken") {
                    if (kindOf(p.right)==="CallExpression" && spell(p.right.expression)==="DialogControlLastCreated") {
                        const siblings = p.parent?.parent?.statements;
                        const at = siblings ? siblings.indexOf(p.parent) : -1;
                        const prev = at > 0 ? siblings[at-1]?.expression : null;
                        if (kindOf(prev)==="CallExpression" && spell(prev.expression)==="DialogControlHookupStandard"
                                && !hooked.has(id)) hooked.add(id);
                        else escaped.add(id);
                    } else if (spell(p.right)!=="c_invalidDialogControlId") escaped.add(id);
                } else if (!(tag==="VariableDeclaration" && p.name === n && !p.initializer)
                        && !(tag==="CallExpression" && p.arguments[0]===n
                             && /^DialogControl(Set|Is|Get|Fade)/.test(spell(p.expression)))) escaped.add(id);
            }
        }
        if (kind === "VariableDeclaration" && owner === -1 && kindOf(n.type)==="IntKeyword"
                && kindOf(n.initializer)==="NumericLiteral" && /^const\s/.test(spell(n))) {
            intConstants.push([spell(n.name), spell(n.initializer)]);
        }
        if (kind === 'VariableDeclaration' && owner === -1
                && kindOf(n.type) === 'TriggerKeyword' && kindOf(n.initializer) === 'NullKeyword') {
            declarations.add(spell(n.name));
        }
        if (kind === 'FunctionDeclaration' && n.body && n.name) {
            owner = functions.length;
            functions.push([n.name.pos, n.body.end, spell(n.name)]);
            if (n.parameters?.length === 2) {
                const [check,run] = n.parameters.map(p=>spell(p.name));
                const locals = new Set();
                let valid = true, boundary = null;
                for (const stmt of n.body.statements) {
                    const test = stmt.expression;
                    const tag = kindOf(stmt);
                    if (tag === "VariableDeclaration") {
                        locals.add(spell(stmt.name));
                        continue;
                    }
                    if (tag === "IfStatement" && !stmt.elseStatement) {
                        if (kindOf(test) === "Identifier" && spell(test) === check) {
                            if (boundary !== null) valid=false;
                            boundary = stmt.pos;
                            continue;
                        }
                        if (kindOf(test) === "PrefixUnaryExpression"
                                && spell(test).replace(/\s/g,"") === "!"+run) {
                            const block = stmt.thenStatement?.statements;
                            if (valid && block?.length === 1 && kindOf(block[0]) === "ReturnStatement"
                                    && kindOf(block[0].expression) === "TrueKeyword") {
                                preambles.push([n.body.pos, boundary ?? stmt.pos,stmt.pos,stmt.end,owner]);
                            }
                        }
                    }
                    // Delay only local stores from pure values. A call in a
                    // condition-only evaluation cannot be dropped or duplicated.
                    if (boundary !== null || tag !== "ExpressionStatement"
                            || kindOf(test) !== "BinaryExpression"
                            || kindOf(test.operatorToken) !== "EqualsToken"
                            || kindOf(test.left) !== "Identifier" || !locals.has(spell(test.left))) break;
                    const value = test.right;
                    if (!["NullKeyword","FalseKeyword","TrueKeyword","StringLiteral","NumericLiteral","Identifier"].includes(kindOf(value))
                            && !(kindOf(value)==="PrefixUnaryExpression" && kindOf(value.operand)==="NumericLiteral")
                            && !(kindOf(value)==="CallExpression" && !value.arguments.length
                                 && ["PlayerGroupEmpty","UnitGroupEmpty","EventUnit","EventPlayer","EventDialogControl"].includes(spell(value.expression)))) break;
                }
            }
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
                if (callback && owner >= 0 && kindOf(handle) === 'Identifier'
                        && kindOf(n.arguments[0]) === 'StringLiteral' && n.arguments.length === 1
                        && kindOf(parentNode) === 'BinaryExpression'
                        && kindOf(parentNode.operatorToken) === 'EqualsToken') {
                    const stmt = parentNode.parent;
                    const block = stmt?.parent;
                    const guard = block?.parent;
                    const cond = guard?.expression;
                    const seq = guard?.parent?.statements;
                    const pos = seq ? seq.indexOf(guard) : -1;
                    const dispatch = pos >= 0 ? seq[pos+1]?.expression : null;
                    const h = spell(handle);
                    // Only the four proven uses are legal. Never pre-create an
                    // observable handle or a trigger with event registrations.
                    if (kindOf(stmt) === 'ExpressionStatement' && block?.statements?.length === 1
                            && kindOf(guard) === 'IfStatement' && !guard.elseStatement
                            && guard.thenStatement === block && kindOf(cond) === 'BinaryExpression'
                            && kindOf(cond.operatorToken) === 'EqualsEqualsToken'
                            && kindOf(cond.left) === 'Identifier' && spell(cond.left) === h
                            && kindOf(cond.right) === 'NullKeyword'
                            && pos >= 0 && kindOf(seq[pos+1]) === 'ExpressionStatement'
                            && kindOf(dispatch) === 'CallExpression' && spell(dispatch.expression) === 'TriggerExecute'
                            && dispatch.arguments.length === 3 && spell(dispatch.arguments[0]) === h
                            && dispatch.arguments.slice(1).every(arg => kindOf(arg) === 'FalseKeyword')) {
                        candidates.push([callback,h]);
                    }
                }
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
    const lazy = candidates.filter(([cb,h]) => declarations.has(h) && uses.get(h) === 4);
    const stockHooks = [...hooked].filter(h=>!escaped.has(h));
    const result = {functions, calls, nodes, triggers, errors, includes, lazy, preambles, intConstants, stockHooks};
    if (!errors.length) {
        result.state = umsState(file,text);
        if (text.includes("gv_") || text.includes("Dialog")) result.widgets = umsWidgets(file,text);
    }
    if (full && !errors.length) {
        result.flow = umsFlow(file);
        result.semantic = umsCheck(file, host);
    }
    return result;
}

// Validate generated code with the same grammar as the input. Return only
// diagnostics so no large syntax trees stay reachable between worker checks.
function umsWorkerErrors(source) {
    const file = new sdk_parser.Parser().parseFile("worker.galaxy", source);
    return JSON.stringify([...file.parseDiagnostics,...file.additionalSyntacticDiagnostics]
        .map(d => String(d.messageText ?? d)));
}

// A transient image belongs to one worker invocation. Only rebuild a closed
// constructor / placement / sleep / destroy sequence with no escaping ID.
function umsImagePlan(source) {
    const file = new sdk_parser.Parser().parseFile("image.galaxy", source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const block = file.statements[0]?.body?.statements;
    if (!block) return null;
    const kind = n=>n && sdk_utils.getKindName(n.kind);
    const spell = n=>source.slice(n.pos,n.end).trim();
    const call = stmt=>kind(stmt?.expression)==="CallExpression" ? spell(stmt.expression.expression) : "";
    const factory = block.findIndex(n=>call(n)==="libNtve_gf_CreateDialogItemImage");
    if (factory < 0) return null;
    const assign = block[factory+1]?.expression;
    if (kind(assign)!=="BinaryExpression" || kind(assign.operatorToken)!=="EqualsToken"
            || kind(assign.left)!=="Identifier" || kind(assign.right)!=="CallExpression"
            || spell(assign.right)!=="DialogControlLastCreated()") return null;
    const id = spell(assign.left);
    const loop = block.findIndex(n=>kind(n)==="WhileStatement");
    if (loop <= factory+1 || call(block[loop+1])!=="DialogControlDestroy"
            || spell(block[loop+1].expression.arguments[0])!==id) return null;
    const steps = block[loop].statement?.statements;
    if (!steps || steps.length < 2 || call(steps.at(-1))!=="Wait"
            || call(steps.at(-2))!=="DialogControlSetPosition") return null;
    const position = steps.at(-2);
    if (spell(position.expression.arguments[0])!==id) return null;
    const prefix = block.slice(factory+2,loop);
    for (const n of prefix) {
        if (!["libNtve_gf_SetDialogItemRotation","DialogControlFadeTransparency"].includes(call(n))
                || ![id,"DialogControlLastCreated()"].includes(spell(n.expression.arguments[0]))) return null;
    }
    const locals = new Set(block.filter(n=>kind(n)==="VariableDeclaration" && kind(n.type)==="IntKeyword")
        .map(n=>spell(n.name)));
    if (!locals.has(id)) return null;
    const parent = block[factory].expression.arguments[0];
    if (kind(parent)!=="Identifier" || locals.has(spell(parent))) return null;
    const inputs = new Set();
    function pure(n) {
        switch(kind(n)) {
            case "StringLiteral": case "NumericLiteral": case "FalseKeyword": case "TrueKeyword": return true;
            case "Identifier": {
                const name=spell(n);
                if (name===id || name.startsWith("c_") || n===parent) return true;
                if (!locals.has(name)) return false;
                inputs.add(name);
                return true;
            }
            case "PrefixUnaryExpression": return kind(n.operand)==="NumericLiteral";
            case "CallExpression":
                return ["Color","ColorWithAlpha","StringToText","PlayerGroupAll","DialogControlLastCreated"]
                    .includes(spell(n.expression)) && n.arguments.every(pure);
        }
        return false;
    }
    const recipe = [block[factory], ...prefix, position];
    if (!recipe.every(n=>n.expression.arguments.every(pure))) return null;
    const fixedInputs = new Set();
    for (const stmt of [block[factory], ...prefix]) {
        for (const arg of stmt.expression.arguments) {
            if (inputs.has(spell(arg))) fixedInputs.add(spell(arg));
        }
    }
    for (const n of steps.slice(0,-2)) {
        const expr=n.expression;
        if (kind(expr)!=="BinaryExpression" || !locals.has(spell(expr.left))
                || spell(expr.left)===id || fixedInputs.has(spell(expr.left))) return null;
    }
    // A second use, even in a helper argument or a nested expression, can
    // imply aliasing or an additional suspension outside this recipe.
    const allowed = new Set([assign.left,block[loop+1].expression.arguments[0],
                             ...prefix.map(s=>s.expression.arguments[0]),position.expression.arguments[0]]);
    let safe=true;
    function inspect(n) {
        if (kind(n)==="Identifier" && spell(n)===id && !allowed.has(n)
                && !(n.parent?.name===n && kind(n.parent)==="VariableDeclaration")
                && !(n.parent?.left===n && spell(n.parent.right)==="c_invalidDialogControlId")) safe=false;
        if (kind(n)==="CallExpression" && spell(n.expression)==="Wait" && n!==steps.at(-1).expression) safe=false;
        sdk_utils.forEachChild(n,child=>{inspect(child);});
    }
    inspect(file);
    return safe ? JSON.stringify({id,inputs:[...inputs],parent:spell(parent),
        recreate:[block[factory],block[factory+1],...prefix,position].map(spell)}) : null;
}
