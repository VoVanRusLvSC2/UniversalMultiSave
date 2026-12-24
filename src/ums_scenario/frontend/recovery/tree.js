function umsTree(text, full) {
    const file = new sdk_parser.Parser().parseFile('input.galaxy', text);
    const host = umsHost();
    if (!file.parseDiagnostics.length && text.includes("const") && text.includes("TriggerCreate")) host.add(file);
    return JSON.stringify(umsIndex(file,text,full,host));
}

function umsIndex(file,text,full,host) {
    const functions = [], calls = [], nodes = [], triggers = [], helperRefs = [];
    const spell = node => text.slice(node.pos, node.end).trim();
    const uses = new Map(), declarations = new Set(), candidates = [];
    const kindOf = node => node && sdk_utils.getKindName(node.kind);
    const preambles = [];
    const dialogFactories = new Map(), conditionalLast = [], regionLookups = [];
    const intConstants = [], identityLiterals = [];
    const identityConstants = new Map(), shadowedKeys = new Set(), keyUses = [];
    const hasIdentities = text.includes("BankLoad") || text.includes("DoodadFromId");
    function unwrapIdentity(key) {
        while (kindOf(key)==="ParenthesizedExpression") key=key.expression;
        return key;
    }
    // An indexed layout is replayable only when its sole variable is the
    // destination index. Never call a map getter during a restore.
    const localFunctions=new Set(file.statements.filter(s=>kindOf(s)==="FunctionDeclaration" &&
        s.name && s.body).map(s=>spell(s.name)));
    function stockUse(call,ref) {
        const name=spell(call.expression);
        if (localFunctions.has(name) || umsControlArities.get(name)!==call.arguments.length) return false;
        return call.arguments[0]===ref || (name==="DialogControlSetPositionRelative" && call.arguments[3]===ref);
    }
    function indexedLayout(node,cursor) {
        if (localFunctions.has("IntToString")) return null;
        const parts=[node], result=[];
        let found=false;
        while(parts.length) {
            const x=parts.pop(), kind=kindOf(x);
            if(kind==="ParenthesizedExpression") parts.push(x.expression);
            else if(kind==="BinaryExpression" && spell(x.operatorToken)==="+")
                parts.push(x.right,x.left);
            else if(kind==="StringLiteral" && /^"[a-zA-Z0-9_/$.:@ -]+"$/.test(spell(x))) result.push(spell(x));
            else if(kind==="CallExpression" && spell(x.expression)==="IntToString" &&
                    x.arguments.length===1 && spell(x.arguments[0])===cursor) {
                found=true;
                result.push("IntToString(i0)");
            } else return null;
        }
        return found && result.length>1 ? "("+result.join("+")+")" : null;
    }
    // Evaluate a bounded GUI integer loop only when the two branches
    // consist entirely of a hookup and its matching handle assignment.
    function loopStock(assignment) {
        const branch=assignment.parent?.parent, test=branch?.parent;
        const body=test?.parent, loop=body?.parent;
        if(kindOf(test)!=="IfStatement" || kindOf(loop)!=="ForStatement" ||
           loop.statement!==body || body.statements?.length!==1 || loop.initializer) return null;
        const list=loop.parent?.statements, at=list?.indexOf(loop);
        if(!(at>0)) return null;
        const call=(x,name,count=0)=>kindOf(x)==="CallExpression" &&
            spell(x.expression)===name && x.arguments.length===count && !localFunctions.has(name);
        const first=list[at-1].expression;
        if(!call(first,"IntLoopBegin",2) || !call(list[at+1]?.expression,"IntLoopEnd") ||
           !call(loop.incrementor,"IntLoopStep") ||
           kindOf(loop.condition)!=="PrefixUnaryExpression" ||
           !spell(loop.condition).startsWith("!") || !call(loop.condition.operand,"IntLoopDone")) return null;
        const number=x=>x && /^(0|[1-9][0-9]{0,5})$/.test(spell(x)) ? Number(spell(x)) : -1;
        const [start,end]=first.arguments.map(number);
        if(start<0 || end<start || end-start>=256) return null;
        let cond=test.expression;
        while(kindOf(cond)==="ParenthesizedExpression") cond=cond.expression;
        const cursor=x=>call(x,"IntLoopCurrent") || call(x,"IntLoopCurrentDeprecated");
        if(kindOf(cond)!=="BinaryExpression" || spell(cond.operatorToken)!=="==" ||
           !cursor(cond.left) || number(cond.right)<start || number(cond.right)>end) return null;
        const base=assignment.left.expression;
        if(kindOf(assignment.left)!=="ElementAccessExpression") return null;
        for(const arm of [test.thenStatement,test.elseStatement]) {
            const pair=arm?.statements;
            if(pair?.length!==2 || pair.some(s=>kindOf(s)!=="ExpressionStatement")) return null;
            const hook=pair[0].expression, bind=pair[1].expression;
            if(!call(hook,"DialogControlHookupStandard",2) ||
               !/^c_triggerControlType\w+$/.test(spell(hook.arguments[0])) ||
               kindOf(bind)!=="BinaryExpression" || spell(bind.operatorToken)!=="=" ||
               kindOf(bind.left)!=="ElementAccessExpression" || spell(bind.left.expression)!==spell(base) ||
               !(cursor(bind.left.argumentExpression) || number(bind.left.argumentExpression)>=0) ||
               !call(bind.right,"DialogControlLastCreated")) return null;
        }
        const rows=[];
        for(let i=start;i<=end;i++) {
            if((i===number(cond.right))!==(branch===test.thenStatement)) continue;
            const parts=[branch.statements[0].expression.arguments[1]];
            let path="";
            while(parts.length) {
                const x=parts.pop();
                if(kindOf(x)==="ParenthesizedExpression") parts.push(x.expression);
                else if(kindOf(x)==="BinaryExpression" && spell(x.operatorToken)==="+")
                    parts.push(x.right,x.left);
                else if(kindOf(x)==="StringLiteral" && /^"[a-zA-Z0-9_/$.:@ -]*"$/.test(spell(x)))
                    path+=spell(x).slice(1,-1);
                else if(call(x,"IntToString",1) && cursor(x.arguments[0])) path+=String(i);
                else return null;
            }
            if(!path) return null;
            const index=assignment.left.argumentExpression;
            rows.push([[cursor(index)?String(i):spell(index)],'"'+path+'"']);
        }
        return rows.length ? rows : null;
    }
    function stockOrigin(list,at) {
        for(let i=at-1;i>=0;i--) {
            const x=list[i]?.expression;
            if(kindOf(x)==="BinaryExpression" && spell(x.operatorToken)==="=" &&
               /^(\w+)(\[\w+\])?$/.test(spell(x.left)) &&
               spell(x.right)==="DialogControlLastCreated()") continue;
            if(kindOf(x)==="CallExpression" && spell(x.expression)==="libNtve_gf_SetDialogItemHotkey" &&
               x.arguments.length===3 && spell(x.arguments[0])==="DialogControlLastCreated()" &&
               !localFunctions.has(spell(x.expression))) {
                const terms=[...x.arguments];
                while(terms.length) {
                    const arg=terms.pop();
                    if(kindOf(arg)==="CallExpression" &&
                       (localFunctions.has(spell(arg.expression)) ||
                        !["DialogControlLastCreated","UnitGetOwner","PlayerGroupSingle"].includes(spell(arg.expression)))) return null;
                    sdk_utils.forEachChild(arg,c=>{terms.push(c);});
                }
                continue;
            }
            return x;
        }
        return null;
    }
    const hooked = new Map(), escaped = new Set(), positioned = new Set();
    const wholeValues = new Set();
    const sharedUI=new Map(), unsafeUI=new Set(), sharedLoops=new Map(), shadowedUI=new Set();
    // Require one group enumeration with exactly one assignment in the
    // body. Only a final constant per-seat visibility write is allowed.
    function sharedWriter(ref,assign) {
        const last=assign.right;
        const native=(node,name,count)=>kindOf(node)==="CallExpression" &&
            spell(node.expression)===name && !localFunctions.has(name) && node.arguments.length===count;
        const kind=native(last,"DialogControlLastCreated",0)?"Control":
                   native(last,"DialogLastCreated",0)?"Dialog":null;
        if(!kind || kindOf(ref.argumentExpression)!=="Identifier") return null;
        const body=assign.parent?.parent, loop=body?.parent;
        if(kindOf(loop)!=="WhileStatement" || kindOf(loop.expression)!=="TrueKeyword" ||
           ![3,4].includes(body.statements?.length) || body.statements[2]!==assign.parent ||
           kindOf(assign.parent)!=="ExpressionStatement") return null;
        const list=loop.parent?.statements, at=list?.indexOf(loop);
        if(!(at>=2)) return null;
        const cursor=spell(ref.argumentExpression);
        const lhs=(s)=>kindOf(s)==="ExpressionStatement" && kindOf(s.expression)==="BinaryExpression" &&
            spell(s.expression.operatorToken)==="=" && kindOf(s.expression.left)==="Identifier" && spell(s.expression.left);
        const group=lhs(list[at-2]);
        if(!group || group===cursor || !native(list[at-2].expression.right,"PlayerGroupAll",0) ||
           lhs(list[at-1])!==cursor || spell(list[at-1].expression.right)!=="-1" ||
           lhs(body.statements[0])!==cursor) return null;
        const next=body.statements[0].expression.right;
        if(!native(next,"PlayerGroupNextPlayer",2) || spell(next.arguments[0])!==group ||
           spell(next.arguments[1])!==cursor) return null;
        const stop=body.statements[1], test=stop.expression;
        if(kindOf(stop)!=="IfStatement" || stop.elseStatement || stop.thenStatement?.statements?.length!==1 ||
           kindOf(stop.thenStatement.statements[0])!=="BreakStatement" ||
           kindOf(test)!=="BinaryExpression" || spell(test.left)!==cursor ||
           spell(test.operatorToken)!=="<" || spell(test.right)!=="0") return null;
        let visible=null;
        if(body.statements.length===4) {
            const tail=body.statements[3], setter=tail.expression;
            if(kind!=="Dialog" || kindOf(tail)!=="ExpressionStatement" ||
               !native(setter,"DialogSetVisible",3) || !native(setter.arguments[0],"DialogLastCreated",0) ||
               !native(setter.arguments[1],"PlayerGroupSingle",1) ||
               spell(setter.arguments[1].arguments[0])!==cursor ||
               !["TrueKeyword","FalseKeyword"].includes(kindOf(setter.arguments[2]))) return null;
            visible=spell(setter.arguments[2]);
        }
        sharedLoops.set(loop,[spell(ref.expression),kind,visible]);
        return [kind,assign.line+1];
    }
    function inspectShared(n,id) {
        const ref=n.parent;
        if(kindOf(ref)==="VariableDeclaration" && ref.parent===file && ref.name===n && !ref.initializer) return;
        if(kindOf(ref)!=="ElementAccessExpression" || ref.expression!==n) {
            unsafeUI.add(id); return;
        }
        const use=ref.parent, tag=kindOf(use);
        if(tag==="BinaryExpression") {
            const op=spell(use.operatorToken);
            if(op==="==" || op==="!=") return;
            if(op==="=" && use.left===ref) {
                if(["c_invalidDialogControlId","c_invalidDialogId"].includes(spell(use.right))) return;
                const origin=sharedWriter(ref,use);
                if(origin && !sharedUI.has(id)) { sharedUI.set(id,origin); return; }
            }
        }
        if(tag==="CallExpression" && !localFunctions.has(spell(use.expression)) && use.arguments[0]===ref &&
           umsUIArities.get(spell(use.expression))===use.arguments.length &&
           /^(Dialog(Control)?(Set|Is|Get)|DialogControlSelectItem$|libNtve_gf_(Set|Get|Show|Enable)DialogItem)/.test(spell(use.expression))) return;
        unsafeUI.add(id);
    }
    const singleUI=new Map(), unsafeSingle=new Set(), globalInts=new Set(), captionGlobals=new Set();
    function singleAssignment(n,id) {
        const use=n.parent, kind=kindOf(use);
        if(kind==="VariableDeclaration" && use.parent===file && use.name===n && !use.initializer && spell(use.type)==="int") {
            globalInts.add(id);
            return;
        }
        if(kind==="BinaryExpression") {
            const op=spell(use.operatorToken);
            if(["==","!="].includes(op)) return;
            if(op==="=" && use.left===n && kindOf(use.parent)==="ExpressionStatement") {
                if(["c_invalidDialogId","c_invalidDialogControlId"].includes(spell(use.right))) return;
                if(kindOf(use.right)==="CallExpression" && !use.right.arguments.length &&
                    ["DialogLastCreated","DialogControlLastCreated"].includes(spell(use.right.expression)) &&
                    !singleUI.has(id)) {
                    singleUI.set(id,use.parent);
                    return;
                }
            }
        }
        if(kind==="CallExpression" && !localFunctions.has(spell(use.expression)) && use.arguments[0]===n &&
           umsUIArities.get(spell(use.expression))===use.arguments.length &&
           /^(Dialog(Control)?(Set|Is|Get)|libNtve_gf_(Set|Get)DialogItem)/.test(spell(use.expression))) return;
        unsafeSingle.add(id);
    }
    const groupLoops=text.includes("PlayerGroupNextPlayer") && text.includes("LastCreated");
    const pending = [[file,-1,-1]];
    while (pending.length) {
        let [n,parent,owner] = pending.pop();
        const kind = sdk_utils.getKindName(n.kind);
        // Resolve only direct file constants. A local or parameter with the
        // same name makes this conservative proof inapplicable.
        if (groupLoops && n.name && kindOf(n.name)==="Identifier" &&
            ["VariableDeclaration","ParameterDeclaration","FunctionDeclaration"].includes(kind) &&
            (kind!=="FunctionDeclaration" || n.body)) shadowedUI.add(spell(n.name));
        if (groupLoops && kind==="VariableDeclaration" && n.parent===file &&
            spell(n.type)==="text") captionGlobals.add(spell(n.name));
        if (hasIdentities && n.name && kindOf(n.name)==="Identifier") {
            const key=spell(n.name);
            if (kind==="VariableDeclaration" && n.parent===file &&
                    n.modifiers?.some(m=>kindOf(m)==="ConstKeyword") && !identityConstants.has(key)) {
                const value=unwrapIdentity(n.initializer);
                if (kindOf(n.type)==="IntKeyword" && kindOf(value)==="NumericLiteral")
                    identityConstants.set(key,["DoodadFromId",spell(value)]);
                else if (kindOf(n.type)==="StringKeyword" && kindOf(value)==="StringLiteral")
                    identityConstants.set(key,["BankLoad",spell(value)]);
                else shadowedKeys.add(key);
            } else shadowedKeys.add(key);
        }
        // A callback literal or a function value can escape a converted call site.
        if (kind === "StringLiteral" && /^"gf_\w+"$/.test(spell(n)))
            helperRefs.push(spell(n).slice(1,-1));
        if (kind === 'Identifier') {
            let id = spell(n);
            if(groupLoops && id.startsWith("gv_")) {
                inspectShared(n,id);
                singleAssignment(n,id);
            }
            if (id.startsWith("gf_") &&
                    !(kindOf(n.parent)==="FunctionDeclaration" && n.parent.name===n) &&
                    !(kindOf(n.parent)==="CallExpression" && n.parent.expression===n))
                helperRefs.push(id);
            uses.set(id, (uses.get(id) || 0) + 1);
            // An unmentioned field may still be assigned by copying the parent
            // record or by passing the parent by reference. Track every escape,
            // including nested and indexed parent expressions.
            if ((id.startsWith("gv_") || id.startsWith("lv_")) &&
                !(n.parent?.name === n && !n.parent.initializer &&
                  ["VariableDeclaration","PropertyDeclaration"].includes(kindOf(n.parent)))) {
                let value = n;
                if (kindOf(n.parent)==="PropertyAccessExpression" && n.parent.name===n)
                    value=n.parent;
                while (kindOf(value.parent)==="ElementAccessExpression" && value.parent.expression===value)
                    value=value.parent;
                if (kindOf(value.parent)!=="PropertyAccessExpression" || value.parent.expression!==value)
                    wholeValues.add(id);
            }
            // Stock layout handles are safe only if no assignment, alias,
            // direct destroy or opaque argument can change their lifetime.
            if (id.startsWith("gv_") || /^lib\w+_gv_/.test(id)) {
                let ref = n;
                while(kindOf(ref.parent)==="PropertyAccessExpression" && ref.parent.expression===ref) {
                    const member=spell(ref.parent.name);
                    if(!/^lv_\w+$/.test(member)) break;
                    ref=ref.parent;
                    id+="."+member;
                }
                const indices = [];
                while (kindOf(ref.parent)==="ElementAccessExpression" && ref.parent.expression===ref) {
                    ref = ref.parent;
                    indices.push(spell(ref.argumentExpression));
                }
                const p = ref.parent;
                const tag = kindOf(p);
                if (tag === "BinaryExpression" && p.left === ref && kindOf(p.operatorToken)==="EqualsToken") {
                    if (spell(p.right)==="c_invalidDialogControlId") continue;
                    const siblings = p.parent?.parent?.statements;
                    const at = siblings ? siblings.indexOf(p.parent) : -1;
                    const direct=kindOf(p.right)==="CallExpression" && spell(p.right.expression)==="DialogControlHookupStandard";
                    const prev = direct ? p.right : (at > 0 ? stockOrigin(siblings,at) : null);
                    if (!localFunctions.has("DialogControlHookupStandard") &&
                            (direct || (kindOf(p.right)==="CallExpression" && spell(p.right.expression)==="DialogControlLastCreated" &&
                            p.right.arguments.length===0 && !localFunctions.has("DialogControlLastCreated")))
                            && kindOf(prev)==="CallExpression" && spell(prev.expression)==="DialogControlHookupStandard"
                            && prev.arguments.length===2) {
                        let [type,layout]=prev.arguments.map(spell);
                        const recipes=hooked.get(id) || [];
                        const dynamic=indices.length===1 && /^[a-zA-Z_]\w*$/.test(indices[0]);
                        const expanded=indices.length===1 && !direct ? loopStock(p) : null;
                        if(expanded) {
                            for(const [keys,path] of expanded) {
                                if(recipes.some(([old])=>old.length!==1 || old[0]==="*" || old[0]===keys[0]))
                                    escaped.add(id);
                                recipes.push([keys,type,path]);
                            }
                            hooked.set(id,recipes);
                        } else {
                            if(dynamic) {
                                layout=indexedLayout(prev.arguments[1],indices[0]);
                                indices[0]="*";
                            }
                            if (!/^c_triggerControlType\w+$/.test(type) || !layout ||
                                    (!dynamic && (!/^"[a-zA-Z0-9_/$.:@ -]+"$/.test(layout) ||
                                                  !indices.every(x=>/^(0|[1-9][0-9]*)$/.test(x)))) ||
                                    recipes.some(([keys])=>dynamic || keys.includes("*") || keys.length!==indices.length || keys.join()===indices.join())) {
                                escaped.add(id);
                            } else {
                                recipes.push([indices,type,layout]);
                                hooked.set(id,recipes);
                            }
                        }
                    } else escaped.add(id);
                } else if (!(tag==="VariableDeclaration" && p.name === n && !p.initializer)
                        && !(tag==="BinaryExpression" && ["==","!="].includes(spell(p.operatorToken)))
                        && !(tag==="CallExpression" && stockUse(p,ref))) escaped.add(id);
                else if (tag==="CallExpression" && p.arguments[0]===ref &&
                         ["DialogControlSetPosition","DialogControlSetPositionRelative","DialogControlSetFullDialog"].includes(spell(p.expression))) positioned.add(id);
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
        // A manifest may only admit literal arguments from direct calls.
        // Include file-level initializers, which have no function owner.
        if (kind === "CallExpression" && kindOf(n.expression)==="Identifier") {
            const fn=spell(n.expression);
            if ((fn==="BankLoad" && n.arguments.length===2) ||
                    (fn==="DoodadFromId" && n.arguments.length===1)) {
                const key=unwrapIdentity(n.arguments[0]);
                if (kindOf(key)==="Identifier") keyUses.push([owner,fn,spell(key)]);
                if (kindOf(key)===(fn==="BankLoad" ? "StringLiteral" : "NumericLiteral")) {
                    identityLiterals.push([owner,fn,spell(key)]);
                }
            }
        }
        if (kind === 'CallExpression' && n.expression && owner >= 0) {
            const called=spell(n.expression);
            calls.push([n.expression.pos, n.end, owner, called, n.arguments.length]);
            if ((called==="RegionFromName" || called==="RegionFromId") && n.arguments.length===1) {
                let arg=n.arguments[0];
                while (kindOf(arg)==="ParenthesizedExpression") arg=arg.expression;
                const literal=spell(arg);
                if ((called==="RegionFromName" && kindOf(arg)==="StringLiteral" && !literal.includes("\\")) ||
                    (called==="RegionFromId" && kindOf(arg)==="NumericLiteral" && /^\d{1,10}$/.test(literal))) {
                    regionLookups.push([owner,n.line+1,called,literal]);
                }
            }
            if (called==="DialogCreate" && kindOf(n.parent)==="ExpressionStatement") {
                if (!dialogFactories.has(owner)) dialogFactories.set(owner,[]);
                dialogFactories.get(owner).push(n);
            }
            if (called==="DialogLastCreated" && dialogFactories.has(owner) &&
                kindOf(n.parent)==="CallExpression" && n.parent.arguments[0]===n &&
                /^(DialogControlCreate|DialogSet|libNtve_gf_CreateDialogItem)/.test(spell(n.parent.expression))) {
                const earlier=dialogFactories.get(owner);
                const ancestors=new Set();
                for(let a=n.parent;a && a!==file;a=a.parent) ancestors.add(a);
                const inScope=earlier.some(c=>ancestors.has(c.parent.parent) && c.parent.parent.statements);
                if(!inScope) {
                    const last=earlier[earlier.length-1];
                    for(let a=last.parent.parent;a && !ancestors.has(a);a=a.parent) {
                        if(["IfStatement","WhileStatement","ForStatement","SwitchStatement"].includes(kindOf(a))) {
                            conditionalLast.push([functions[owner][2],last.line+1,n.line+1,spell(n.parent.expression)]);
                            break;
                        }
                    }
                }
            }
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
    const stockHooks = [...hooked.keys()].filter(h=>{
        const parts=h.split(".");
        return !parts.some((_,i)=>escaped.has(parts.slice(0,i+1).join(".")));
    });
    for (const [owner,fn,name] of keyUses) {
        const value=identityConstants.get(name);
        if (!shadowedKeys.has(name) && value && value[0]===fn)
            identityLiterals.push([owner,fn,value[1]]);
    }
    const closedLazy = [];
    if (lazy.length && !errors.length) {
        const bodies=new Set(functions.map(row=>row[2]));
        if (!bodies.has("TriggerCreate") && !bodies.has("TriggerExecute") && !bodies.has("TriggerGetCurrent")) {
            const escaped=umsEscapingCallbacks(file,kindOf,spell,bodies);
            for (const [cb,h] of lazy)
                if (bodies.has(cb) && !escaped.has(cb)) closedLazy.push([cb,h]);
        }
    }
    const result = {functions, calls, nodes, triggers, helperRefs, errors, includes, lazy, closedLazy, preambles, intConstants, identityLiterals, stockHooks, conditionalLast, regionLookups,
        positionedLayouts: stockHooks.filter(id=>positioned.has(id)),
        sharedFactories:["PlayerGroupAll","PlayerGroupNextPlayer","DialogLastCreated","DialogControlLastCreated"]
            .some(name=>shadowedUI.has(name)) ? [] : umsSharedFactories(sharedLoops,unsafeUI,shadowedUI,kindOf,spell,
                new Map([...singleUI].filter(([id])=>globalInts.has(id) && !unsafeSingle.has(id))
                    .map(([id,node])=>[node,id])),captionGlobals),
        sharedUI:[...sharedUI].filter(([id])=>!unsafeUI.has(id)),
        stockRecipes: stockHooks.map(id=>[id,hooked.get(id)])};
    if (!errors.length) {
        result.unreferenced = file.statements.filter(n=>kindOf(n)==="VariableDeclaration"
            && !n.initializer && uses.get(spell(n.name))===1).map(n=>spell(n.name));
        result.unusedMembers = file.statements.filter(n=>kindOf(n)==="StructDeclaration")
            .flatMap(n=>n.members.filter(m=>m.name && !m.initializer && uses.get(spell(m.name))===1)
                .map(m=>spell(m.name)));
        result.wholeRecords = [...wholeValues].filter(id=>id.startsWith("gv_") || id.startsWith("lv_"));
        result.state = umsState(file,text);
        if (text.includes("RegionFromId") || text.includes("RegionFromName"))
            result.placedOrigins=umsPlacedRegionOrigins(file,text);
        if (text.includes("RegionRect") || text.includes("RegionCircle")) {
            result.privateShapes=umsGlobalShapes(file,text);
            result.startupRegions=umsStartupRegions(file,text);
        }
        if (text.includes("gv_") || text.includes("Dialog")) result.widgets = umsWidgets(file,text,lazy);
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
    const errors=[...file.parseDiagnostics,...file.additionalSyntacticDiagnostics]
        .map(d => String(d.messageText ?? d));
    if (errors.length) return JSON.stringify(errors);
    const tag=n=>sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    for(const fn of file.statements) {
        if(tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        const needsValue=spell(fn.type)!=="void";
        const pending=[fn.body];
        while (pending.length) {
            const node=pending.pop();
            if(tag(node)==="ReturnStatement") {
                if (Boolean(node.expression)!==needsValue) {
                    const reason=needsValue ? "missing return value" : "value returned by void function";
                    errors.push(spell(fn.name)+" line "+(node.line+1)+": "+reason);
                    return JSON.stringify(errors);
                }
                continue;
            }
            sdk_utils.forEachChild(node,child=>{pending.push(child);});
        }
    }
    return JSON.stringify(errors);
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
    if (loop <= factory+1 || !["DialogControlDestroy","UMSL47_DialogControlDestroy"].includes(call(block[loop+1]))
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


// Recover an invocation-private dialog group. Only the constructor subtree
// is replayable. In particular reward, ledger and sound calls are excluded.
function umsDialogGroup(source) {
    const file = new sdk_parser.Parser().parseFile("dialogs.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const block=file.statements[0]?.body?.statements;
    if (!block) return null;
    const kind=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const call=n=>kind(n?.expression)==="CallExpression" ? spell(n.expression.expression) : "";
    const locals=new Map(block.filter(n=>kind(n)==="VariableDeclaration").map(n=>[spell(n.name),spell(n.type)]));
    const start=block.findIndex(n=>call(n)==="DialogCreate");
    const stop=block.findIndex(n=>call(n)==="Wait");
    if (start<0 || stop<=start || call(block[stop+1])!=="libNtve_gf_SetDialogItemBlendMode"
        || call(block[stop+2])!=="Wait" || kind(block[stop+4])!=="ForStatement") return null;
    const dialogs=[], controls=new Set(), inputs=new Set(), temps=new Set();
    let owner=null, pending=false, created=false;
    const pureCalls=new Set(["Color","ColorWithAlpha","StringToText","StringExternal","IntToText",
                             "PlayerGroupSingle","PlayerRace"]);
    function pure(n) {
        switch(kind(n)) {
        case "NumericLiteral": case "StringLiteral": case "TrueKeyword": case "FalseKeyword": return true;
        case "ParenthesizedExpression":return pure(n.expression);
        case "BinaryExpression":
            return ["+","-","*","/","==","!="].includes(spell(n.operatorToken)) && pure(n.left) && pure(n.right);
        case "Identifier":{
            const id=spell(n);
            if (temps.has(id)) return true;
            if (!locals.has(id)) return id.startsWith("c_");
            if (!["int","fixed","text","string","bool"].includes(locals.get(id))) return false;
            inputs.add(id);
            return true;
        }
        case "CallExpression": return pureCalls.has(spell(n.expression)) && n.arguments.every(pure);
        }
        return false;
    }
    const lastD=v=>["DialogLastCreated()","UMSL47_DialogLastCreated()"].includes(v);
    const lastC=v=>["DialogControlLastCreated()","UMSL47_DialogControlLastCreated()"].includes(v);
    function visual(n) {
        if (kind(n)==="Block") return n.statements.every(visual);
        if (kind(n)==="IfStatement") return pure(n.expression) && visual(n.thenStatement)
            && !!n.elseStatement && visual(n.elseStatement);
        const op=call(n), args=n.expression?.arguments;
        if (["libNtve_gf_CreateDialogItemLabel","libNtve_gf_CreateDialogItemImage"].includes(op)) {
            created=true;
            return (dialogs.includes(spell(args[0])) || lastD(spell(args[0]))) && args.slice(1).every(pure);
        }
        if (["libNtve_gf_SetDialogItemBlendMode","libNtve_gf_SetDialogItemColor","libNtve_gf_SetDialogItemStyle"].includes(op))
            return (controls.has(spell(args[0])) || (created && lastC(spell(args[0])))) && args.slice(1).every(pure);
        return false;
    }
    for (const n of block.slice(start,stop)) {
        const op=call(n), expr=n.expression, args=expr?.arguments;
        if (op==="DialogCreate") {
            if (pending || !args.every(pure)) return null;
            pending=true;
        } else if (kind(expr)==="BinaryExpression" && spell(expr.operatorToken)==="=") {
            const id=spell(expr.left), rhs=spell(expr.right);
            if (kind(expr.left)==="Identifier" && locals.get(id)==="string" && !inputs.has(id)
                && kind(expr.right)==="CallExpression" && spell(expr.right.expression)==="PlayerRace" && pure(expr.right)){
                temps.add(id);
                continue;
            }
            if (kind(expr.left)!=="PropertyAccessExpression" || kind(expr.left.expression)!=="Identifier") return null;
            const key=spell(expr.left.expression);
            if (!locals.has(key) || (owner && owner!==key) || dialogs.includes(id) || controls.has(id)) return null;
            owner=key;
            if (pending && lastD(rhs)) {dialogs.push(id); pending=false;}
            else if (created && lastC(rhs)) {controls.add(id); created=false;}
            else return null;
        } else if (["DialogSetImageVisible","DialogSetPositionRelative","DialogSetVisible"].includes(op)) {
            if (!dialogs.includes(spell(args[0])) && !lastD(spell(args[0]))) return null;
            if (!args.slice(1).every((a,i)=>op==="DialogSetPositionRelative" && i===1 ? dialogs.includes(spell(a)) : pure(a))) return null;
        } else if (!visual(n)) return null;
    }
    if (!dialogs.length || pending || !visual(block[stop+1])) return null;
    const fade=block[stop+4].statement?.statements;
    if (!fade || fade.length!==dialogs.length+1 || call(fade.at(-1))!=="Wait") return null;
    const alpha=spell(fade[0].expression.arguments[1]);
    if (locals.get(alpha)!=="fixed" || inputs.has(alpha)) return null;
    for (let j=0;j<dialogs.length;j++) {
        const destroy=block[stop+5+j];
        if (call(fade[j])!=="DialogSetTransparency" || spell(fade[j].expression.arguments[0])!==dialogs[j]
            || spell(fade[j].expression.arguments[1])!==alpha || !["DialogDestroy","UMSL47_DialogDestroy"].includes(call(destroy))
            || spell(destroy.expression.arguments[0])!==dialogs[j]) return null;
    }
    function mentions(n,id) {
        if (!n) return false;
        if (kind(n)==="Identifier") return spell(n)===id;
        let found=false;
        sdk_utils.forEachChild(n,c=>{ if (mentions(c,id)) found=true; });
        return found;
    }
    for (const n of block.slice(0,start)) {
        if (kind(n)==="VariableDeclaration" && !n.initializer) continue;
        if (!mentions(n,owner)) continue;
        const e=n.expression;
        if (kind(e)!=="BinaryExpression" || spell(e.operatorToken)!=="=" ||
            kind(e.left)!=="PropertyAccessExpression" || spell(e.left.expression)!==owner ||
            !["c_invalidDialogId","c_invalidDialogControlId"].includes(spell(e.right))) return null;
    }
    const init=block[stop+3].expression;
    if (kind(init)!=="BinaryExpression" || spell(init.operatorToken)!=="=" ||
        spell(init.left)!==alpha || kind(init.right)!=="NumericLiteral") return null;
    if (block.slice(stop+5+dialogs.length).some(n=>mentions(n,owner))) return null;
    const loop=block[stop+4];
    if ([loop.initializer,loop.condition,loop.incrementor].some(n=>
        mentions(n,owner) || [...inputs].some(id=>mentions(n,id)))) return null;
    if ([block[stop],block[stop+2],fade.at(-1)].some(n=>n.expression.arguments.some(
        a=>kind(a)!=="NumericLiteral" && spell(a)!=="c_timeGame" && spell(a)!=="c_timeReal"))) return null;
    if (created) return null;
    return JSON.stringify({owner,dialogs,inputs:[...inputs].map(id=>[locals.get(id),id]),
        recipe:block.slice(start,stop).map(spell),blend:spell(block[stop+1]),fade:fade.slice(0,-1).map(spell)});
}


// A unit's main actor is borrowed. Never put it in the transient actor
// destructor list. Prove a matching local unit binding at every definition.
function umsBorrowedActors(source) {
    const file = new sdk_parser.Parser().parseFile("visual.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const block=file.statements[0]?.body;
    if (!block) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const locals=new Map(block.statements.filter(n=>tag(n)==="VariableDeclaration").map(n=>[spell(n.name),spell(n.type)]));
    const plans=new Map(), rejected=new Set(), assignments=new Map();
    const line=n=>source.slice(0,n.pos).split("\n").length;
    const literal=n=>["NumericLiteral","StringLiteral"].includes(tag(n))
        || (tag(n)==="CallExpression" && ["Color","ColorWithAlpha","libNtve_gf_SetHeight",
            "libNtve_gf_SetOpacity","libNtve_gf_SetScale","libNtve_gf_SetTintColor"].includes(spell(n.expression))
            && n.arguments.every(literal));
    function visit(n) {
        if (tag(n)!=="Identifier") {sdk_utils.forEachChild(n,c=>{visit(c);}); return;}
        const name=spell(n), p=n.parent;
        if (tag(p)==="VariableDeclaration" && p.name===n) return;
        const write=tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=";
        if (locals.get(name)==="unit" && write) {
            if (!assignments.has(name)) assignments.set(name,[]);
            assignments.get(name).push(line(p));
        }
        if (locals.get(name)!=="actor") return;
        if (!plans.has(name)) plans.set(name,{name,unit:null,origins:[],messages:[]});
        const item=plans.get(name);
        if (write && tag(p.right)==="CallExpression" && spell(p.right.expression)==="libNtve_gf_MainActorofUnit"
                && p.right.arguments.length===1 && spell(p.right.arguments[0])==="UnitLastCreated()") {
            if (tag(p.parent)!=="ExpressionStatement" || tag(p.parent.parent)!=="Block") {
                rejected.add(name);
                return;
            }
            const stmts=p.parent.parent.statements;
            const prev=stmts?.[stmts.indexOf(p.parent)-1]?.expression;
            if (tag(prev)==="BinaryExpression" && spell(prev.operatorToken)==="=" && spell(prev.right)==="UnitLastCreated()"
                && locals.get(spell(prev.left))==="unit" && (!item.unit || item.unit===spell(prev.left))) {
                item.unit=spell(prev.left);
                item.origins.push([line(prev),line(p)]);
                return;
            }
            if (!item.unit && tag(prev)==="CallExpression" &&
                /^libNtve_gf_CreateUnits(?:WithDefaultFacing)?$/.test(spell(prev.expression))) {
                item.synthetic=true;
                item.origins.push([line(prev),line(p)]);
                return;
            }
        }
        if (tag(p)==="CallExpression" && spell(p.expression)==="ActorSend" && p.arguments[0]===n
            && tag(p.parent)==="ExpressionStatement" && tag(p.parent.parent)==="Block"
            && p.arguments.length===2 && literal(p.arguments[1]) &&
            (tag(p.arguments[1])!=="StringLiteral" || /^"(AnimPlay|SetTintColor|SetScale|SetOpacity|SetHeight) /.test(spell(p.arguments[1])))) {
            item.messages.push([line(p),spell(p.parent)]);
            return;
        }
        if (tag(p)==="CallExpression" && spell(p.expression)==="ActorSend" && p.arguments[0]===n
            && tag(p.parent)==="ExpressionStatement" && tag(p.parent.parent)==="Block" && p.arguments.length===2
            && tag(p.arguments[1])==="CallExpression" &&
            /^libNtve_gf_Set(?:Scale|Height|Opacity|TintColor)$/.test(spell(p.arguments[1].expression))) {
            // Save the realized message, including computed values, without
            // evaluating the expression again during replay.
            item.messages.push([line(p),spell(p.parent),spell(p.arguments[1])]);
            return;
        }
        rejected.add(name);
    }
    visit(block);
    return JSON.stringify([...plans.values()].filter(item=>!rejected.has(item.name) &&
        (item.synthetic ? !item.unit : item.unit && assignments.get(item.unit)?.length===item.origins.length) &&
        item.messages.length && item.messages.length<=30));
}


// Prove that the only observable use of an async actor argument is delayed
// cleanup of a freshly created model. Do not adopt arbitrary borrowed actors.
function umsDelayedCleanup(source) {
    const file=new sdk_parser.Parser().parseFile("effects.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const funcs=new Map(),refs=new Map();
    function visit(n) {
        if (tag(n)==="FunctionDeclaration" && n.body) funcs.set(spell(n.name),n);
        if (tag(n)==="Identifier") {
            const id=spell(n);
            if (!refs.has(id)) refs.set(id,[]);
            refs.get(id).push(n);
        }
        sdk_utils.forEachChild(n,c=>{visit(c);});
    }
    visit(file);
    const results=[];
    function proof(fn) {
        const [decl,delay,drop,ret,...rest]=fn.body.statements;
        if (rest.length || tag(decl)!=="VariableDeclaration" || spell(decl.type)!=="actor" ||
            tag(decl.initializer)!=="Identifier" || call(delay?.expression)!=="Wait" ||
            tag(delay.expression.arguments[0])!=="NumericLiteral" || call(drop?.expression)!=="ActorSend" ||
            spell(drop.expression.arguments[0])!==spell(decl.name) || spell(drop.expression.arguments[1])!=='"Destroy Immediate"' ||
            tag(ret)!=="ReturnStatement" || spell(ret.expression)!=="true") return;
        const id=spell(decl.initializer), uses=refs.get(id);
        if (uses.length!==3 || !uses.some(n=>tag(n.parent)==="VariableDeclaration" && n.parent.name===n && n.parent.parent===file)) return;
        const store=uses.find(n=>tag(n.parent)==="BinaryExpression" && n.parent.left===n && spell(n.parent.operatorToken)==="=");
        const wrapper=store?.parent.parent.parent.parent;
        if (tag(wrapper)!=="FunctionDeclaration" || wrapper.parameters.length!==1 ||
            spell(wrapper.parameters[0].name)!==spell(store.parent.right) ||
            !spell(wrapper.body).includes('"'+spell(fn.name)+'"') || !spell(fn.name).endsWith("_TriggerFunc")) return;
        const origins=[];
        for (const ref of refs.get(spell(wrapper.name))) {
            if (tag(ref.parent)==="FunctionDeclaration" && ref.parent.name===ref) continue;
            const inv=ref.parent, stmt=inv.parent;
            if (call(inv)!==spell(wrapper.name) || inv.arguments.length!==1 ||
                call(inv.arguments[0])!=="libNtve_gf_ActorLastCreated" || tag(stmt)!=="ExpressionStatement") return;
            const list=stmt.parent.statements;
            const prev=list?.[list.indexOf(stmt)-1]?.expression;
            if (call(prev)!=="libNtve_gf_CreateModelAtPoint") return;
            origins.push(prev.expression.pos);
        }
        if (origins.length) results.push([id,origins,decl.initializer.pos]);
    }
    for (const fn of funcs.values()) proof(fn);
    return JSON.stringify(results);
}


// Only a directly observed dialog with an unambiguous literal constructor
// can own a resumed transient image. Never call an author helper on restore.
function umsImageParent(text, id, key) {
    let claimed=false;
    const file=new sdk_parser.Parser().parseFile("parent.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const literal=n=>["NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))
        || (tag(n)==="Identifier" && /^c_anchor\w+$/.test(spell(n)))
        || (tag(n)==="PrefixUnaryExpression" && tag(n.operand)==="NumericLiteral");
    let recipe=null, safe=true;
    function visit(n) {
        if (tag(n)==="Identifier" && spell(n)===id) {
            const p=n.parent;
            if (tag(p)==="VariableDeclaration" && (p.parent!==file || p.initializer)) safe=false;
            if (tag(p)==="ParameterDeclaration") safe=false;
            if (tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=" &&
                spell(p.right)!=="c_invalidDialogId") {
                let getter=p.right;
                if (call(getter)==="UMSL47_Claim") {
                    const args=getter.arguments;
                    if (args.length!==3 || spell(args[0])!==JSON.stringify(key) || spell(args[1])!=="false") {
                        safe=false;return;
                    }
                    claimed=true;
                    getter=args[2];
                }
                if (call(getter)!=="UMSL47_DialogLastCreated" || getter.arguments.length) {safe=false;return;}
                const statements=p.parent.parent.statements;
                if (!statements) {safe=false;return;}
                const i=statements.indexOf(p.parent), ctor=statements[i-1]?.expression;
                if (call(ctor)!=="DialogCreate" || !ctor.arguments.every(literal)) {safe=false;return;}
                const body=[spell(statements[i-1]),spell(p.parent)];
                for (const stmt of statements.slice(i+1,i+3)) {
                    const op=call(stmt.expression);
                    if (!["DialogSetImageVisible","DialogSetVisible"].includes(op)) break;
                    const args=stmt.expression.arguments;
                    if (spell(args[0])!=="DialogLastCreated()" || !args.slice(1).every(a=>literal(a) || spell(a)==="PlayerGroupAll()")) {
                        safe=false;return;
                    }
                    body.push(spell(stmt));
                }
                if (recipe && recipe.join("")!==body.join("")) safe=false;
                recipe=body;
            }
        }
        sdk_utils.forEachChild(n,c=>{visit(c);});
    }
    visit(file);
    return safe && recipe ? JSON.stringify([recipe,claimed]) : null;
}


// Verify the entire asynchronous wrapper in dependency source. A match by
// helper name or signature alone would permit replay of arbitrary rewards.
function umsLifetimeHelpers(source) {
    const file=new sdk_parser.Parser().parseFile("lifetime.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const funcs=new Map(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body)
        .map(n=>[spell(n.name),n]));
    const out=[];
    for (const [name,n] of funcs) {
        if (n.parameters.length!==2 || n.parameters.map(a=>spell(a.type)).join()!=="actor,fixed") continue;
        const [a,b,cond,fire,...rest]=n.body.statements;
        if (rest.length || call(fire?.expression)!=="TriggerExecute" || tag(cond)!=="IfStatement" ||
            cond.elseStatement || cond.thenStatement?.statements?.length!==1) continue;
        const args=fire.expression.arguments.map(spell);
        if (args.length!==3 || args[1]!=="false" || args[2]!=="false") continue;
        const create=cond.thenStatement.statements[0].expression;
        if (tag(create)!=="BinaryExpression" || spell(create.left)!==args[0] || spell(create.operatorToken)!=="=" ||
            call(create.right)!=="TriggerCreate" || tag(create.right.arguments[0])!=="StringLiteral") continue;
        const cb=funcs.get(spell(create.right.arguments[0]).slice(1,-1));
        if (!cb || cb.body.statements.length!==5) continue;
        let test=cond.expression;
        while (tag(test)==="ParenthesizedExpression") test=test.expression;
        if (tag(test)!=="BinaryExpression" || spell(test.left)!==args[0] || spell(test.right)!=="null" ||
            spell(test.operatorToken)!=="==") continue;
        const [actor,duration,wait,kill,ret]=cb.body.statements;
        const linked=(s,d,i)=>tag(s.expression)==="BinaryExpression" && spell(s.expression.operatorToken)==="=" &&
            tag(s.expression.left)==="Identifier" && spell(s.expression.right)===spell(n.parameters[i].name) &&
            tag(d)==="VariableDeclaration" && d.initializer && spell(d.initializer)===spell(s.expression.left);
        if (linked(a,actor,0) && linked(b,duration,1) && call(wait.expression)==="Wait" &&
            wait.expression.arguments.map(spell).join()===spell(duration.name)+",c_timeGame" &&
            call(kill.expression)==="libNtve_gf_KillModel" && kill.expression.arguments.map(spell).join()===spell(actor.name) &&
            tag(ret)==="ReturnStatement" && spell(ret.expression)==="true") out.push(name);
    }
    return JSON.stringify(out);
}

function umsTimedModels(source, allowed) {
    const file=new sdk_parser.Parser().parseFile("timed-factories.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const delays=new Set(JSON.parse(allowed)), results=[];
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body || spell(fn.type)!=="actor") continue;
        const list=fn.body.statements;
        const [factory,assign,send,expire,ret]=list.slice(-5);
        if (list.length!==7 || call(factory?.expression)!=="libNtve_gf_CreateModelWithPointFacing" ||
            call(send.expression)!=="ActorSend" || !delays.has(call(expire.expression)) ||
            tag(ret)!=="ReturnStatement" || spell(ret.expression)!=="libNtve_gf_ActorLastCreated()") continue;
        const [local,init]=list;
        if (tag(local)!=="VariableDeclaration" || spell(local.type)!=="string" || local.initializer) continue;
        const variable=spell(local.name);
        const simple=n=>tag(n.expression)==="BinaryExpression" && spell(n.expression.left)===variable &&
            spell(n.expression.operatorToken)==="=";
        if (!simple(init) || spell(init.expression.right)!=='""' || !simple(assign)) continue;
        const params=fn.parameters.map(n=>spell(n.name));
        const types=fn.parameters.map(n=>spell(n.type));
        const last="libNtve_gf_ActorLastCreated()";
        if (!types.every(t=>["point","fixed","int","string"].includes(t)) ||
            spell(send.expression.arguments[0])!==last || spell(expire.expression.arguments[0])!==last) continue;
        const lifetime=params.indexOf(spell(expire.expression.arguments[1]));
        if (lifetime<0 || types[lifetime]!=="fixed") continue;
        let msg=send.expression.arguments[1];
        while (tag(msg)==="ParenthesizedExpression") msg=msg.expression;
        if (spell(msg)!==variable) continue;
        function pure(n) {
            switch(tag(n)) {
                case "NumericLiteral":case "StringLiteral":return true;
                case "Identifier":return (params.includes(spell(n)) && spell(n)!==params[lifetime]) || spell(n)==="c_fixedPrecisionAny";
                case "ParenthesizedExpression":return pure(n.expression);
                case "BinaryExpression":return spell(n.operatorToken)==="+" && pure(n.left) && pure(n.right);
                case "CallExpression":return ["FixedToString","libNtve_gf_PointFromPositionAndAngle",
                    "libNtve_gf_PointWithZOffset"].includes(call(n)) && n.arguments.every(pure);
            }
            return false;
        }
        if (factory.expression.arguments.every(pure) && pure(assign.expression.right) &&
            spell(assign.expression.right).includes('"SetScale ')) results.push([spell(fn.name),types,lifetime]);
    }
    return JSON.stringify(results);
}


// Forward declarations are valid. Check only names defined in this unit,
// not natives or symbols owned by includes.
function umsBindingOrder(text) {
    const file=new sdk_parser.Parser().parseFile("generated.galaxy", text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const declarations=[], first=new Map(), calls=new Map();
    for (const n of file.statements) {
        const kind=tag(n);
        if (!["FunctionDeclaration","VariableDeclaration"].includes(kind)) continue;
        const id=spell(n.name);
        if (/^ums\w*47/i.test(id)) declarations.push([id,n.pos,n.line+1,kind==="FunctionDeclaration"]);
    }
    const pending=[file];
    while (pending.length) {
        const n=pending.pop();
        if (tag(n)!=="Identifier") {
            sdk_utils.forEachChild(n,c=>{pending.push(c);});
            continue;
        }
        const id=spell(n);
        if (!/^ums\w*47/i.test(id)) continue;
        if (tag(n.parent)==="PropertyAccessExpression" && n.parent.name===n) continue;
        if (!first.has(id) || n.pos<first.get(id)[1]) first.set(id,[id,n.pos,n.line+1]);
        if (tag(n.parent)==="CallExpression" && n.parent.expression===n &&
            (!calls.has(id) || n.pos<calls.get(id)[1])) calls.set(id,[id,n.pos,n.line+1]);
    }
    return JSON.stringify([declarations,[...first.values()],[...calls.values()]]);
}

// A repaint callback shares no stack with the original call site.
function umsReplayOperand(text) {
    const source="void probe(){ probe("+text+"); }";
    const file=new sdk_parser.Parser().parseFile("replay.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length ||
       file.statements.length!==1 || file.statements[0].body.statements.length!==1) return false;
    const tag=n=>sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const root=file.statements[0].body.statements[0].expression;
    if(!root || tag(root)!=="CallExpression" || spell(root.expression)!=="probe") return false;
    const pending=[...root.arguments];
    while(pending.length) {
        const node=pending.pop();
        switch(tag(node)) {
            case "Identifier":
                if(!/^(?:libNtve_)?c_[a-zA-Z0-9_]+$/.test(spell(node))) return false;
                break;
            case "CallExpression":
                if(tag(node.expression)!=="Identifier") return false;
                pending.push(...node.arguments);
                break;
            case "ParenthesizedExpression": pending.push(node.expression); break;
            case "BinaryExpression":
                if(!["|","&","+","-","*","/"].includes(spell(node.operatorToken))) return false;
                pending.push(node.left,node.right); break;
            case "PrefixUnaryExpression": pending.push(node.operand); break;
            case "StringLiteral": case "NumericLiteral": case "TrueKeyword":
            case "FalseKeyword": case "NullKeyword": break;
            default: return false;
        }
    }
    return true;
}

// Instrumentation of generated workers needs syntax positions only. Do not
// recompute dispatch targets, liveness and state inventories for this pass.
function umsCallSites(text, names, excludeLocal=false) {
    const file = umsAnalysisFile("calls.galaxy", text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "null";
    const wanted = new Set(JSON.parse(names)), sites = [], stack = [file];
    if (excludeLocal) {
        for (const n of file.statements) {
            if (n.name && sdk_utils.getKindName(n.kind)==="FunctionDeclaration" && n.body)
                wanted.delete(text.slice(n.name.pos,n.name.end).trim());
        }
    }
    while (stack.length) {
        const node = stack.pop();
        if (sdk_utils.getKindName(node.kind) === "CallExpression" &&
            sdk_utils.getKindName(node.expression.kind) === "Identifier") {
            const id = node.expression, name = text.slice(id.pos,id.end).trim();
            if (wanted.has(name)) sites.push([id.pos,id.end,name]);
        }
        sdk_utils.forEachChild(node, child => {stack.push(child);});
    }
    return JSON.stringify(sites);
}


// Directly moved editor regions have no field to discover via declarations.
// One dynamic target widens the snapshot to every valid ID in this map.
function umsMovedRegions(text) {
    const file=umsAnalysisFile("regions.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "null";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const local=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body)
        .map(n=>spell(n.name)));
    const moved=new Set(), stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (tag(node)!=="CallExpression") continue;
        const name=spell(node.expression);
        if (!["RegionSetCenter","RegionSetOffset","RegionAttachToUnit"].includes(name) || local.has(name)) continue;
        const target=node.arguments[0];
        if (tag(target)!=="CallExpression" || spell(target.expression)!=="RegionFromId" ||
            local.has("RegionFromId") || target.arguments.length!==1 ||
            tag(target.arguments[0])!=="NumericLiteral") return "null";
        const id=spell(target.arguments[0]);
        if (!/^(0|[1-9][0-9]*)$/.test(id)) return "null";
        moved.add(Number(id));
    }
    return JSON.stringify([...moved]);
}

// Give fixed local array cells separate names in a private liveness copy.
// A dynamic subscript or array escape disables splitting for the whole root.
function umsUnitCells(actions, fields) {
    const prefix="bool UMSCellProbe(){", text=prefix+actions+"\n}";
    const file=umsAnalysisFile("cells.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length ||
       file.statements.length!==1 || !file.statements[0].body) return "null";
    const tag=x=>x && sdk_utils.getKindName(x.kind);
    const spell=x=>text.slice(x.pos,x.end).trim();
    const cells=new Map(JSON.parse(fields)), roots=new Set(), unsafe=new Set(), edits=[];
    for(const key of cells.keys()) roots.add(key.split("[")[0]);
    const stack=[file.statements[0].body];
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,x=>{ stack.push(x); });
        if(tag(node)!=="Identifier") continue;
        const root=spell(node);
        if(!roots.has(root)) continue;
        let ref=node, key=root;
        while(tag(ref.parent)==="ElementAccessExpression" && ref.parent.expression===ref) {
            ref=ref.parent;
            let index=ref.argumentExpression;
            while(tag(index)==="ParenthesizedExpression") index=index.expression;
            if(tag(index)!=="NumericLiteral" || !/^(0|[1-9][0-9]*)$/.test(spell(index))) {
                unsafe.add(root); break;
            }
            key+="["+spell(index)+"]";
        }
        if(!cells.has(key) || /[\r\n]/.test(text.slice(node.pos,ref.end))) unsafe.add(root);
        else edits.push([node.pos,ref.end,root,cells.get(key)]);
    }
    const parts=[], used=new Set();
    let offset=prefix.length;
    for(const [start,end,root,name] of edits.sort((a,b)=>a[0]-b[0])) {
        if(unsafe.has(root)) continue;
        if(start<offset) return "null";
        parts.push(text.slice(offset,start),name);
        used.add(root);
        offset=end;
    }
    if(!used.size) return "null";
    parts.push(text.slice(offset,prefix.length+actions.length));
    return JSON.stringify([parts.join(""),[...used]]);
}

// Worker images must bind the immediately preceding creation in the same
// statement list. Never insert an ownership stamp across a conditional arm.
function umsWorkerImages(text) {
    const file=umsAnalysisFile("worker-images.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "null";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" ? spell(n.expression) : "";
    const sites=[], writes=[], drops=[], hidden=[], stack=[file];
    const unwrap=n=>{
        while (tag(n)==="ParenthesizedExpression") n=n.expression;
        return n;
    };
    const number=n=>tag(n)==="NumericLiteral" ||
        (tag(n)==="PrefixUnaryExpression" && spell(n.operator)==="-" && tag(n.operand)==="NumericLiteral");
    function literal(n) {
        if (number(n) || ["TrueKeyword","FalseKeyword","StringLiteral"].includes(tag(n))) return true;
        if (tag(n)==="Identifier") return spell(n).startsWith("c_");
        if (call(n)==="Color") return n.arguments.length===3 && n.arguments.every(number);
        return call(n)==="StringToText" && n.arguments.length===1 && spell(n.arguments[0])==='""';
    }
    function write(lhs,value) {
        lhs=unwrap(lhs);
        if (tag(lhs)!=="Identifier" || !spell(lhs).startsWith("gv_")) return;
        value=unwrap(value);
        let source="?";
        if (tag(value)==="Identifier") source=spell(value);
        if (call(value) && !value.arguments.length) source=call(value)+"()";
        writes.push([spell(lhs),source]);
    }
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        const kind=tag(node);
        if (kind==="BinaryExpression" && node.operatorToken.kind>=sdk_types.SyntaxKind.EqualsToken &&
                node.operatorToken.kind<=sdk_types.SyntaxKind.CaretEqualsToken)
            write(node.left,tag(node.operatorToken)==="EqualsToken" ? node.right : null);
        if ((kind==="PrefixUnaryExpression" || kind==="PostfixUnaryExpression") &&
                ["++","--"].includes(spell(node.operator))) write(node.operand,null);
        if (kind==="VariableDeclaration" || kind==="ParameterDeclaration") {
            if (node.parent!==file || !spell(node.name).startsWith("gv_")) hidden.push(spell(node.name));
            if (node.initializer) write(node.name,node.initializer);
        }
        if (kind==="FunctionDeclaration" && node.body) hidden.push(spell(node.name));
        const fn=call(node);
        if (["DialogDestroyAll","DialogControlDestroyAll","UMSX_DialogDestroyAll",
             "UMSL47_DialogDestroyAll","UMSL47_DialogControlDestroyAll"].includes(fn)) return "null";
        if (["DialogDestroy","DialogControlDestroy","UMSL47_DialogDestroy",
             "UMSL47_DialogControlDestroy","UMSX_DialogDestroy","UMSX_DialogControlDestroy"].includes(fn)) {
            const arg=unwrap(node.arguments[0]), stmt=node.parent;
            if (tag(arg)==="Identifier") {
                const direct=node.arguments.length===1 && tag(stmt)==="ExpressionStatement" &&
                    stmt.expression===node && fn.endsWith("ControlDestroy");
                drops.push([spell(arg),direct ? node.expression.pos : -1,stmt.end]);
            }
        }
        if (tag(node)!=="Block") continue;
        const list=node.statements;
        for (let i=1;i<list.length;i++) {
            const prev=list[i-1], stmt=list[i];
            if (tag(prev)!=="ExpressionStatement" || tag(stmt)!=="ExpressionStatement") continue;
            const ctor=prev.expression, assign=stmt.expression;
            if (!["UMSX_libNtve_gf_CreateDialogItemImage","libNtve_gf_CreateDialogItemImage"].includes(call(ctor))
                || ctor.arguments.length!==12 || tag(assign)!=="BinaryExpression"
                || tag(assign.operatorToken)!=="EqualsToken" || tag(assign.left)!=="Identifier"
                || !["DialogControlLastCreated","UMSL47_DialogControlLastCreated"].includes(call(assign.right))
                || assign.right.arguments.length!==0) continue;
            const [parent,...args]=ctor.arguments;
            if (tag(parent)!=="Identifier" || !args.every(literal) ||
                    tag(args[6])!=="StringLiteral" || spell(args[6]).length<=2) continue;
            sites.push([ctor.expression.pos,ctor.end,stmt.end,spell(assign.left),spell(parent)]);
        }
    }
    return JSON.stringify({sites,writes,drops,hidden});
}
