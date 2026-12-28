function umsParseInput(text) {
    const file = new sdk_parser.Parser().parseFile('input.galaxy', text);
    const host = umsHost();
    if (!file.parseDiagnostics.length && text.includes("const") && text.includes("TriggerCreate")) host.add(file);
    return {file,host};
}

function umsTree(text, full, linked="[]") {
    const {file,host}=umsParseInput(text);
    return JSON.stringify(umsIndex(file,text,full,host,new Map(JSON.parse(linked))));
}

// Linked libraries only change cursor proofs. The earlier startup-anchor
// pass publishes stock slots and parts independently of linked calls.
function umsRelinkWidgets(text,lazy,contracts) {
    const {file}=umsParseInput(text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    return JSON.stringify(umsWidgets(file,text,JSON.parse(lazy),new Map(),new Map(),
                                     new Map(JSON.parse(contracts))));
}

function umsIndex(file,text,full,host,linked=new Map()) {
    const functions = [], calls = [], nodes = [], triggers = [], helperRefs = [];
    const spell = node => text.slice(node.pos, node.end).trim();
    const uses = new Map(), declarations = new Set(), candidates = [];
    const kindOf = node => node && sdk_utils.getKindName(node.kind);
    // A native can consume a handle by value without assigning the field.
    // Reject every other use, including whole-array aliases and ref calls.
    const entryNames=umsStartupSymbols(file,kindOf,spell);
    const emptyHandles=new Map();
    for(const stmt of file.statements) {
        if(kindOf(stmt)!=="VariableDeclaration" || stmt.initializer) continue;
        const type=/^(sound|region)(?:\s*\[[^\]]+\])*$/.exec(spell(stmt.type));
        if(type) emptyHandles.set(spell(stmt.name),[stmt.name,type[1]]);
    }
    function checkEmptyHandle(n,name) {
        const [decl,type]=emptyHandles.get(name);
        if(n===decl) return;
        let value=n;
        while(kindOf(value.parent)==="ElementAccessExpression" && value.parent.expression===value)
            value=value.parent;
        const p=value.parent;
        if(kindOf(p)==="CallExpression" && p.arguments[0]===value && p.arguments.length===2 &&
           spell(p.expression)===(type==="sound"?"SoundStop":"RegionSetCenter")) return;
        emptyHandles.delete(name);
    }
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
    // Handwritten Galaxy records need not use the editor's member prefix.
    // Only add declared scalar int members of a known global record type.
    const intFields=new Map(), stockRecords=new Map();
    for(const node of file.statements) {
        if(kindOf(node)==="StructDeclaration") {
            intFields.set(spell(node.name),new Set(node.members.filter(m=>spell(m.type)==="int").map(m=>spell(m.name))));
        }
    }
    for(const node of file.statements) {
        if(kindOf(node)==="VariableDeclaration" && intFields.has(spell(node.type)))
            stockRecords.set(spell(node.name),intFields.get(spell(node.type)));
    }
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
    const stockWriters=new Map();
    const hooked = new Map(), escaped = new Set(), positioned = new Set();
    const wholeValues = new Set();
    const activeLoops=new Map(), sharedUI=new Map(), unsafeUI=new Set(), sharedLoops=new Map(), shadowedUI=new Set();
    // Every iteration must publish the same handle. Caption expressions
    // are observed at runtime and must never be evaluated during replay.
    function sharedWriter(ref,assign) {
        const last=assign.right;
        const native=(node,name,count)=>kindOf(node)==="CallExpression" &&
            spell(node.expression)===name && !localFunctions.has(name) && node.arguments.length===count;
        const kind=native(last,"DialogControlLastCreated",0)?"Control":
                   native(last,"DialogLastCreated",0)?"Dialog":null;
        if(!kind || kindOf(ref.argumentExpression)!=="Identifier") return null;
        const body=assign.parent?.parent, loop=body?.parent;
        if(kindOf(loop)!=="WhileStatement" || kindOf(loop.expression)!=="TrueKeyword" ||
           ![3,4,5].includes(body.statements?.length) ||
           kindOf(assign.parent)!=="ExpressionStatement") return null;
        const list=loop.parent?.statements, at=list?.indexOf(loop);
        if(!(at>=2)) return null;
        const cursor=spell(ref.argumentExpression);
        const lhs=(s)=>kindOf(s)==="ExpressionStatement" && kindOf(s.expression)==="BinaryExpression" &&
            spell(s.expression.operatorToken)==="=" && kindOf(s.expression.left)==="Identifier" && spell(s.expression.left);
        const group=lhs(list[at-2]);
        const active=group && native(list[at-2].expression.right,"PlayerGroupActive",0);
        if(!group || group===cursor || (!active && !native(list[at-2].expression.right,"PlayerGroupAll",0)) ||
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
        let visible=null, caption=null;
        if(kind==="Control" && body.statements.length>3) {
            caption=umsSeatCaption(body.statements.slice(2),assign,cursor,{kindOf,spell,native},active);
            if(!caption) return null;
        } else if(body.statements[2]!==assign.parent || body.statements.length>4) return null;
        else if(body.statements.length===4) {
            const tail=body.statements[3], setter=tail.expression;
            if(kind!=="Dialog" || kindOf(tail)!=="ExpressionStatement" ||
               !native(setter,"DialogSetVisible",3) || !native(setter.arguments[0],"DialogLastCreated",0) ||
               !native(setter.arguments[1],"PlayerGroupSingle",1) ||
               spell(setter.arguments[1].arguments[0])!==cursor ||
               !["TrueKeyword","FalseKeyword"].includes(kindOf(setter.arguments[2]))) return null;
            visible=spell(setter.arguments[2]);
        }
        if(active) {
            if(caption!==true || kind!=="Control") return null;
            activeLoops.set(loop,spell(ref.expression));
            return ["ActiveCaption",assign.line+1];
        }
        sharedLoops.set(loop,[spell(ref.expression),kind,visible,caption]);
        return [kind,assign.line+1];
    }
    const sharedUses=new Map(), sharedChecks=[], sharedComparisons=[], startupRefs=[];
    function inspectShared(n,id) {
        if(!sharedUses.has(id)) sharedUses.set(id,new Set());
        const effects=sharedUses.get(id);
        const ref=n.parent;
        if(kindOf(ref)==="VariableDeclaration" && ref.parent===file && ref.name===n && !ref.initializer) return;
        if(kindOf(ref)!=="ElementAccessExpression" || ref.expression!==n) {
            unsafeUI.add(id); return;
        }
        const use=ref.parent, tag=kindOf(use);
        if(tag==="BinaryExpression") {
            const op=spell(use.operatorToken);
            if(op==="==" || op==="!=") {
                const other=use.left===ref ? use.right : use.left;
                const event=(node,name)=>kindOf(node)==="CallExpression" &&
                    spell(node.expression)===name && !localFunctions.has(name) && !node.arguments.length;
                let fn=use;
                while(fn && kindOf(fn)!=="FunctionDeclaration") fn=fn.parent;
                if(fn && op==="==" && event(other,"EventDialogControl") && event(ref.argumentExpression,"EventPlayer") &&
                        !localFunctions.has("TriggerCreate") && !localFunctions.has("TriggerAddEventDialogControl")) {
                    sharedChecks.push([id,spell(fn.name)]);
                    effects.add("checkedRoute");
                } else {
                    effects.add("comparison");
                    sharedComparisons.push([id,fn?spell(fn.name):"",spell(other),op,spell(ref.argumentExpression)]);
                }
                return;
            }
            if(op==="=" && use.left===ref) {
                if(["c_invalidDialogControlId","c_invalidDialogId"].includes(spell(use.right))) {
                    let fn=use;
                    while(fn && kindOf(fn)!=="FunctionDeclaration") fn=fn.parent;
                    effects.add(fn && spell(fn.name)===entryNames.globals ? "initialize" : "clear");
                    return;
                }
                const origin=sharedWriter(ref,use);
                if(origin && !sharedUI.has(id)) { sharedUI.set(id,origin); return; }
            }
        }
        if(tag==="CallExpression" && use.arguments[0]===ref) {
            const name=spell(use.expression);
            // UMSX_Control journals fades per seat, even when the map has
            // many aliases for one handle. Keep the write in the effect set.
            const fade=name==="DialogControlFadeTransparency" && use.arguments.length===4;
            const property=umsUIArities.get(name)===use.arguments.length &&
                /^(Dialog(Control)?(Set|Is|Get)|DialogControlSelectItem$|libNtve_gf_(Set|Get|Show|Enable)DialogItem)/.test(name);
            if(!localFunctions.has(name) && (fade || property)) {
                effects.add(name);
                return;
            }
        }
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
    const cursorRefs=[];
    const pending = [[file,-1,-1]];
    while (pending.length) {
        let [n,parent,owner] = pending.pop();
        const kind = sdk_utils.getKindName(n.kind);
        if(groupLoops && kind==="Identifier" &&
           ["DialogLastCreated","DialogControlLastCreated"].includes(spell(n))) cursorRefs.push(n);
        if(groupLoops && kind==="Identifier" && spell(n)===entryNames.globals &&
           kindOf(n.parent)!=="FunctionDeclaration") startupRefs.push(n);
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
            if(emptyHandles.has(id)) checkEmptyHandle(n,id);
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
                    if(!/^lv_\w+$/.test(member) && !stockRecords.get(id)?.has(member)) break;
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
                        if(!stockWriters.has(id)) stockWriters.set(id,[]);
                        stockWriters.get(id).push([prev,p,!!expanded]);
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
                    const listener=n.parent;
                    const trigger=kindOf(listener)==="CallExpression" &&
                        kindOf(listener.expression)==="Identifier" && spell(listener.expression)==="TriggerAddEventUnitRegion" &&
                        listener.arguments[2]===n && kindOf(listener.arguments[0])==="Identifier"
                        ? spell(listener.arguments[0]) : null;
                    regionLookups.push([owner,n.line+1,called,literal,...(trigger?[trigger]:[])]);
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
    const attachedButtons=[];
    const activeCaptions=umsActiveCaptions(activeLoops,unsafeUI,shadowedUI,sharedUses,kindOf,spell);
    const panelSurfaces=stockHooks.length && !errors.length ? umsPanelSurfaces(file,kindOf,spell,localFunctions,stockHooks.map(id=>[id,hooked.get(id)]),entryNames) : [];
    const startupEdges=activeCaptions.length || panelSurfaces.length ? umsStartupEdges(file,kindOf,spell,localFunctions) : [];
    const result = {panelSurfaces,startupEdges,activeCaptions,attachedButtons,functions, calls, nodes, triggers, helperRefs, errors, includes, lazy, closedLazy, preambles, intConstants, identityLiterals, stockHooks, conditionalLast, regionLookups,
        positionedLayouts: stockHooks.filter(id=>positioned.has(id)),
        sharedFactories:["PlayerGroupAll","PlayerGroupNextPlayer","DialogLastCreated","DialogControlLastCreated"]
            .some(name=>shadowedUI.has(name)) ? [] : umsSharedFactories(sharedLoops,unsafeUI,shadowedUI,kindOf,spell,
                new Map([...singleUI].filter(([id])=>globalInts.has(id) && !unsafeSingle.has(id))
                    .map(([id,node])=>[node,id])),captionGlobals,cursorRefs,attachedButtons),
        sharedStartup:startupRefs.length===1 && kindOf(startupRefs[0].parent)==="CallExpression" &&
            startupRefs[0].parent.expression===startupRefs[0] &&
            kindOf(startupRefs[0].parent.parent)==="ExpressionStatement" &&
            kindOf(startupRefs[0].parent.parent.parent.parent)==="FunctionDeclaration" &&
            spell(startupRefs[0].parent.parent.parent.parent.name)===entryNames.entry,
        sharedChecks, sharedComparisons, sharedUses:[...sharedUI.keys()].filter(id=>!unsafeUI.has(id)).map(id=>[id,[...sharedUses.get(id)].sort()]),
        sharedUI:[...sharedUI].filter(([id,row])=>row[0]!=="ActiveCaption" && !unsafeUI.has(id)),
        stockRecipes: stockHooks.map(id=>[id,hooked.get(id)])};
    if (!errors.length) {
        result.emptyHandles = [...emptyHandles].filter(([_,[,type]])=>
            !file.statements.some(s=>s.name && spell(s.name)===(type==="sound"?"SoundStop":"RegionSetCenter")))
            .map(([name,[,type]])=>[name,type]);
        result.unreferenced = file.statements.filter(n=>kindOf(n)==="VariableDeclaration"
            && !n.initializer && uses.get(spell(n.name))===1).map(n=>spell(n.name));
        result.unusedMembers = file.statements.filter(n=>kindOf(n)==="StructDeclaration")
            .flatMap(n=>n.members.filter(m=>m.name && !m.initializer && uses.get(spell(m.name))===1)
                .map(m=>spell(m.name)));
        result.wholeRecords = [...wholeValues].filter(id=>id.startsWith("gv_") || id.startsWith("lv_"));
        result.state = umsState(file,text);
        if(text.includes("null") && (text.includes("region") || text.includes("sound")))
            result.resetOnlyMembers=umsResetOnlyMembers(file,text);
        const placed=text.includes("RegionFromId") || text.includes("RegionFromName");
        const shapes=text.includes("RegionRect") || text.includes("RegionCircle");
        const world=placed || shapes ? umsWorldNodes(file,shapes) : null;
        if (placed) result.placedOrigins=umsPlacedRegionOrigins(file,text,world);
        if (shapes) {
            result.privateShapes=umsGlobalShapes(file,text,world);
            result.startupRegions=umsStartupRegions(file,text,world);
            result.shapeFamilies=umsShapeFamilies(file,text);
            result.shapeArguments=[];
            result.regionArguments=umsRegionArguments(file,text,result.startupRegions,
                result.privateShapes,result.shapeArguments);
        }
        if (text.includes("gv_") || text.includes("Dialog")) result.widgets = umsWidgets(file,text,lazy,new Map(result.stockRecipes),stockWriters,linked);
    }
    if (full && !errors.length) {
        result.flow = umsFlow(file);
        result.semantic = umsCheck(file, host);
    }
    return result;
}
