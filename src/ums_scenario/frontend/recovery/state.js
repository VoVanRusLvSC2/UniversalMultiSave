// Gather typed declaration and allocation facts from the same parsed project.
// No map functions are evaluated. Never infer ownership from a field's label.
function umsState(file, text) {
    const tag = n => n && sdk_utils.getKindName(n.kind);
    const spell = n => text.slice(n.pos,n.end).trim();
    const globals = [], aliases = [], records = [], locals = Object.create(null);
    function declaration(n) {
        let t = n.type;
        const dims = [];
        while (tag(t)==="ArrayType") {
            dims.unshift(spell(t.size));
            t = t.elementType;
        }
        return [spell(n.name),spell(t),dims,n.line+1];
    }
    for (const n of file.statements) {
        switch (tag(n)) {
            case "TypedefDeclaration": aliases.push(declaration(n)); break;
            case "StructDeclaration": records.push([spell(n.name),n.members.map(declaration)]); break;
            case "VariableDeclaration":
                if (!n.modifiers?.some(m=>tag(m)==="ConstKeyword")) globals.push(declaration(n));
                break;
            case "FunctionDeclaration":
                for (const v of [...n.parameters,...(n.body?.statements || [])]) {
                    if (tag(v)!=="ParameterDeclaration" && tag(v)!=="VariableDeclaration") continue;
                    const [,type]=declaration(v);
                    locals[type]=(locals[type] || 0)+1;
                }
        }
    }
    const literalHandles = umsLiteralHandles(file,text,globals);
    return {globals,aliases,records,locals,literalHandles,dispatch:umsDispatch(file,text,globals),unitHandles:umsUnitHandles(file,text,globals)};
}

// Limit this additional traversal to projects that actually destroy UI.
// Resolve the dialog parameter of a control created by an author helper.
// This is an ownership proof for LastCreated, never permission to replay the
// helper. Every path executes the same first constructor. The remaining
// operations must preserve its result, including both arms of conditionals.
function umsControlConstructors(declarations, tag, spell, call, sdkUI, hidden, placements) {
    const ready=new Map();
    const pure=new Map([["PlayerGroupAll",0],["FixedToInt",1],["IntToFixed",1],
        ["DialogControlLastCreated",0],["DialogLastCreated",0]]);
    function safe(node) {
        if (!node) return true;
        switch (tag(node)) {
            case "Block": return node.statements.every(safe);
            case "IfStatement": return safe(node.expression) && safe(node.thenStatement) && safe(node.elseStatement);
            case "ExpressionStatement": return tag(node.expression)==="CallExpression" && safe(node.expression);
            case "ParenthesizedExpression": return safe(node.expression);
            case "BinaryExpression":
                return ["==","!=",">","<",">=","<=","&&","||","+","-","*"].includes(spell(node.operatorToken))
                    && safe(node.left) && safe(node.right);
            case "CallExpression": {
                const name=call(node);
                if (hidden.has(name) || declarations.has(name)) return false;
                if (pure.get(name)===node.arguments.length) return node.arguments.every(safe);
                if (!sdkUI(node) || !/^(?:DialogControlSet|libNtve_gf_SetDialogItem)/.test(name) ||
                    call(node.arguments[0])!=="DialogControlLastCreated") return false;
                return node.arguments.every(safe);
            }
            case "Identifier": case "TrueKeyword": case "FalseKeyword":
            case "NumericLiteral": case "StringLiteral": return true;
            default: return false;
        }
    }
    // Only inspect validated, single-creation helpers. A later placement
    // invalidates this diagnostic, including relative positioning.
    function inspectPlacement(fn,rest,name) {
        const [base,branch,...tail]=rest;
        const position=s=>tag(s)==="ExpressionStatement" && call(s.expression)==="DialogControlSetPosition"
            && call(s.expression.arguments[1])==="PlayerGroupAll" ? s.expression.arguments : null;
        const initial=position(base);
        if (!initial || !initial.slice(3).every(n=>tag(n)==="NumericLiteral") ||
            tag(branch)!=="IfStatement" || tag(branch.thenStatement)!=="Block" ||
            branch.thenStatement.statements.length || tag(branch.elseStatement)!=="Block" ||
            branch.elseStatement.statements.length!==1 ||
            tail.some(s=>!["DialogControlSetSize","libNtve_gf_SetDialogItemImageType2"].includes(call(s.expression)))) return;
        const alternate=position(branch.elseStatement.statements[0]);
        if (!alternate) return;
        const params=new Set(fn.parameters.map(p=>spell(p.name)));
        const offset=n=>call(n)==="FixedToInt" ? n.arguments[0] : n;
        if (!alternate.slice(3).some(n=>params.has(spell(offset(n))))) return;
        placements.push([name,branch.pos,spell(initial[3]),spell(initial[4])]);
    }
    function unwrap(expr) {
        while (tag(expr)==="ParenthesizedExpression") expr=expr.expression;
        return expr;
    }
    // A wrapper may copy a parameter into one or more local integer slots.
    // Track only single definitions in the straight-line constructor prefix.
    function prefix(fn) {
        const origins=new Map(), pending=new Set();
        for (const [i,param] of fn.parameters.entries()) {
            const key=spell(param.name);
            if (origins.has(key)) return null;
            origins.set(key,spell(param.type)==="int" ? i : -1);
        }
        const body=fn.body.statements;
        for (let i=0;i<body.length;i++) {
            const stmt=body[i], expr=stmt.expression;
            let name,value;
            if (tag(stmt)==="VariableDeclaration" && spell(stmt.type)==="int") {
                name=spell(stmt.name);
                if (origins.has(name) || pending.has(name)) return null;
                if (!stmt.initializer) { pending.add(name); continue; }
                value=stmt.initializer;
            } else if (tag(stmt)==="ExpressionStatement" && tag(expr)==="BinaryExpression" &&
                       tag(expr.operatorToken)==="EqualsToken" && tag(expr.left)==="Identifier") {
                name=spell(expr.left);
                if (!pending.delete(name)) return null;
                value=expr.right;
            } else if (tag(stmt)==="ExpressionStatement" && tag(expr)==="CallExpression") {
                return {expr,origins,rest:body.slice(i+1)};
            } else return null;
            const source=unwrap(value);
            if (tag(source)!=="Identifier" || !(origins.get(spell(source))>=0)) return null;
            origins.set(name,origins.get(spell(source)));
        }
        return null;
    }
    // Resolve the chain bottom-up without a call-depth cutoff. A provisional
    // negative entry breaks cycles and remains negative on invalid prefixes.
    function slot(name) {
        const chain=[];
        let cursor=name;
        while (!ready.has(cursor)) {
            const fn=declarations.get(cursor);
            if (!fn || hidden.has(cursor) || umsUIArities.has(cursor) || spell(fn.type)!=="void") return -1;
            ready.set(cursor,-1);
            const step=prefix(fn);
            if (!step || !step.expr.arguments.every(safe) || !step.rest.every(safe)) return -1;
            const target=call(step.expr);
            chain.push({...step,name:cursor,target});
            if (target==="DialogControlCreate") {
                if (!sdkUI(step.expr)) return -1;
                break;
            }
            if (declarations.get(target)?.parameters.length!==step.expr.arguments.length) return -1;
            cursor=target;
        }
        while (chain.length) {
            const step=chain.pop(), direct=step.target==="DialogControlCreate";
            const id=direct ? 0 : ready.get(step.target);
            if (!(id>=0)) return -1;
            const arg=unwrap(step.expr.arguments[id]);
            if (tag(arg)!=="Identifier") return -1;
            const index=step.origins.get(spell(arg));
            if (!(index>=0)) return -1;
            if (direct) inspectPlacement(declarations.get(step.name),step.rest,step.name);
            ready.set(step.name,index);
        }
        return ready.get(name);
    }
    return expr=>{
        const name=call(expr), id=slot(name);
        if (id<0 || expr.arguments.length!==declarations.get(name).parameters.length) return null;
        return {arg:unwrap(expr.arguments[id]),slot:id+1};
    };
}

function umsWidgets(file,text,lazy=[]) {
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const path=n=>{
        if (tag(n)==="Identifier") return spell(n);
        if (tag(n)==="ElementAccessExpression") return path(n.expression)+"[]";
        if (tag(n)==="PropertyAccessExpression") return path(n.expression)+"."+spell(n.name);
        return "?";
    };
    const late=[], made=[], escaped=new Set(), destroyed=new Set(), shadows=new Set();
    const constructors=[], directWidgets=[];
    const uiCreators=new Set(["DialogCreate","DialogControlCreate","DialogControlCreateFromTemplate",
        "DialogControlCreateInPanel","DialogControlCreateInPanelFromTemplate"]);
    const placements=[], helperControls=[], unprovenGetters=[], literalSlots=[], widgetRetirements=[], widgetOwners=[], registrations=[], invalidWrites=new Set(), sentinels=[], written=new Set();
    const writers = new Map(), referenced = new Set(), strings = new Map(), otherEscapes = new Set();
    let dynamicCallback = false;
    function containingFunction(node) {
        while (node && tag(node)!=="FunctionDeclaration") node=node.parent;
        return node?.name ? spell(node.name) : "";
    }
    // Visibility-only helpers borrow an ID. Check the actual body, so a
    // similarly named function that stores an alias cannot evade the proof.
    const visibilityOnly=new Set();
    function borrowedVisibility(fn) {
        if(spell(fn.type)!=="void" || fn.parameters.length!==1 ||
                spell(fn.parameters[0].type)!=="int" || fn.body.statements.length!==1)
            return false;
        const id=spell(fn.parameters[0].name), guard=fn.body.statements[0];
        if(tag(guard)!=="IfStatement" || guard.elseStatement || guard.thenStatement.statements?.length!==1)
            return false;
        const cond=guard.expression, stmt=guard.thenStatement.statements[0];
        if(tag(cond)!=="BinaryExpression" || spell(cond.left)!==id || spell(cond.operatorToken)!==">" ||
            spell(cond.right)!=="0" || tag(stmt)!=="ExpressionStatement") return false;
        const setter=stmt.expression;
        if(!["DialogControlSetVisible","DialogSetVisible"].includes(call(setter)) ||
            defs.has(call(setter)) || setter.arguments.length!==3) return false;
        const [target,group,value]=setter.arguments;
        return spell(target)===id && call(group)==="PlayerGroupAll" && group.arguments.length===0 &&
            !defs.has("PlayerGroupAll") && ["TrueKeyword","FalseKeyword"].includes(tag(value));
    }
    // A user helper may compute a player group between creation and binding.
    // Prove transitively that no nested callee creates UI, yields or dispatches.
    // One symbol index for all widget proofs. Ambiguous bodies keep their
    // names reserved but cannot serve as evidence for a safe call.
    const privateCallbacks=new Map(lazy.map(([callback,handle])=>[handle,callback]));
    const defs=new Map(), hiddenCalls=new Set();
    const scan=[file];
    while (scan.length) {
        const node=scan.pop();
        sdk_utils.forEachChild(node,c=>{scan.push(c);});
        if (["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(node)) && node.name)
            hiddenCalls.add(spell(node.name));
        if (tag(node)!=="FunctionDeclaration" || !node.body) continue;
        const name=spell(node.name);
        defs.set(name,defs.has(name)?null:node);
    }
    const visibilityShadow=["DialogSetVisible","DialogControlSetVisible","PlayerGroupAll"]
        .some(name=>hiddenCalls.has(name));
    if (!visibilityShadow) {
        for (const [name,fn] of defs)
            if (fn && !hiddenCalls.has(name) && borrowedVisibility(fn)) visibilityOnly.add(name);
    }
    const borrowedReads=new Set([...umsUIReads].filter(name=>!defs.has(name) && !hiddenCalls.has(name)));
    function sdkUI(node) {
        const name=call(node);
        return !!name && !hiddenCalls.has(name) && !defs.has(name) && umsUIArities.get(name)===node.arguments.length;
    }
    const stable=new Map();
    function preservesLast(name) {
        if (hiddenCalls.has(name)) return false;
        if (stable.has(name)) return stable.get(name);
        if (!defs.has(name)) return /^(PlayerGroup(?:Copy|Add|Remove|All|Single|Empty|HasPlayer)|Dialog(Control)?LastCreated|Color|ColorWithAlpha|StringToText|StringExternal|TextWithColor|IntToText|FixedToText|PlayerName|PlayerGetColorIndex|libNtve_gf_ConvertPlayerColorToColor)$/.test(name);
        stable.set(name,false);
        const fn=defs.get(name);
        if (!fn) return false;
        const stack=[fn.body];
        while (stack.length) {
            const node=stack.pop();
            if (tag(node)==="CallExpression" && !preservesLast(call(node))) return false;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        stable.set(name,true);
        return true;
    }
    // Recognize a private, lazily initialized trigger. No other reader
    // may replace, destroy, subscribe or dispatch the handle. This proof
    // applies only to dialog identity, never to replaying the callback.
    const dispatches=new Map();
    function privateDispatch(name) {
        if (dispatches.has(name)) return dispatches.get(name);
        dispatches.set(name,false);
        const fn=defs.get(name);
        if (!fn || hiddenCalls.has(name) || spell(fn.type)!=="void" ||
            ["TriggerCreate","TriggerExecute"].some(x=>defs.has(x) || hiddenCalls.has(x))) return false;
        // Recovery already verified the adjacent null guard, literal
        // TriggerCreate, dispatch flags and exactly four handle uses.
        const body=fn.body.statements, run=body.at(-1)?.expression;
        if (call(run)!=="TriggerExecute" || tag(run.arguments[0])!=="Identifier") return false;
        const callback=defs.get(privateCallbacks.get(spell(run.arguments[0])));
        if (!callback || spell(callback.type)!=="bool" || callback.parameters.length!==2 ||
            !callback.parameters.every(p=>spell(p.type)==="bool")) return false;
        const stack=[...body.slice(0,-2),callback.body];
        while (stack.length) {
            const node=stack.pop();
            if (tag(node)==="CallExpression" && !preservesLast(call(node)) &&
                !(sdkUI(node) && /^(DialogControlSet|libNtve_gf_SetDialogItem)/.test(call(node)))) return false;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        dispatches.set(name,true);
        return true;
    }
    // Prove dominance across a slot-search loop. The entire loop (including
    // later iterations) must preserve the last dialog, even on untaken paths.
    function keepsDialog(root) {
        const stack=[root];
        while (stack.length) {
            const a=stack.pop();
            const name=call(a);
            const neutral=name && umsDialogNeutral.get(name)===a.arguments.length &&
                !defs.has(name) && !hiddenCalls.has(name);
            if (tag(a)==="CallExpression" && !neutral && !preservesLast(name) && !controlParent(a) && !privateDispatch(name) && (!sdkUI(a) ||
                !/^(?:DialogControlGetOffset[XY]|DialogControlCreate|DialogControlSet[A-Za-z0-9_]+|libNtve_gf_SetDialogItem[A-Za-z0-9_]+|DialogControlFadeTransparency|DialogSetSize|DialogSetVisible|DialogSetImage(?:Visible)?|DialogSetFullscreen|DialogSetTransparency|libNtve_gf_CreateDialogItem(?:Image|Label|Button|CheckBox)|libNtve_gf_SetDialogItem(?:Color|Style))$/.test(call(a)))) return false;
            sdk_utils.forEachChild(a, child=>{stack.push(child);});
        }
        return true;
    }
    const preset=umsWindowConstructors(file,spell,tag,call);
    const controlParent=umsControlConstructors(defs,tag,spell,call,sdkUI,hiddenCalls,placements);
    function enclosingDialog(n) {
        let stmt=n.parent;
        while (tag(stmt?.parent)==="Block") {
            const list=stmt.parent.statements;
            for (let j=list.indexOf(stmt)-1;j>=0;j--) {
                if (call(list[j].expression)==="DialogCreate") return sdkUI(list[j].expression);
                if (!hiddenCalls.has(call(list[j].expression)) && preset.get(list[j].expression)) return true;
                if (!keepsDialog(list[j])) return false;
            }
            stmt=stmt.parent.parent;
            if (!["IfStatement","WhileStatement","ForStatement"].includes(tag(stmt)) || !keepsDialog(stmt)) return false;
        }
        return false;
    }
    // With no default branch the last handle may be stale. Register only
    // on actual creation, never by dereferencing the ambiguous final read.
    // A replay recipe may construct UI only. Never copy a callback body,
    // a computed argument, a variable index permutation or a shared alias.
    const candidates=[];
    const shadowedConstants=new Set();
    function argument(a) {
        const k=tag(a);
        if (["StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(k)) return spell(a);
        if (k==="Identifier" && /^c_(?:anchor(?:TopLeft|Top|TopRight|Left|Center|Right|BottomLeft|Bottom|BottomRight)|triggerImageType(?:None|Normal|Border|HorizontalBorder|EndCap|NineSlice|Circular)|triggerBlendMode(?:Normal|Multiply|Lighten|Darken|Add|Subtract|Alpha))$/.test(spell(a))) return spell(a);
        if (["Color","ColorWithAlpha","StringToText"].includes(call(a)) && !defs.has(call(a))) {
            const args=a.arguments.map(argument);
            if (!args.includes(null)) return call(a)+"("+args.join(",")+")";
        }
        return null;
    }
    function recipe(left,create,child) {
        const fn=call(create);
        if (fn!==(child?"libNtve_gf_CreateDialogItemImage":"DialogCreate") || defs.has(fn)) return;
        if (tag(left)!=="ElementAccessExpression" || tag(left.argumentExpression)!=="Identifier"
            || path(left.expression).includes("[")) return;
        const parent=child ? create.arguments[0] : null;
        if (child && (tag(parent)!=="ElementAccessExpression" ||
            spell(parent.argumentExpression)!==spell(left.argumentExpression))) return;
        const args=create.arguments.slice(child?1:0).map(argument);
        if (args.length!==(child?11:6) || args.includes(null)) return;
        candidates.push([path(left),child?path(parent):"",args,spell(left.argumentExpression),left.parent.parent.end]);
    }
    const factorySites=[];
    function conditionalControls(stmt,id) {
        const sites=[];
        while (tag(stmt)==="IfStatement") {
            const body=stmt.thenStatement?.statements;
            if (body?.length!==1 || !sdkUI(body[0].expression) || !/^libNtve_gf_CreateDialogItem(?:Image|Label|Button|CheckBox)$/.test(call(body[0].expression))) return false;
            sites.push(body[0].end);
            stmt=stmt.elseStatement;
            if (tag(stmt)==="Block" && stmt.statements.length===1) stmt=stmt.statements[0];
        }
        if (stmt || !sites.length) return false;
        factorySites.push(...sites.map(end=>[id,end]));
        return true;
    }
    // Tie a control to its actual dialog constructor. A LastCreated result
    // must not cross a branch, a yield or another unproven call.
    function ownerOf(list,at) {
        // A loop may create many controls under a single outer dialog.
        // Check the whole loop before ascending, including its back edge.
        while (at>=0) {
            for (let i=at-1;i>=0;i--) {
                const stmt=list[i], expr=stmt.expression;
                if ((call(expr)==="DialogCreate" && sdkUI(expr)) ||
                    (expr && !hiddenCalls.has(call(expr)) && preset.get(expr))) return "#"+expr.pos;
                if (!keepsDialog(stmt)) return "?";
            }
            const outer=list[at]?.parent?.parent;
            if (!["IfStatement","WhileStatement","ForStatement"].includes(tag(outer)) ||
                tag(outer.parent)!=="Block" || !keepsDialog(outer)) return "?";
            list=outer.parent.statements;
            at=list.indexOf(outer);
        }
        return "?";
    }
    const unsafeScalar=new Set();
    function observe(n,id,c) {
        const block=n.parent?.parent, list=block?.statements;
        if (tag(block)!=="Block" || !list) return false;
        function literalSlot() {
            if (tag(n.left)==="ElementAccessExpression" && tag(n.left.argumentExpression)==="NumericLiteral" &&
                /^(0|[1-9][0-9]*)$/.test(spell(n.left.argumentExpression)))
                literalSlots.push([id,spell(n.left.argumentExpression),n.right.expression.pos]);
        }
        if (!c && enclosingDialog(n)) {
            literalSlot();
            widgetOwners.push([id,"Dialog",ownerOf(list,list.indexOf(n.parent))]);
            registrations.push([id,"Dialog",n.right.expression.pos]);
            return true;
        }
        if (c && conditionalControls(list[list.indexOf(n.parent)-1],id)) return true;
        // LastCreated remains valid across setters with pure literal/field
        // arguments. Stop at calls that might have created a different widget.
        for (let i=list.indexOf(n.parent)-1;i>=0;i--) {
            const expr=list[i].expression, factory=call(expr);
            // Reading LastCreated into a second variable does not invalidate
            // the first. A computed destination could itself create UI.
            if (tag(expr)==="BinaryExpression" && tag(expr.operatorToken)==="EqualsToken" &&
                tag(expr.left)==="Identifier" && call(expr.right)===(c?"DialogControlLastCreated":"DialogLastCreated") &&
                expr.right.arguments.length===0) continue;
            const origin=c && factory ? controlParent(expr) : null;
            const parentArg=origin?.arg;
            if (!factory || (!parentArg && !sdkUI(expr))) break;
            if (c ? parentArg || /^(DialogControlCreate(?:InPanel)?(?:FromTemplate)?|libNtve_gf_CreateDialogItem(Image|Button|Label|CheckBox))$/.test(factory)
                  : factory==="DialogCreate") {
                const arg=parentArg || expr.arguments[0];
                const parent=!c ? "#"+expr.pos : call(arg)==="DialogLastCreated" ? ownerOf(list,i)
                    : arg ? path(arg) : "?";
                // A literal runtime ID or opaque computation is not a traceable owner.
                if (parentArg) {
                    const inherited=call(parentArg)==="DialogLastCreated" && sdkUI(parentArg);
                    if (!inherited && (!parent || parent.includes("?"))) return false;
                    helperControls.push([id,factory,origin.slot,parent,
                        expr.expression.pos,n.right.expression.pos,containingFunction(n)]);
                    if (!parent || parent.includes("?")) return false;
                }
                widgetOwners.push([id,c?"Control":"Dialog",parent]);
                literalSlot();
                registrations.push([id,c?"Control":"Dialog",n.right.expression.pos]);
                return true;
            }
            if (!/^(Dialog(Control)?(Set|Fade)|libNtve_gf_SetDialogItem)/.test(factory)) break;
            const stack=[...expr.arguments];
            while (stack.length) {
                const a=stack.pop();
                if (tag(a)==="CallExpression" && !preservesLast(call(a))) return false;
                sdk_utils.forEachChild(a, child=>{stack.push(child);});
            }
        }
        return false;
    }
    let all=false;
    const pending=[file];
    while (pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node, c=>{pending.push(c);});
        if (["VariableDeclaration","ParameterDeclaration"].includes(tag(node)) && spell(node.name).startsWith("c_"))
            shadowedConstants.add(spell(node.name));
        if (tag(node)==="Identifier" && !(tag(node.parent)==="FunctionDeclaration" && node.parent.name===node))
            referenced.add(spell(node));
        if (tag(node)==="StringLiteral") {
            const id=spell(node).slice(1,-1);
            if (/^\w+$/.test(id)) strings.set(id,strings.has(id) ? null : node);
        }
        if (tag(node)==="CallExpression" && call(node)==="TriggerCreate" &&
                tag(node.arguments[0])!=="StringLiteral") dynamicCallback=true;
        if (tag(node)==="CallExpression" && uiCreators.has(call(node)) && sdkUI(node)) {
            // Standalone factories already have a LastCreated handoff. Keep
            // their native spelling for the continuation builder. Nested
            // panels still need their ancestor stamp at construction time.
            if (tag(node.parent)!=="ExpressionStatement" || call(node).startsWith("DialogControlCreateInPanel"))
                constructors.push([node.expression.pos,call(node)]);
        }
        if (tag(node)==="CallExpression" && /^Dialog(?:Control)?Destroy(?:All)?$/.test(call(node))) {
            const arg=node.arguments[0];
            widgetRetirements.push([arg ? path(arg) : "*",call(node),node.expression.pos,containingFunction(node)]);
            if (call(node)==="DialogDestroy" && call(arg)==="DialogLastCreated"
                    && node.arguments.length===1 && !arg.arguments.length
                    && tag(node.parent)==="ExpressionStatement" && tag(node.parent.parent)==="Block") {
                late.push(node.expression.pos);
            } else if (call(node).endsWith("All") || !arg || path(arg).includes("?")) all=true;
            else destroyed.add(path(arg));
        }
        if (tag(node)!=="Identifier" || !/^(?:lib\w+_)?gv_/.test(spell(node))) continue;
        let n=node, p=n.parent;
        if (tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        if ((tag(p)==="VariableDeclaration" || tag(p)==="ParameterDeclaration") && p.name===n) {
            if (p.parent!==file) shadows.add(spell(n));
            if (p.initializer && !/^(?:0|c_invalidDialog(?:Control)?Id)$/.test(spell(p.initializer))) {
                unsafeScalar.add(spell(n));
                escaped.add(spell(n));
                otherEscapes.add(spell(n));
            }
            continue;
        }
        while (["ElementAccessExpression","PropertyAccessExpression"].includes(tag(p)) && p.expression===n) {
            n=p;
            p=p.parent;
        }
        const id=path(n);
        if (tag(p)==="BinaryExpression") {
            const op=tag(p.operatorToken);
            if (["EqualsEqualsToken","ExclamationEqualsToken","GreaterThanToken","LessThanToken"].includes(op)) continue;
            if (p.left===n && op==="EqualsToken") {
                if (/^c_invalidDialog(?:Control)?Id$/.test(spell(p.right))) {
                    sentinels.push([id,spell(p.right)==="c_invalidDialogId"?"Dialog":"Control"]);
                    continue;
                }
                written.add(id);
                writers.set(id,writers.has(id) ? null : containingFunction(node));
                if (spell(p.right)==="0") continue;
                const origin=sdkUI(p.right) ? call(p.right) : "";
                const getter=origin==="DialogLastCreated" || origin==="DialogControlLastCreated";
                const registered=getter && observe(p,id,origin==="DialogControlLastCreated");
                // Direct results are already unique. Never consult LastCreated again
                // or evaluate a dynamic parent expression twice.
                if (uiCreators.has(origin)) {
                    const dialog=origin==="DialogCreate";
                    const kind=dialog?"Dialog":"Control";
                    directWidgets.push([id,kind,p.right.expression.pos]);
                    widgetOwners.push([id,kind,dialog?"#"+p.right.pos:path(p.right.arguments[0])]);
                    unsafeScalar.add(id);
                    continue;
                }
                if (!registered) invalidWrites.add(id);
                const stmt=p.parent, seq=stmt.parent?.statements;
                const at=seq?.indexOf(stmt) ?? -1;
                const prev=at>0 ? seq[at-1].expression : null;
                // Keep unproven handoffs separate. A getter after a yield is
                // useful diagnostic evidence but is not a constructor proof.
                if (getter && !registered) {
                    const direct=tag(stmt)==="ExpressionStatement" && stmt.expression===p;
                    const preceding=direct && tag(seq?.[at-1])==="ExpressionStatement" ? call(prev) : "";
                    const before=preceding==="Wait" && at>1 && tag(seq[at-2])==="ExpressionStatement"
                        ? call(seq[at-2].expression) : "";
                    unprovenGetters.push([id,origin==="DialogLastCreated"?"Dialog":"Control",
                        p.right.expression.pos,preceding,before]);
                }
                if (origin==="DialogLastCreated" && call(prev)==="DialogCreate" && sdkUI(prev)) {
                    recipe(p.left,prev,false);
                    made.push([id,"Dialog",""]);continue;
                }
                if (origin==="DialogControlLastCreated" && sdkUI(prev) && prev.arguments.length &&
                        /^(?:DialogControlCreate|libNtve_gf_CreateDialogItem(?:Image|Label|Button|CheckBox))$/.test(call(prev))) {
                    recipe(p.left,prev,true);
                    made.push([id,"Control",path(prev.arguments[0])]);continue;
                }
            }
        }
        if (tag(p)==="CallExpression" && p.arguments[0]===n && call(p)==="PortraitGetTriggerControl") continue;
        if (borrowedReads.has(call(p)) && p.arguments.length===2 && p.arguments[0]===n) continue;
        if (visibilityOnly.has(call(p)) && p.arguments.length===1 && p.arguments[0]===n) continue;
        if (sdkUI(p) && p.arguments[0]===n &&
            /^(?:Dialog(?:Control)?(?:Is|Set|Get|Fade|Show|Hide|ControlCreate|Destroy$)|libNtve_gf_(?:SetDialogItem|GetDialogItem|CreateDialogItem))/.test(call(p))) continue;
        // Non-adjacent LastCreated writes can be valid registrations even
        // though they are not array recipes. Track true aliases separately.
        if (!(tag(p)==="BinaryExpression" && p.left===n &&
                tag(p.operatorToken)==="EqualsToken" &&
                ["DialogLastCreated","DialogControlLastCreated"].includes(call(p.right))))
            unsafeScalar.add(id);
        if (!(tag(p)==="BinaryExpression" && p.left===n &&
                tag(p.operatorToken)==="EqualsToken" && call(p.right)==="DialogLastCreated"))
            otherEscapes.add(id);
        escaped.add(id);
    }
    const vacant=sentinels.filter(([key])=>!written.has(key) && !escaped.has(key) &&
        !shadows.has(key.split(/[.\[]/)[0]) &&
        ![...written,...escaped].some(parent=>key.startsWith(parent+".") || key.startsWith(parent+"[")));
    // A generated asynchronous action can exist in an embedded library
    // without any caller. Only a sole, literal registration inside a private
    // unused wrapper qualifies. Any function value or opaque dispatch defeats it.
    const dormant=[];
    if (!dynamicCallback) for (const [id,type] of sentinels) {
        const cb=writers.get(id), literal=strings.get(cb);
        if (!literal || !/^auto_lib\w+_gf_\w+_TriggerFunc$/.test(cb)
                || referenced.has(cb) || call(literal.parent)!=="TriggerCreate"
                || type!=="Dialog" || !/^lib\w+_gv_\w+$/.test(id) || otherEscapes.has(id) || shadows.has(id)) continue;
        const wrapper=containingFunction(literal);
        if (cb==="auto_"+wrapper+"_TriggerFunc" && !referenced.has(wrapper) && !strings.has(wrapper))
            dormant.push([id,type,wrapper,cb]);
    }
    const recipes=candidates.filter(([key,owner,args])=>!args.some(arg=>shadowedConstants.has(arg)) && writers.get(key) && !escaped.has(key)
        && !shadows.has(key.split(/[.\[]/)[0])
        && ![...written,...escaped].some(parent=>key.startsWith(parent+".") || key.startsWith(parent+"[")));
    return {constructors,directWidgets,placements,helperControls,unprovenGetters,unsafeScalar:[...unsafeScalar,...shadows],recipes,dormant,vacant,literalSlots,widgetRetirements,widgetOwners,registrations,factorySites,invalidWrites:[...invalidWrites,...shadows],made,late,escaped:[...escaped,...shadows],destroyed:[...destroyed],all};
}

// Extract complete statements only. Argument expressions can contain nested
// calls, literals and array indexing. They are evaluated once, in source order.
function umsIdleStatements(text) {
    umsQueryTree=null;
    umsQuerySource=null;
    const file=new sdk_parser.Parser().parseFile("worker.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const pending=[file], calls=[];
    while (pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node, child=>{pending.push(child);});
        if (tag(node)!=="CallExpression") continue;
        const name=spell(node.expression);
        if (!["UnitWaitUntilIdle","UnitGroupWaitUntilIdle","SoundWait"].includes(name)) continue;
        const stmt=node.parent;
        if (tag(stmt)!=="ExpressionStatement" || tag(stmt.parent)!=="Block") return null;
        calls.push([node.line,name,node.arguments.map(spell)]);
    }
    return JSON.stringify(calls);
}

// A visual local can be rebuilt from evaluated constructor arguments only if
// its identity cannot escape to game logic or be assigned by another producer.
function umsModels(text) {
    const file=umsAnalysisFile("models.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const pending=[file], assigned=[], unsafe=new Set(), animations=new Set(), animated=[];
    function postMessages(stmts,start,id) {
        const post=[];
        for(const stmt of stmts.slice(start)) {
            const send=stmt.expression, op=call(send);
            if(!op || !send.arguments.length || spell(send.arguments[0])!==id) break;
            if(op==="ActorSend" && send.arguments.length===2 &&
                (/^"(?:Set[A-Za-z]+|AnimSetTimeScale|HostSiteOpsSet) /.test(spell(send.arguments[1])) ||
                 /^libNtve_gf_Set/.test(call(send.arguments[1])))) {
                post.push([send.line,spell(send.arguments[1]),op]);
            } else if(op==="libNtve_gf_PlayAnimation" && send.arguments.length===5 &&
                send.arguments.slice(1).every(a=>["StringLiteral","NumericLiteral"].includes(tag(a)) ||
                    (tag(a)==="Identifier" && /^c_/.test(spell(a))))) {
                post.push([send.line,send.arguments.slice(1).map(spell).join(","),op]);
                animations.add(send);
            } else break;
        }
        return post;
    }
    function conditionalFactories(stmts,end,ref) {
        if(tag(ref)!=="ElementAccessExpression" ||
           tag(ref.argumentExpression)!=="Identifier") return null;
        const cursor=spell(ref.argumentExpression), variants=[];
        const strip=n=>tag(n)==="ParenthesizedExpression"?strip(n.expression):n;
        let ctor="";
        while(end>0) {
            const stmt=stmts[--end];
            if(tag(stmt)!=="IfStatement" || stmt.elseStatement) break;
            const cond=strip(stmt.expression);
            if(tag(cond)!=="BinaryExpression" || spell(cond.operatorToken)!=="==" ||
               spell(cond.left)!==cursor || !/^\d+$/.test(spell(cond.right))) break;
            const block=stmt.thenStatement.statements;
            if(block.length!==1) return null;
            const act=block[0].expression;
            if(!/^libNtve_gf_Create(Model|Actor)AtPoint$/.test(call(act)) ||
               (ctor && ctor!==call(act)) || act.arguments.length!==2) return null;
            ctor=call(act);
            variants.push([act.line,act.arguments.map(spell),Number(spell(cond.right))]);
        }
        return variants.length>1 ? [ctor,variants] : null;
    }
    while (pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node, c=>{pending.push(c);});
        if(tag(node)!=="Identifier") continue;
        const id=spell(node);
        let ref=node, key=id, constant=true;
        while (tag(ref.parent)==="ElementAccessExpression" && ref.parent.expression===ref) {
            ref=ref.parent;
            const arg=spell(ref.argumentExpression);
            if(!/^\d+$/.test(arg)) constant=false;
            key+="["+arg+"]";
        }
        const p=ref.parent;
        if (tag(p)==="PropertyAccessExpression" && p.name===ref) continue;
        if(tag(p)==="BinaryExpression" && p.left===ref && tag(p.operatorToken)==="EqualsToken") {
            if (spell(p.right)==="null") continue;
            const prev=p.parent?.parent?.statements;
            let i=prev?.indexOf(p.parent) ?? -1;
            const group=call(p.right)==="libNtve_gf_ActorLastCreated" &&
                !constant && conditionalFactories(prev,i,ref);
            if(group) {
                const [ctor,variants]=group;
                assigned.push([key,variants[0][0],ctor,variants[0][1],[],id,p.line,[],variants]);
                continue;
            }
            const messages=[];
            while(i>0) {
                const send=prev[i-1].expression;
                const op=call(send);
                // Audio changes a separate last-played slot. Preserve the call in
                // place, and inspect its arguments for hidden model constructors.
                const audio=/^(?:UMSX_)?SoundPlay(?:AtPoint|OnUnit)?(?:ForPlayer)?$/.test(op);
                if(audio || (tag(send)==="BinaryExpression" && tag(send.left)==="Identifier" &&
                   /^lv_/.test(spell(send.left)) && spell(send.operatorToken)==="=")) {
                    const parts=audio?[...send.arguments]:[send.right];
                    let stable=true;
                    while(parts.length) {
                        const expr=parts.pop();
                        if(tag(expr)==="CallExpression" && !["UnitGetOwner","IntToFixed","FixedToInt",
                            "libNtve_gf_ArithmeticRealClamp","PlayerGroupSingle","SoundLink"].includes(call(expr))) {
                            stable=false; break;
                        }
                        sdk_utils.forEachChild(expr,c=>{parts.push(c);});
                    }
                    if(stable) { --i; continue; }
                }
                if(!["ActorSend","libNtve_gf_MakeModelFaceAngle"].includes(op) || send.arguments.length!==2 ||
                    call(send.arguments[0])!=="libNtve_gf_ActorLastCreated") break;
                const arg=send.arguments[1];
                if (op==="ActorSend" && !/^"(?:Set[A-Za-z]+|AnimSetTimeScale|HostSiteOpsSet) /.test(spell(arg)) &&
                    !/^libNtve_gf_Set/.test(call(arg))) break;
                messages.unshift([send.line,spell(arg),op]);
                --i;
            }
            const ctor=i>0 && prev[i-1].expression;
            if(ref===node && call(p.right)==="libNtve_gf_ActorLastCreated" &&
               call(ctor)==="libNtve_gf_AttachModelToActor" && ctor.arguments.length===3) {
                const parent=ctor.arguments[0], host=parent.arguments?.[0], placed=host?.arguments?.[0];
                if(call(parent)!=="ActorFromDoodad" || parent.arguments.length!==1 ||
                   call(host)!=="DoodadFromId" || host.arguments.length!==1 ||
                   tag(placed)!=="NumericLiteral" || !/^\d+$/.test(spell(placed))) { unsafe.add(id); continue; }
                const after=prev.indexOf(p.parent)+1, branch=prev[after];
                const post=postMessages(prev,after,id);
                if(tag(branch)==="IfStatement") {
                    const colors=[];
                    for(const b of [branch.thenStatement,branch.elseStatement]) {
                        const ops=b?.statements || [];
                        const message=ops[0]?.expression;
                        if(ops.length===1 && call(message)==="ActorSend" && message.arguments.length===2 &&
                           spell(message.arguments[0])===id && /^"SetTeamColor /.test(spell(message.arguments[1])))
                            colors.push([message.line,spell(message.arguments[1])]);
                    }
                    if(colors.length===2) post.push([ctor.line,colors,"team"]);
                }
                assigned.push([key,ctor.line,call(ctor),ctor.arguments.map(spell),messages,id,0,post]);
                continue;
            }
            if (call(p.right)==="libNtve_gf_ActorLastCreated" && ctor &&
                /^libNtve_gf_(Create(Model|Actor)AtPoint|CreateModelWithPointFacing|Attach(Model|Actor)ToUnit)$/.test(call(ctor))) {
                const post=ref===node ? postMessages(prev,prev.indexOf(p.parent)+1,id) : [];
                assigned.push([key,ctor.line,call(ctor),ctor.arguments.map(spell),messages,id,constant?0:p.line,post]);
                continue;
            }
        }
        if (tag(p)==="BinaryExpression" && ["==","!="].includes(spell(p.operatorToken)) &&
            spell(p.left===ref?p.right:p.left)==="null") continue;
        if(call(p)==="libNtve_gf_PlayAnimation" && p.arguments[0]===ref) {
            animated.push([id,p]); continue;
        }
        if (tag(p)==="CallExpression" && p.arguments[0]===ref &&
             /^(ActorSend|libNtve_gf_(KillModel|MakeModelFaceAngle))$/.test(call(p))) continue;
        unsafe.add(id);
    }
    for (const [actor,anim] of animated) if (!animations.has(anim)) unsafe.add(actor);
    return JSON.stringify(assigned.filter(a=>!unsafe.has(a[5])).reverse());
}

// Inspect the GUI prologue independently from actions. Capture the finished
// values, including defaults in partially initialized arrays, in declaration order.
function umsEntryAssignments(text) {
    const file=umsAnalysisFile("entry.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const block=file.statements[0]?.body?.statements;
    if (!block || file.statements.length!==1) return null;
    const decl=new Map(), written=new Set();
    function visit(stmt) {
        if (tag(stmt)==="Block") return stmt.statements.every(visit);
        if (tag(stmt)==="ForStatement") {
            const init=stmt.initializer, inc=stmt.incrementor;
            if (tag(init)!=="BinaryExpression" || tag(inc)!=="BinaryExpression" ||
                tag(init.left)!=="Identifier" || tag(inc.left)!=="Identifier" ||
                spell(init.left)!==spell(inc.left) ||
                decl.get(spell(init.left))?.[0]!=="int") return false;
            written.add(spell(init.left));
            return visit(stmt.statement);
        }
        const expr=stmt.expression;
        if (tag(stmt)!=="ExpressionStatement" || tag(expr)!=="BinaryExpression" ||
            tag(expr.operatorToken)!=="EqualsToken") return false;
        let lhs=expr.left, depth=0;
        while (tag(lhs)==="ElementAccessExpression") { lhs=lhs.expression; ++depth; }
        if (tag(lhs)!=="Identifier" || decl.get(spell(lhs))?.[1].length!==depth) return false;
        written.add(spell(lhs));
        return true;
    }
    for (const stmt of block) {
        if (tag(stmt)!=="VariableDeclaration") {
            if (!visit(stmt)) return null;
            continue;
        }
        let type=stmt.type;
        const dims=[];
        while (tag(type)==="ArrayType") { dims.unshift(spell(type.size)); type=type.elementType; }
        decl.set(spell(stmt.name), [spell(type),dims]);
    }
    return JSON.stringify([...decl].filter(([id])=>written.has(id)));
}

// A frame can own a timer only if its handle never escapes. Periodic,
// elapsed-time, event and timer-window uses require the shared registry.
function umsPrivateTimers(text) {
    const file=umsAnalysisFile("timer.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const block=file.statements[0]?.body;
    if (!block) return null;
    const names=new Set(block.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        spell(n.type)==="timer" && !n.initializer).map(n=>spell(n.name)));
    const pending=[block], made=new Set(), unsafe=new Set();
    while (pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(tag(node)!=="Identifier") continue;
        const id=spell(node), p=node.parent;
        if(!names.has(id)) continue;
        if(tag(p)==="VariableDeclaration" && p.name===node) continue;
        if(tag(p)==="BinaryExpression" && p.left===node && tag(p.operatorToken)==="EqualsToken"
           && tag(p.right)==="CallExpression" && spell(p.right.expression)==="TimerCreate"
           && p.parent?.parent===block && !made.has(id)) {
            made.add(id);
            continue;
        }
        if(tag(p)==="CallExpression" && p.arguments[0]===node) {
            const fn=spell(p.expression);
            if(fn==="TimerGetRemaining" && p.arguments.length===1) continue;
            if(fn==="TimerStart" && p.arguments.length===4 && spell(p.arguments[2])==="false"
                && spell(p.arguments[3])==="c_timeGame") continue;
        }
        unsafe.add(id);
    }
    return JSON.stringify([...made].filter(id=>!unsafe.has(id)));
}

// Split a generated callback at syntax boundaries. Only accept assignments
// to locals before the condition guard, never a free-standing side effect.
function umsGuardedEntry(text, check, run) {
    const file=umsAnalysisFile("callback.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const block=file.statements[0]?.body;
    if (!block || file.statements.length!==1) return null;
    let end=block.pos+1, last=end, condition=null;
    for(const stmt of block.statements) {
        if(tag(stmt)==="VariableDeclaration" && condition===null) {
            if(stmt.initializer && !(spell(stmt).startsWith("const ") &&
                ["NumericLiteral","FalseKeyword","TrueKeyword","Identifier"].includes(tag(stmt.initializer)))) return null;
            last=end=stmt.end;
            continue;
        }
        if(tag(stmt)!=="IfStatement" || stmt.elseStatement) {
            if(condition!==null) return null;
            last=stmt.end;
            continue;
        }
        const test=spell(stmt.expression).replace(/\s/g,"");
        if (test===check && condition===null) {
            condition=stmt.pos;
            continue;
        }
        const body=stmt.thenStatement?.statements;
        if(test!=="!"+run || body?.length!==1 || tag(body[0])!=="ReturnStatement" ||
            tag(body[0].expression)!=="TrueKeyword") return null;
        const init=text.slice(end,last);
        const decl=text.slice(block.pos+1,end);
        if (!umsEntryAssignments("bool Probe(){\n"+decl+"\n"+init+"\n}")) return null;
        return JSON.stringify([decl,init,text.slice(condition??stmt.pos,stmt.pos),
                               text.slice(stmt.end,block.end-1)]);
    }
    return null;
}

// A retired sound can be replaced by null only if the sole remaining
// operation is stopping that sound. A condition reading it is observable.
function umsSoundRefs(text) {
    const file=umsAnalysisFile("sounds.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const pending=[file], producers=[], stops=[], tests=[], writes=[], unsafe=new Set();
    while (pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(tag(node)!=="Identifier") continue;
        const id=spell(node), p=node.parent;
        if(tag(p)==="BinaryExpression" && ["==","!="].includes(spell(p.operatorToken)) &&
           spell(p.left===node?p.right:p.left)==="null") {
            tests.push([id,p.pos,p.end,spell(p.operatorToken)==="=="]);
            continue;
        }
        if(tag(p)==="BinaryExpression" && p.left===node && tag(p.operatorToken)==="EqualsToken") {
            if(tag(p.parent)!=="ExpressionStatement" || tag(p.parent.parent)!=="Block") {
                unsafe.add(id); continue;
            }
            writes.push([id,p.parent.end]);
            if (spell(p.right)==="null") continue;
            const prev=p.parent?.parent?.statements;
            const i=prev?.indexOf(p.parent) ?? -1;
            const play=i>0 && prev[i-1].expression;
            if (call(p.right)==="SoundLastPlayed" && play &&
                /^(UMSX_)?SoundPlay(AtPoint|OnUnit)?(ForPlayer)?$/.test(call(play)) &&
                play.arguments.length===4+(/AtPoint|OnUnit/.test(call(play))?2:0)+(call(play).endsWith("ForPlayer")?1:0)) {
                producers.push([id,play.line,call(play)]);
                continue;
            }
        }
        if(call(p)==="SoundStop" && p.arguments[0]===node && p.arguments.length===2 &&
           tag(p.parent)==="ExpressionStatement" && tag(p.parent.parent)==="Block") {
            stops.push([id,p.line]);
            continue;
        }
        unsafe.add(id);
    }
    return JSON.stringify([producers.filter(x=>!unsafe.has(x[0])),stops,tests,writes]);
}

// Pin anonymous UI references at a portrait barrier. Only traverse subsequent
// sibling statements whose calls cannot change the engine's last-created UI.
function umsPortraitBindings(text) {
    const file=umsAnalysisFile("portrait.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const pending=[file], edits=[], declarations=[];
    const safe=new Set(["DialogLastCreated","DialogControlLastCreated",
        "ActorSend","ActorFromDialogControl","PortraitSetTeamColor","PortraitGetTriggerControl",
        "libNtve_gf_ConvertPlayerColorToColor","PlayerGetColorIndex"]);
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(call(node)!=="PortraitWaitForLoad" || node.arguments.length!==1) continue;
        const target=node.arguments[0];
        if(call(target)!=="PortraitGetTriggerControl" || target.arguments.length!==1 ||
            call(target.arguments[0])!=="DialogControlLastCreated" || target.arguments[0].arguments.length) continue;
        const stmt=node.parent, list=stmt.parent?.statements;
        const i=list?.indexOf(stmt) ?? -1;
        if(i<0 || stmt.expression!==node) continue;
        const control="uwPortrait47C"+node.line, dialog="uwPortrait47D"+node.line;
        const refs=[target.arguments[0]];
        for(const next of list.slice(i+1)) {
            const work=[next], local=[];
            let stop=false;
            while(work.length) {
                const child=work.pop();
                if(tag(child)==="CallExpression") {
                    const op=call(child);
                    if(!safe.has(op)) { stop=true; break; }
                    if(op==="DialogControlLastCreated" || op==="DialogLastCreated") local.push(child);
                }
                sdk_utils.forEachChild(child,c=>{work.push(c);});
            }
            if(stop) break;
            refs.push(...local);
        }
        let setup=control+"=DialogControlLastCreated();\n";
        declarations.push(control);
        if(refs.some(n=>call(n)==="DialogLastCreated")) {
            declarations.push(dialog);
            setup+=dialog+"=DialogLastCreated();\n";
        }
        const start=node.pos+text.slice(node.pos,node.end).indexOf("PortraitWaitForLoad");
        edits.push([start,start,setup]);
        for(const ref of refs) {
            const src=spell(ref), pos=ref.pos+text.slice(ref.pos,ref.end).indexOf(src);
            edits.push([pos,pos+src.length,call(ref)==="DialogLastCreated"?dialog:control]);
        }
    }
    for(const [a,b,v] of edits.sort((x,y)=>y[0]-x[0])) text=text.slice(0,a)+v+text.slice(b);
    return JSON.stringify([text,declarations]);
}

// Only an adjacent save of the same stable bank cell can be joined. Never
// generate a second write or duplicate a computed subscript during recovery.
function umsBankBarriers(text) {
    const file=umsAnalysisFile("bank.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    function stableIndex(arg) {
        if(tag(arg)==="NumericLiteral") return /^\d+$/.test(spell(arg));
        if(tag(arg)==="Identifier") return /^(lv_|lp_|auto|uwFrame|uwEval)\w+$/.test(spell(arg));
        if(tag(arg)==="ParenthesizedExpression") return stableIndex(arg.expression);
        return tag(arg)==="BinaryExpression" && ["+","-","*"].includes(spell(arg.operatorToken))
            && stableIndex(arg.left) && stableIndex(arg.right);
    }
    const pending=[file], matches=[];
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(call(node)!=="BankWait" || node.arguments.length!==1) continue;
        const stmt=node.parent, list=stmt.parent?.statements;
        const i=list?.indexOf(stmt) ?? -1;
        if(i<1 || stmt.expression!==node) continue;
        const save=list[i-1].expression;
        if(!["BankSave","BankReload"].includes(call(save)) || save.arguments.length!==1 ||
           spell(node.arguments[0])!==spell(save.arguments[0])) continue;
        let ref=node.arguments[0];
        while(["ElementAccessExpression","PropertyAccessExpression"].includes(tag(ref))) {
            if(tag(ref)==="ElementAccessExpression" && !stableIndex(ref.argumentExpression)) break;
            ref=ref.expression;
        }
        if(tag(ref)==="Identifier" && /^(?:lib\w+_)?gv_\w+$/.test(spell(ref)))
            matches.push([node.line,spell(node.arguments[0])]);
    }
    return JSON.stringify(matches);
}

// Bind a last-started timer only inside the same basic block. Reconstruct
// indexed fields with the registry cursor, never a new event's player.
function umsWindowOrigins(text) {
    const file=umsAnalysisFile("windows.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const pending=[file], matches=[];
    const shadow=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body).map(n=>spell(n.name)));
    const constant=n=>["NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n)) ||
        (tag(n)==="Identifier" && /^c_(?:timerWindowStyle|anchor)\w+$/.test(spell(n))) ||
        (tag(n)==="PrefixUnaryExpression" && /^-\d+$/.test(spell(n)));
    const style=n=>["TimerWindowSetStyle","TimerWindowSetAnchor","TimerWindowShowBorder"].includes(call(n)) &&
        !shadow.has(call(n)) && call(n.arguments[0])==="TimerWindowLastCreated" &&
        n.arguments[0].arguments.length===0 && n.arguments.slice(1).every(constant);
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(call(node)!=="TimerWindowCreate" || node.arguments.length!==4 ||
           call(node.arguments[0])!=="TimerLastStarted") continue;
        const stmt=node.parent,list=stmt.parent?.statements;
        const i=list?.indexOf(stmt) ?? -1;
        if(i<1 || stmt.expression!==node) continue;
        let j=i+1;
        const setup=[];
        while(style(list[j]?.expression)) { setup.push(spell(list[j++].expression)+";"); }
        const start=list[i-1].expression, bind=list[j]?.expression;
        if(setup.length && (["TimerStart","TimerWindowCreate","TimerLastStarted","TimerWindowLastCreated",
            "StringExternal","EventPlayer"].some(name=>shadow.has(name)) ||
            tag(bind)!=="BinaryExpression" || spell(bind.operatorToken)!=="=" ||
            node.arguments[0].arguments.length || call(node.arguments[1])!=="StringExternal" ||
            node.arguments[1].arguments.length!==1 || tag(node.arguments[1].arguments[0])!=="StringLiteral" ||
            !node.arguments.slice(2).every(arg=>["TrueKeyword","FalseKeyword"].includes(tag(arg))))) continue;
        if(call(start)!=="TimerStart" || start.arguments.length!==4 ||
           !bind || call(bind.right)!=="TimerWindowLastCreated" || !bind.left) continue;
        const timer=spell(start.arguments[0]), field=spell(bind.left);
        function origin(owner,target) {
            if(!setup.length) { matches.push([node.line,owner,target,null]); return; }
            const tail=setup.slice();
            let k=j+1;
            while(style(list[k]?.expression)) { tail.push(spell(list[k++].expression)+";"); }
            // Only literal presentation commands may run again. Never copy a
            // callback, event lookup or expression used to compute a delay.
            const args=[owner,...node.arguments.slice(1).map(spell)];
            matches.push([node.line,owner,target,"TimerWindowCreate("+args.join(", ")+"); "+
                target+" = TimerWindowLastCreated(); "+tail.join(" ")]);
        }
        const fieldPath=/^gv_\w+(?:\.\w+)*$/;
        if(fieldPath.test(timer) && fieldPath.test(field)) {
            origin(timer,field);
            continue;
        }
        const ref=start.arguments[0], dest=bind.left;
        if(tag(ref)!=="ElementAccessExpression" || tag(dest)!=="ElementAccessExpression" ||
           !fieldPath.test(spell(ref.expression)) || !fieldPath.test(spell(dest.expression))) continue;
        const sub=spell(ref.argumentExpression);
        if(sub!==spell(dest.argumentExpression) ||
           !/^(?:EventPlayer\(\)|EventPlayerEffectUsedUnitOwner\(c_effectPlayer\w+\)|(?:lp_|lv_|auto)\w+)$/.test(sub)) continue;
        origin(spell(ref.expression)+"[i0]",spell(dest.expression)+"[i0]");
    }
    return JSON.stringify(matches);
}

// Only accept direct siblings in the same block. Moving the end evaluation
// into the restore arm would repeat random calls or reads of changed globals.
function umsLoopBounds(text) {
    const file=umsAnalysisFile("loop.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const pending=[file], matches=[];
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(tag(node)!=="CallExpression" || spell(node.expression)!=="IntLoopBegin" || node.arguments.length!==2) continue;
        const stmt=node.parent,list=stmt.parent?.statements;
        const i=list?.indexOf(stmt) ?? -1;
        if(i<0 || stmt.expression!==node || tag(list[i+1])!=="ForStatement") continue;
        const [start,end]=node.arguments.map(spell);
        if(/^-?\d+$/.test(start) && /^-?\d+$/.test(end)) continue;
        matches.push([node.line,start,end]);
    }
    return JSON.stringify(matches);
}

// A local bank alias must remain a view of one player slot. Do not copy
// external profile contents or re-run a BankLoad/BankSave on continuation.
function umsBorrowedBank(text,name) {
    const file=umsAnalysisFile("profile.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const statements=file.statements[0]?.body?.statements;
    if(!statements) return null;
    const decl=statements.find(s=>tag(s.expression)==="BinaryExpression" &&
        spell(s.expression.left)===name && spell(s.expression.operatorToken)==="=");
    if(!decl) return null;
    const ref=decl.expression.right;
    if(tag(ref)!=="ElementAccessExpression" || tag(ref.expression)!=="Identifier" ||
       tag(ref.argumentExpression)!=="Identifier") return null;
    const base=spell(ref.expression), sub=spell(ref.argumentExpression);
    if(!/^(?:lib\w+_)?gv_\w+$/.test(base) || !/^(?:lp_|lv_|uwEvent)\w+$/.test(sub)) return null;
    const pending=[file], edits=[];
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(tag(node)!=="Identifier") continue;
        const id=spell(node), p=node.parent;
        if(id===sub && node.pos>decl.end &&
           (tag(p)==="BinaryExpression" && p.left===node && /^(?:[+\-*/%&|^]|<<|>>)?=$/.test(spell(p.operatorToken)) ||
            /UnaryExpression$/.test(tag(p)))) return null;
        if(id!==name || node===decl.expression.left) continue;
        if(node.pos<decl.end || tag(p)!=="CallExpression" || p.arguments[0]!==node ||
            !/^Bank(?:KeyExists|SectionExists|ValueGetAs\w+|Verify|Name|Player)$/.test(spell(p.expression))) return null;
        const start=node.pos+text.slice(node.pos,node.end).indexOf(id);
        edits.push([start,start+id.length,spell(ref)]);
    }
    for(const [a,b,v] of edits.sort((x,y)=>y[0]-x[0])) text=text.slice(0,a)+v+text.slice(b);
    return JSON.stringify([base,text]);
}

function umsProfileOrigin(text,base) {
    const file=umsAnalysisFile("profile-init.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return false;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression"?spell(n.expression):"";
    const pending=[file];
    let writes=0;
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(tag(node)!=="BinaryExpression" || spell(node.operatorToken)!=="=") continue;
        const dst=node.left;
        if(tag(dst)!=="ElementAccessExpression" || spell(dst.expression)!==base) continue;
        if(++writes>1 || call(node.right)!=="BankLastCreated") return false;
        const stmt=node.parent,list=stmt.parent?.statements;
        const i=list?.indexOf(stmt) ?? -1;
        if(i<1 || stmt.expression!==node) return false;
        const load=list[i-1].expression;
        if(call(load)!=="BankLoad" || load.arguments.length!==2 ||
           tag(load.arguments[0])!=="StringLiteral" || spell(load.arguments[1])!==spell(dst.argumentExpression) ||
           !/^(?:PlayerGroupLoopCurrent(?:Deprecated)?\(\)|\w+)$/.test(spell(dst.argumentExpression))) return false;
    }
    return writes===1;
}

// A transient image can outlive the native "last created" registers on
// resume. Capture the selected variant, never re-evaluate the condition.
function umsTransientPanel(text, beforeInstrumentation=false) {
    const file=umsAnalysisFile("panel.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n?.expression)==="CallExpression"?spell(n.expression.expression).replace(/^(?:SGB_|UMSX_)/,""):"";
    function constant(n) {
        if(["StringLiteral","NumericLiteral","FalseKeyword","TrueKeyword"].includes(tag(n))) return true;
        if(tag(n)==="Identifier") return /^c_\w+$/.test(spell(n));
        if(tag(n)!=="CallExpression") return false;
        return ["DialogLastCreated","DialogControlLastCreated","PlayerGroupAll","Color","StringExternal","StringToText"].includes(spell(n.expression))
            && n.arguments.every(constant);
    }
    const safe=n=>n.expression.arguments.every(constant);
    const group=file.statements[0]?.body?.statements;
    if(!group) return null;
    let i=group.findIndex(n=>call(n)==="DialogCreate");
    if(i<0 || !safe(group[i])) return null;
    const init=[spell(group[i++])], bind=group[i]?.expression;
    if(tag(bind)!=="BinaryExpression" || spell(bind.operatorToken)!=="=" ||
       spell(bind.right)!==(beforeInstrumentation?"DialogLastCreated()":"UMSL47_DialogLastCreated()") || !/^gv_\w+(?:\.\w+)*$/.test(spell(bind.left))) return null;
    const key=spell(bind.left);
    init.push(spell(group[i++]));
    while(["DialogSetVisible","DialogSetImageVisible"].includes(call(group[i]))) {
        if(!safe(group[i]) || spell(group[i].expression.arguments[0])!=="DialogLastCreated()") return null;
        init.push(spell(group[i++]));
    }
    const variants=[];
    let branch=group[i++];
    while(branch) {
        if(tag(branch)!=="IfStatement") return null;
        const body=branch.thenStatement?.statements;
        if(body?.length!==1 || call(body[0])!=="libNtve_gf_CreateDialogItemImage" ||
           !safe(body[0]) || spell(body[0].expression.arguments[0])!=="DialogLastCreated()") return null;
        variants.push([body[0].expression.line,spell(body[0])]);
        branch=branch.elseStatement;
    }
    if(!variants.length || call(group[i])!=="Wait") return null;
    const phases=[];
    while(call(group[i])==="Wait") {
        const wait=group[i++], ops=[];
        while(["DialogSetPosition","DialogControlSetSize"].includes(call(group[i]))) {
            const stmt=group[i++], target=call(stmt)==="DialogSetPosition"?"DialogLastCreated()":"DialogControlLastCreated()";
            if(!safe(stmt) || spell(stmt.expression.arguments[0])!==target) return null;
            ops.push(spell(stmt));
        }
        phases.push([wait.expression.line,ops]);
    }
    return phases[0][1].length?JSON.stringify([key,init,variants,phases]):null;
}

// Require every live assignment in a family to follow the same persistent
// ping constructor. No user calls or other ping factories may intervene.
function umsPingArrays(text,scalar=false,strict=false) {
    const file=umsAnalysisFile("pings.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const snippet=file.statements.every(n=>tag(n)==="ExpressionStatement");
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression"?spell(n.expression):"";
    const pending=[file], recipes=new Map(), unsafe=new Set();
    const releases=new Set();
    const locals=new Set(), globals=new Map(), records=new Map(), shadow=new Set();
    function declared(n) {
        const dims=[];
        let t=n.type;
        while (tag(t)==="ArrayType") { dims.push(spell(t.size)); t=t.elementType; }
        return [spell(n.name),{type:spell(t),dims}];
    }
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration" && n.body) shadow.add(spell(n.name));
        if (tag(n)==="StructDeclaration") records.set(spell(n.name),new Map(n.members.map(declared)));
        if (tag(n)==="VariableDeclaration" && !n.modifiers?.some(m=>tag(m)==="ConstKeyword"))
            globals.set(...declared(n));
    }
    if (["PingLastCreated","libNtve_gf_CreatePingFacingAngle","PlayerGroupAll"].some(name=>shadow.has(name))) return null;
    if(strict && (snippet || shadow.has("PingDestroy"))) return null;
    const roots=new Map(), widths=new Map();
    function destination(node) {
        let n=node;
        const steps=[];
        while (tag(n)==="ElementAccessExpression" || tag(n)==="PropertyAccessExpression") {
            steps.push(n);
            n=n.expression;
        }
        if (tag(n)!=="Identifier") return null;
        const root=spell(n);
        let id=root, decl=globals.get(root);
        if (!decl && snippet && /^gv_\w+$/.test(root) && !steps.length) decl={type:"int",dims:[]};
        if (!decl) return null;
        if (!scalar) {
            if (!root.startsWith("gv_") || decl.type!=="int" || decl.dims.length!==1 || steps.length!==1 ||
                tag(steps[0])!=="ElementAccessExpression" || !/^[1-9]\d?$/.test(decl.dims[0])) return null;
            widths.set(id,Number(decl.dims[0]));
        } else {
            if (decl.dims.length===1 && decl.type==="int") return null;
            let dims=decl.dims.slice();
            while (steps.length) {
                const step=steps.pop();
                if (tag(step)==="PropertyAccessExpression") {
                    if (dims.length) return null;
                    const member=spell(step.name);
                    decl=records.get(decl.type)?.get(member);
                    if (!decl) return null;
                    id+="."+member;
                    dims=decl.dims.slice();
                } else {
                    const value=spell(step.argumentExpression), size=dims.pop();
                    if (!size || !/^\d+$/.test(size) || tag(step.argumentExpression)!=="NumericLiteral" ||
                        !/^(?:0|[1-9]\d*)$/.test(value) || Number(value)>=Number(size)) return null;
                    id+="["+value+"]";
                }
            }
            if (decl.type!=="int" || dims.length) return null;
        }
        roots.set(id,root);
        return id;
    }
    function harmless(stmt) {
        // Pure assignments and counted loops may separate the constructor
        // from the handle write. Check every nested callee, including loop
        // bounds and subscripts, before accepting the last-created value.
        if(!["ExpressionStatement","ForStatement"].includes(tag(stmt))) return false;
        const parts=[stmt];
        while(parts.length) {
            const n=parts.pop();
            if(tag(n)==="CallExpression" && shadow.has(call(n))) return false;
            if(tag(n)==="CallExpression" &&
               !/^(?:PingSet(?:Tooltip|Unit)|PingLastCreated|UnitLastCreated|UnitGetOwner|EventUnit|EventPlayer|PlayerName|PlayerGetColorIndex|TextWithColor|StringExternal|libNtve_gf_ConvertPlayerColorToColor)$/.test(call(n))) return false;
            sdk_utils.forEachChild(n,c=>{parts.push(c);});
        }
        return true;
    }
    function recipe(n) {
        const stmt=n.parent, list=stmt.parent?.statements;
        let i=list?.indexOf(stmt) ?? -1;
        if(stmt.expression!==n || call(n.right)!=="PingLastCreated" || n.right.arguments.length) return null;
        while(i>0) {
            const prev=list[--i], ctor=prev.expression;
            if(call(ctor)==="libNtve_gf_CreatePingFacingAngle") {
                if(ctor.arguments.length!==6) return null;
                const [players,model,,,duration]=ctor.arguments.map(spell);
                if(call(ctor.arguments[0])!=="PlayerGroupAll" || ctor.arguments[0].arguments.length!==0 || !/^"\w+"$/.test(model) ||
                   !/^(?:0|524287)(?:\.0+)?$/.test(duration)) return null;
                return [model,duration];
            }
            if(!harmless(prev)) return null;
        }
        return null;
    }
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(strict && tag(node)==="Identifier" && globals.has(spell(node))) {
            const id=spell(node), p=node.parent;
            if(call(p)==="PingDestroy" && p.arguments.length===1 && p.arguments[0]===node)
                releases.add(id);
            else if(!(tag(p)==="VariableDeclaration" && p.name===node) &&
                    !(tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=" &&
                      (call(p.right)==="PingLastCreated" || spell(p.right)==="c_invalidPingId")))
                unsafe.add(id);
        }
        if(strict && call(node)==="PingDestroyAll") return null;
        if(strict && call(node)==="PingLastCreated") {
            const p=node.parent;
            if(!(tag(p)==="BinaryExpression" && p.right===node && tag(p.left)==="Identifier") &&
               !(call(p)==="PingSetPosition" && p.arguments[0]===node)) return null;
        }
        if(["VariableDeclaration","ParameterDeclaration"].includes(tag(node)) && node.name) {
            if(node.parent!==file || (node.initializer && spell(node.initializer)!=="c_invalidPingId"))
                locals.add(spell(node.name));
        }
        if(tag(node)!=="BinaryExpression" || !spell(node.operatorToken).endsWith("=") ||
           ["==","!=","<=",">="].includes(spell(node.operatorToken)) || spell(node.right)==="c_invalidPingId") continue;
        const id=destination(node.left);
        if(!id) {
            // An unresolved array write or whole-record replacement can
            // overwrite a previously recognized marker cell.
            let root=node.left;
            while (tag(root)==="ElementAccessExpression" || tag(root)==="PropertyAccessExpression")
                root=root.expression;
            if (tag(root)==="Identifier" && globals.has(spell(root))) locals.add(spell(root));
            continue;
        }
        const choice=spell(node.operatorToken)==="="?recipe(node):null;
        if(strict && (recipes.has(id) || !choice || Number(choice[1])!==0)) unsafe.add(id);
        if(!choice || (recipes.has(id) && String(recipes.get(id))!==String(choice))) unsafe.add(id);
        else recipes.set(id,choice);
    }
    return JSON.stringify([...recipes].filter(([id])=>(!strict || releases.has(id)) && !unsafe.has(id) && !locals.has(roots.get(id)))
        .map(([id,choice])=>[id,choice,widths.get(id)||0]));
}

// Associate map fields with actual visual factories. A constructor in a
// sibling branch or a call returning an opaque actor is never sufficient.
function umsActorOwners(text) {
    const file=umsAnalysisFile("owners.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression"?spell(n.expression):"";
    const pending=[file], writes=[], hooks=[], invalid=new Set();
    function shape(n) {
        if(tag(n)==="Identifier") return spell(n);
        if(tag(n)==="PropertyAccessExpression") return shape(n.expression)+"."+spell(n.name);
        if(tag(n)==="ElementAccessExpression") return shape(n.expression)+"[]";
        return "?";
    }
    function pos(node) {
        const name=call(node);
        return node.pos+text.slice(node.pos,node.end).indexOf(name);
    }
    const overridden=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && n.name)
        .map(n=>spell(n.name)));
    if(["ActorSend","DataTableSetActor","libNtve_gf_ActorLastCreated"].some(name=>overridden.has(name))) return null;
    function transparent(root) {
        const parts=[root];
        while(parts.length) {
            const child=parts.pop();
            if(overridden.has(call(child))) return false;
            if(tag(child)==="CallExpression" &&
                !/^(?:ActorSend|UnitGetOwner|UnitGetPosition|FixedToString|IntToFixed|IntToString|CatalogFieldValueGet|AngleBetweenPoints|Point|Color|ColorWithAlpha|libNtve_gf_(ActorLastCreated|AnimSetTimeScaleGlobal|Set\w+|MakeModelFaceAngle|ModelSwap|TextureSelectByID|PlayAnimation))$/.test(call(child))) return false;
            sdk_utils.forEachChild(child,c=>{parts.push(c);});
        }
        return true;
    }
    // Backward reaching definitions. An uncovered arm must inherit from a
    // preceding constructor. Unknown calls invalidate the complete family.
    function reach(list, found) {
        for(let i=list.length-1;i>=0;i--) {
            const prev=list[i], act=prev.expression;
            if(tag(prev)==="ExpressionStatement" && call(act)==="libNtve_gf_AttachModelToActor") {
                const host=act.arguments[0], placed=host?.arguments?.[0], id=placed?.arguments?.[0];
                if(call(host)!=="ActorFromDoodad" || host.arguments.length!==1 ||
                   call(placed)!=="DoodadFromId" || placed.arguments.length!==1 ||
                   tag(id)!=="NumericLiteral" || !/^\d+$/.test(spell(id))) return null;
                found.add(act);
                return true;
            }
            if(tag(prev)==="ExpressionStatement" &&
               /^libNtve_gf_(Create(Model|Actor)AtPoint|CreateModelWithPointFacing|Attach(Model|Actor)ToUnit)$/.test(call(act))) {
                found.add(act);
                return true;
            }
            if(tag(prev)==="IfStatement") {
                if(!transparent(prev.expression)) return null;
                const left=reach(prev.thenStatement.statements,found);
                const right=prev.elseStatement ? reach(prev.elseStatement.statements || [prev.elseStatement],found) : false;
                if(left===null || right===null) return null;
                if(left && right) return true;
            } else if(tag(prev)!=="ExpressionStatement" || !transparent(prev)) return null;
        }
        return false;
    }
    function factory(expr) {
        const stmt=expr.parent, list=stmt.parent?.statements;
        const i=list?.indexOf(stmt) ?? -1;
        if(i<1 || stmt.expression!==expr || call(expr.right)!=="libNtve_gf_ActorLastCreated") return null;
        const found=new Set();
        const covered=reach(list.slice(0,i),found);
        if (covered===null || !found.size) return null;
        return {found,covered};
    }
    while(pending.length) {
        const n=pending.pop();
        sdk_utils.forEachChild(n,c=>{pending.push(c);});
        if(["ActorSend","libNtve_gf_KillModel"].includes(call(n))) hooks.push([pos(n),call(n)]);
        if(call(n)==="DataTableSetActor" && n.arguments.length===3 &&
           spell(n.arguments[0])==="true" && call(n.arguments[2])==="libNtve_gf_ActorLastCreated") {
            const stmt=n.parent, list=stmt.parent?.statements;
            const i=list?.indexOf(stmt) ?? -1, found=new Set();
            if(i>0 && stmt.expression===n && reach(list.slice(0,i),found)===true && found.size &&
               [...found].every(x=>call(x)!=="libNtve_gf_AttachModelToActor")) {
                for(const origin of found) writes.push(["@table",pos(origin),call(origin),true]);
                writes.push(["@table",pos(n),call(n),true]);
            }
        }
        if(tag(n)!=="BinaryExpression" || spell(n.operatorToken)!=="=" || spell(n.right)==="null") continue;
        const id=shape(n.left);
        if(!/^gv_\w+/.test(id)) continue;
        if(call(n.right)==="ActorFromDoodad" && n.right.arguments.length===1) {
            const site=n.right.arguments[0], placed=site.arguments?.[0];
            if(call(site)==="DoodadFromId" && site.arguments.length===1 &&
               tag(placed)==="NumericLiteral" && /^\d+$/.test(spell(placed)) &&
               Number(spell(placed))>0 && Number(spell(placed))<=2147483647) {
                writes.push([id,pos(n.right),call(n.right),true,[pos(site),spell(site),spell(placed)]]);
                continue;
            }
        }
        const ctor=factory(n);
        if(!ctor) invalid.add(id);
        else for(const origin of ctor.found) {
            const row=[id,pos(origin),call(origin),ctor.covered];
            if(call(origin)==="libNtve_gf_AttachModelToActor") {
                const host=origin.arguments[0];
                row.push([pos(host),spell(host),spell(host.arguments[0].arguments[0])]);
            }
            writes.push(row);
        }
    }
    return JSON.stringify([writes,hooks,[...invalid]]);
}

// Collect the complete index expression, including nested calls and array reads.
// A resumed thread does not own the original native LastCreated register.
// Require a single direct constructor/capture and a dominating suspension.
// Reject alternate paths and marker writers instead of borrowing another id.
function umsDelayedMarker(text,allowed) {
    const file=umsAnalysisFile("marker.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression"?spell(n.expression):"";
    const names=new Set(JSON.parse(allowed)), body=file.statements[0]?.body;
    if(file.statements.length!==1 || !body) return null;
    const list=body.statements;
    const factories=list.filter(stmt=>call(stmt.expression)==="libNtve_gf_CreatePingFacingAngle");
    if (factories.length!==1) return null;
    const i=list.indexOf(factories[0]), capture=list[i+1]?.expression;
    if (tag(capture)!=="BinaryExpression" || spell(capture.operatorToken)!=="=" ||
        tag(capture.left)!=="Identifier" || !names.has(spell(capture.left)) ||
        call(capture.right)!=="PingLastCreated" || capture.right.arguments.length) return null;
    const name=spell(capture.left), next=list[i+2];
    const loop=["DoStatement","WhileStatement"].includes(tag(next));
    const sequence=loop?next.statement.statements:list.slice(i+2);
    if(!sequence || sequence.length<2 || sequence.slice(0,2).some(s=>tag(s)!=="ExpressionStatement") ||
       call(sequence[0].expression)!=="Wait") return null;
    const setter=sequence[1].expression;
    if (tag(sequence[1])!=="ExpressionStatement" || call(setter)!=="PingSetPosition" ||
        setter.arguments.length!==2 || call(setter.arguments[0])!=="PingLastCreated" ||
        setter.arguments[0].arguments.length) return null;
    const stack=[body];
    while(stack.length) {
        const node=stack.pop();
        if(tag(node)==="Identifier" && spell(node)===name && node!==capture.left) return null;
        if(tag(node)==="CallExpression" && node!==factories[0].expression &&
           node!==capture.right && node!==setter.arguments[0] &&
           /^(?:PingLastCreated|PingDestroyAll|PingCreate.*|lib.*_gf_CreatePing.*)$/.test(call(node))) return null;
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
    }
    const start=n=>n.pos+text.slice(n.pos,n.end).search(/\S/);
    return JSON.stringify([name,list[i+1].end,start(setter),setter.end,start(setter.arguments[0]),setter.arguments[0].end]);
}

function umsPingDrops(text) {
    const file=umsAnalysisFile("drops.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const pending=[file], drops=[];
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(tag(node)!=="CallExpression" || spell(node.expression)!=="PingDestroy" ||
           node.arguments.length!==1) continue;
        const field=node.arguments[0];
        if(tag(field)!=="ElementAccessExpression" || tag(field.expression)!=="Identifier") continue;
        drops.push([node.pos,node.end,spell(field.expression),field.argumentExpression.pos,field.argumentExpression.end]);
    }
    return JSON.stringify(drops);
}

// Collect persistent fields directly from top-level declarations. Fold only
// integral expressions in the parsed syntax tree. No map code is executed.
function umsStorage(text,sizes) {
    const file=umsAnalysisFile("storage.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const constants=new Map(JSON.parse(sizes || "[]")), aliases=[], records=[], globals=[];
    function fold(n) {
        if(!n) return null;
        if(tag(n)==="Identifier") return constants.get(spell(n)) ?? null;
        if(tag(n)==="NumericLiteral" && /^(?:[0-9]+|0x[0-9a-f]+)$/i.test(spell(n))) {
            const v=Number(spell(n));
            return v<=2147483647?v:null;
        }
        if(tag(n)==="ParenthesizedExpression") return fold(n.expression);
        if(tag(n)!=="BinaryExpression") return null;
        const l=fold(n.left), r=fold(n.right);
        if(l===null || r===null) return null;
        let v;
        switch(spell(n.operatorToken)) {
            case "+": v=l+r;break;
            case "-": v=l-r;break;
            case "*": v=l*r;break;
            case "/": v=Math.trunc(l/r);break;
            case "%": v=l%r;break;
            case "<<": if(r<0 || r>30) return null; v=l*(2**r);break;
            case ">>": if(r<0 || r>30) return null; v=l>>r;break;
            default:return null;
        }
        return Number.isInteger(v) && v>=-2147483648 && v<=2147483647?v:null;
    }
    function declaration(n) {
        let type=n.type;
        const dims=[];
        while(tag(type)==="ArrayType") {
            dims.unshift(fold(type.size));
            type=type.elementType;
        }
        return [spell(n.name),spell(type),dims];
    }
    for(const n of file.statements) {
        if(tag(n)==="VariableDeclaration" && n.modifiers?.some(m=>tag(m)==="ConstKeyword")
           && spell(n.type)==="int") {
            const id=spell(n.name);
            const value=fold(n.initializer);
            constants.set(id,constants.has(id) && constants.get(id)!==value ? null : value);
        }
    }
    for(const n of file.statements) {
        if(tag(n)==="StructDeclaration") records.push([spell(n.name),n.members.map(declaration)]);
        if(tag(n)==="TypedefDeclaration") aliases.push(declaration(n));
        if(tag(n)==="VariableDeclaration" && /^(?:gv|gt)_/.test(spell(n.name)) &&
           !n.modifiers?.some(m=>tag(m)==="ConstKeyword")) globals.push(declaration(n));
    }
    return JSON.stringify([globals,records,aliases]);
}


// Only geometric reads may use a private rectangle across a yield.
// No alias, mutation or user callback can observe a replacement handle.
function umsEntryRectangles(source) {
    const file=umsAnalysisFile("entry.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const [entry,body]=file.statements;
    if (!entry?.body || !body?.body) return null;
    const result=[];
    for (const n of entry.body.statements) {
        const e=n.expression;
        if (tag(e)!=="BinaryExpression" || spell(e.operatorToken)!=="=" || tag(e.left)!=="Identifier"
            || tag(e.right)!=="CallExpression" || spell(e.right.expression)!=="RegionRect") continue;
        const id=spell(e.left);
        let valid=true;
        function visit(node) {
            if (node===e.left || (tag(node)==="VariableDeclaration" && spell(node.name)===id)) return;
            if (tag(node)==="Identifier" && spell(node)===id) {
                const p=node.parent;
                if (tag(p)!=="CallExpression" || p.arguments[0]!==node ||
                    !["RegionRandomPoint","RegionGetCenter","RegionContainsPoint","RegionGetBoundsMin",
                      "RegionGetBoundsMax"].includes(spell(p.expression))) valid=false;
            }
            sdk_utils.forEachChild(node,c=>{ visit(c); });
        }
        visit(entry.body);
        visit(body.body);
        if (valid) result.push(id);
    }
    return JSON.stringify(result);
}

// A transient dialog can expire while its original workers are still present
// in the bank. Project just the literal UI operations up to each direct wait.
// Neither Execute nor audio callbacks are part of the reconstruction.
function umsPanelSequence(text, frameGroups="[]") {
    const groups=new Set(JSON.parse(frameGroups)), audiences=new Set();
    const file=umsAnalysisFile("sequence.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const nodes=file.statements[0]?.body?.statements;
    if(!nodes) return null;
    const call=n=>tag(n?.expression)==="CallExpression"?spell(n.expression.expression).replace(/^(?:SGB_|UMSX_|UMSL47_)/,""):"";
    const path=n=>/^([gl]v_\w+)(?:\[\d+\]|\.\w+)*$/.test(spell(n));
    const control=n=>["UMSL47_DialogControlLastCreated()","DialogControlLastCreated()"].includes(spell(n));
    function literal(n) {
        if(["StringLiteral","NumericLiteral","FalseKeyword","TrueKeyword"].includes(tag(n))) return true;
        if(tag(n)==="Identifier") return /^c_\w+$/.test(spell(n));
        return tag(n)==="CallExpression" && ["PlayerGroupAll","Color","ColorWithAlpha","StringExternal","StringToText"].includes(spell(n.expression))
            && n.arguments.every(literal);
    }
    const assign=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=" && path(n.left);
    const image="libNtve_gf_CreateDialogItemImage";
    const owns=nodes.some(n=>call(n)==="DialogCreate");
    let key="", created=false, ended=false, phase=1;
    const refs=new Set(), ops=[], locals=[];
    for(let i=0;i<nodes.length;i++) {
        const node=nodes[i], fn=call(node), expr=node.expression;
        if(fn==="Wait") {
            if(!key) return null;
            phase++;
            continue;
        }
        if(!key && owns) {
            if(fn!=="DialogCreate") {
                // Initial group construction ran once before the wait. The
                // frame restores the audience before the first replayed setter.
                if(assign(expr) && groups.has(spell(expr.left)) && spell(expr.right)==="PlayerGroupEmpty()") continue;
                if(fn==="PlayerGroupAdd" && expr.arguments.length===2 &&
                   groups.has(spell(expr.arguments[0])) && (path(expr.arguments[1]) || literal(expr.arguments[1]))) continue;
                if(assign(expr) && (literal(expr.right) || spell(expr.right)==="c_invalidDialogControlId")) continue;
                return null;
            }
            const bind=nodes[++i]?.expression;
            if(!expr.arguments.every(literal) || !assign(bind) || spell(bind.right)!=="UMSL47_DialogLastCreated()") return null;
            key=spell(bind.left);
            if(!/^gv_\w+$/.test(key)) return null;
            ops.push([phase,spell(node)],[phase,spell(nodes[i])]);
            continue;
        }
        if(fn===image || fn==="libNtve_gf_CreateDialogItemLabel") {
            const parent=spell(expr.arguments[0]);
            if(!key && /^gv_\w+$/.test(parent)) key=parent;
            if(!key || !(parent===key || (owns && parent==="DialogLastCreated()")) ||
               !expr.arguments.slice(1).every(literal)) return null;
            created=true;
        } else if(assign(expr) && control(expr.right) && created) {
            const ref=spell(expr.left);
            refs.add(ref);
            if(ref.startsWith("lv_")) locals.push(ref);
        } else if(["DialogSetVisible","DialogSetImageVisible"].includes(fn) && owns) {
            if(spell(expr.arguments[0])!==key || !expr.arguments.slice(1).every((arg,index)=>
                literal(arg) || (fn==="DialogSetVisible" && index===0 && groups.has(spell(arg))))) return null;
            if(fn==="DialogSetVisible" && groups.has(spell(expr.arguments[1])))
                audiences.add(spell(expr.arguments[1]));
        } else if(["DialogControlFadeTransparency","Fade","libNtve_gf_SetDialogItemDesaturated",
            "libNtve_gf_SetDialogItemDesaturationColor","libNtve_gf_SetDialogItemStyle","libNtve_gf_SetDialogItemText"].includes(fn)) {
            // A companion worker may own a different control. Never replay
            // another worker's fade on the obsolete control handle.
            if(["DialogControlFadeTransparency","Fade"].includes(fn) && path(expr.arguments[0]) &&
               !refs.has(spell(expr.arguments[0])) && expr.arguments.slice(1).every(literal)) continue;
            if(!created || !(control(expr.arguments[0]) || refs.has(spell(expr.arguments[0]))) ||
               !expr.arguments.slice(1).every(literal)) return null;
        } else if(fn==="DialogDestroy" && owns && spell(expr.arguments[0])===key) {
            ended=true;
            break;
        } else if(!owns && tag(node)==="WhileStatement" && refs.size && phase>1) {
            ended=true;
            break;
        } else if(fn==="SoundPlay" || (fn==="TriggerExecute" && expr.arguments.length===3 && spell(expr.arguments[2])==="false")
                  || (assign(expr) && literal(expr.right) && !refs.has(spell(expr.left)) && spell(expr.left)!==key)) {
            continue;
        } else return null;
        ops.push([phase,spell(node)]);
    }
    if(!ended || !created || !refs.size || phase<2) return null;
    return JSON.stringify({key,ops,owns,locals,audiences:[...audiences]});
}

// Only re-run deterministic batches of actor constructors. Identify the
// append-only array from the storage operation, not a map's symbol names.
function umsActorBatches(text) {
    const file=umsAnalysisFile("batches.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n?text.slice(n.pos,n.end).trim():"";
    const call=n=>tag(n)==="CallExpression"?spell(n.expression):"";
    const expr=n=>n?.expression;
    const defs=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body);
    const named=new Map(defs.map(n=>[spell(n.name),n]));
    const globals=new Map(umsState(file,text).globals.map(row=>[row[0],row]));
    const assign=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=";
    const value=n=>["NumericLiteral","StringLiteral"].includes(tag(n)) ||
        (/^-[0-9]+(?:\.[0-9]+)?$/.test(spell(n)) && !call(n)) ||
        (call(n)==="Color" && n.arguments.every(value));
    function factory(fn) {
        if(!fn || spell(fn.type)!=="actor") return false;
        const allowed=new Set(fn.parameters.map(p=>spell(p.name)));
        let actor="", made=false;
        function pure(n) {
            if(value(n)) return true;
            if(tag(n)==="Identifier") return allowed.has(spell(n));
            return ["Point","libNtve_gf_SetPosition","libNtve_gf_SetScale"].includes(call(n)) && n.arguments.every(pure);
        }
        for(const node of fn.body.statements) {
            const x=expr(node);
            if(tag(node)==="VariableDeclaration" && !node.initializer) allowed.add(spell(node.name));
            else if(assign(x) && allowed.has(spell(x.left))) {
                if(made && call(x.right)==="libNtve_gf_ActorLastCreated" && !x.right.arguments.length) actor=spell(x.left);
                else if(!pure(x.right)) return false;
            } else if(!made && call(x)==="libNtve_gf_CreateActorAtPoint" && x.arguments.every(pure)) made=true;
            else if(call(x)==="ActorSend" && spell(x.arguments[0])===actor && /^libNtve_gf_Set(Position|Scale)$/.test(call(x.arguments[1])) && pure(x.arguments[1])) continue;
            else if(tag(node)==="ReturnStatement" && actor && spell(x)===actor) return true;
            else return false;
        }
        return false;
    }
    const factories=new Set(defs.filter(factory).map(n=>spell(n.name)));
    if(!factories.size) return null;
    for(const store of defs) {
        if(store.parameters.length!==2 || store.body.statements.length!==2) continue;
        const [zone,actor]=store.parameters.map(p=>spell(p.name));
        const [write,bump]=store.body.statements.map(expr);
        if(!assign(write) || tag(write.left)!=="ElementAccessExpression" || spell(write.right)!==actor ||
           tag(bump)!=="BinaryExpression" || spell(bump.operatorToken)!=="+=" || spell(bump.right)!=="1") continue;
        const field=spell(write.left.expression.expression), count=spell(bump.left.expression);
        if(!field || !count || spell(bump.left)!==count+"["+zone+"]" ||
            spell(write.left)!==field+"["+zone+"]["+spell(bump.left)+"]") continue;
        if(globals.get(field)?.[1]!=="actor" || globals.get(count)?.[1]!=="int") continue;
        const batches=[], storeName=spell(store.name);
        let calls=0;
        for(const fn of defs) {
            if(!spell(fn.body).includes(storeName)) continue;
            if(fn.parameters.length || spell(fn.type)!=="void") return null;
            let local="", open=false, size=0, group=-1;
            for(const node of fn.body.statements) {
                const x=expr(node);
                if(tag(node)==="VariableDeclaration" && !node.initializer && spell(node.type)==="actor" && !local) {
                    local=spell(node.name);
                } else if(!open && local && assign(x) && spell(x.left)===local &&
                          factories.has(call(x.right)) && x.right.arguments.every(value)) open=true;
                else if(open && call(x)==="ActorSend" && spell(x.arguments[0])===local &&
                        ["libNtve_gf_SetRotation","libNtve_gf_SetTintColor"].includes(call(x.arguments[1])) &&
                        x.arguments[1].arguments.every(value)) continue;
                else if(open && call(x)===storeName && /^\d+$/.test(spell(x.arguments[0])) && spell(x.arguments[1])===local) {
                    const id=Number(spell(x.arguments[0]));
                    if(group!==-1 && group!==id) return null;
                    group=id; size++; calls++; open=false;
                } else return null;
            }
            if(open || !size) return null;
            batches.push([spell(fn.name),group,size,fn.body.end-1]);
        }
        if(!calls) return null;
        const stack=[file];
        while(stack.length) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(call(n)===storeName) calls--;
            if(tag(n)==="Identifier" && spell(n)===field && n.parent!==write.left.expression && tag(n.parent)!=="VariableDeclaration") {
                const use=n.parent?.parent?.parent;
                if(call(use)!=="ActorSend" || spell(use.arguments[1])!=='"Destroy"') return null;
            }
        }
        if(!calls) return JSON.stringify({field,count,batches,storeName});
    }
    return null;
}

// Only metadata leaves this pass. Never return private values or source spans.
function umsConfigWrites(text, key) {
    const file=umsAnalysisFile("config.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n?text.slice(n.pos,n.end).trim():"";
    let init=0, append=0;
    const pending=[file];
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(tag(node)!=="Identifier" || spell(node)!==key) continue;
        const p=node.parent;
        if(tag(p)==="VariableDeclaration" && p.name===node) {
            if(p.parent!==file || p.initializer) return null;
            continue;
        }
        if(tag(p)==="ParameterDeclaration") return null;
        if(tag(p)==="BinaryExpression" && p.left===node) {
            const op=spell(p.operatorToken);
            if(["==","!=","+"].includes(op)) continue;
            if(tag(p.parent)!=="ExpressionStatement") return null;
            if(op==="=") init++;
            else if(op==="+=" && tag(p.right)==="StringLiteral") append++;
            else return null;
        }
    }
    return JSON.stringify([init,append]);
}

// Only follow direct wrappers with a guaranteed objective constructor.
// Restore sampled position, tooltip and color without calling user code.
function umsCampaignPings(text) {
    const file=umsAnalysisFile("objectives.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n?text.slice(n.pos,n.end).trim():"";
    const call=n=>tag(n)==="CallExpression"?spell(n.expression):"";
    const flag=new Map([["libVCMI_gf_CreateObjectivePing",0]]);
    const defs=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body);
    if (defs.some(fn=>["libVCMI_gf_CreateObjectivePing","PingCreate","PingLastCreated"].includes(spell(fn.name)))) return "[]";
    for(let depth=0;depth<16;depth++) {
        const old=flag.size;
        for(const fn of defs) {
            const [first,...rest]=fn.body.statements;
            const source=call(first?.expression);
            if(!flag.has(source) || tag(first)!=="ExpressionStatement") continue;
            const params=fn.parameters.map(p=>spell(p.name));
            const args=first.expression.arguments;
            if(!args.every(n=>params.includes(spell(n))) || args.length!==params.length) continue;
            if(!rest.every(n=>tag(n)==="ExpressionStatement" && call(n.expression)==="PingSetColor" &&
                 call(n.expression.arguments[0])==="PingLastCreated" &&
                 ["Color","ColorWithAlpha"].includes(call(n.expression.arguments[1])) &&
                 n.expression.arguments[1].arguments.every(v=>tag(v)==="NumericLiteral"))) continue;
            const i=params.indexOf(spell(args[flag.get(source)]));
            if(i>=0 && spell(fn.parameters[i].type)==="bool") flag.set(spell(fn.name),i);
        }
        if(flag.size===old) break;
    }
    const recipes=new Map(), unsafe=new Set(), pending=[file];
    while(pending.length) {
        const n=pending.pop();
        sdk_utils.forEachChild(n,c=>{pending.push(c);});
        if(tag(n)!=="BinaryExpression" || spell(n.operatorToken)!=="=" || spell(n.right)==="c_invalidPingId") continue;
        const field=spell(n.left);
        if(!/^gv_\w+(?:\.\w+|\[\d+\])*$/.test(field)) continue;
        const stmts=n.parent.parent?.statements, i=stmts?.indexOf(n.parent) ?? -1;
        const prev=stmts?.[i-1], ctor=prev?.expression, fn=call(ctor);
        if(call(n.right)!=="PingLastCreated" || i<1 || tag(prev)!=="ExpressionStatement" ||
           recipes.has(field)) { unsafe.add(field); continue; }
        let model=null;
        if(fn==="PingCreate" && ctor.arguments.length===5) {
            const [group,link,,,duration]=ctor.arguments;
            if(call(group)==="PlayerGroupAll" && group.arguments.length===0 &&
               tag(link)==="StringLiteral" && /^"\w+"$/.test(spell(link)) &&
               tag(duration)==="NumericLiteral" && Number(spell(duration))===0)
                model=spell(link);
        } else if(flag.has(fn)) {
            const value=spell(ctor.arguments[flag.get(fn)]);
            if(value==="true") model='"PingObjective"';
            if(value==="false") model='"PingBonus"';
        }
        if(model===null) unsafe.add(field);
        else recipes.set(field,[model,n.pos]);
    }
    return JSON.stringify([...recipes].filter(([field])=>!unsafe.has(field))
        .sort((a,b)=>a[1][1]-b[1][1]).map(([field,[model]])=>[field,model]));
}

// A named attachment is looked up on the same placed actor immediately after
// construction. A last-created handle is unrelated to that name lookup.
function umsOffsetBindings(text) {
    const file=umsAnalysisFile("offset.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const is=(n,name,k)=>tag(n)==="CallExpression" && spell(n.expression)===name && n.arguments.length===k;
    const plans=new Map(), unsafe=new Set(), pending=[file];
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(tag(node)!=="Identifier") continue;
        const id=spell(node), ref=node.parent;
        if(tag(ref)!=="ElementAccessExpression" || ref.expression!==node) { unsafe.add(id); continue; }
        const idx=ref.argumentExpression, p=ref.parent;
        if(!plans.has(id)) plans.set(id,[]);
        const events=plans.get(id);
        const block=p.parent?.parent?.statements, i=block?.indexOf(p.parent)??-1;
        if(i<0 || tag(p.parent)!=="ExpressionStatement") { unsafe.add(id); continue; }
        if(tag(p)==="BinaryExpression" && p.left===ref && spell(p.operatorToken)==="=" &&
           is(p.right,"ActorFromActor",2) && i>0 && /^\d+$/.test(spell(idx))) {
            const ctor=block[i-1].expression, [host,name]=p.right.arguments;
            const source=host.arguments?.[0];
            if(is(ctor,"ActorSend",2) && is(host,"ActorFromDoodad",1) && is(source,"DoodadFromId",1) &&
               /^\d+$/.test(spell(source.arguments[0])) && spell(host)===spell(ctor.arguments[0]) &&
               tag(name)==="StringLiteral" && tag(ctor.arguments[1])==="StringLiteral" &&
               /^"AttachModelOffset /.test(spell(ctor.arguments[1]))) {
                events.push([p.line,spell(idx),"create",spell(ctor),spell(p.right),spell(p.parent)]);
                continue;
            }
        }
        if(is(p,"ActorSend",2) && p.arguments[0]===ref &&
           ["Identifier","NumericLiteral"].includes(tag(idx)) && tag(p.arguments[1])==="StringLiteral") {
            const message=spell(p.arguments[1]);
            if(/^"SetTeamColor /.test(message) || message==='"Destroy Immediate"') {
                events.push([p.line,spell(idx),"message",message,"",spell(p.parent)]);
                continue;
            }
        }
        unsafe.add(id);
    }
    return JSON.stringify([...plans].filter(([id,events])=>!unsafe.has(id) &&
        events.some(e=>e[2]==="create")).map(([id,events])=>[id,events.reverse()]));
}


// Collect the complete set of simple scalar reference assignments, including
// assignments in library initialization. An opaque expression voids the proof.
function umsStaticReferences(text, names) {
    const file = umsAnalysisFile("refs.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const out=Object.create(null),stack=[file];
    for (const name of JSON.parse(names)) out[name]=[];
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)!=="Identifier") continue;
        const id=spell(node), p=node.parent;
        if(!out[id]) continue;
        let rhs;
        if (tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) {
            rhs=p.initializer;
            if (!rhs) continue;
        } else if (tag(p)==="BinaryExpression" && p.left===node) {
            if (tag(p.operatorToken)==="EqualsToken") rhs=p.right;
            else if (!["EqualsEqualsToken","ExclamationEqualsToken"].includes(tag(p.operatorToken)))
                out[id]=null;
        } else if (p.name===node) out[id]=null;
        if(!rhs || tag(rhs)==="NullKeyword") continue;
        if(tag(rhs)==="Identifier" && /^gt_\w+$/.test(spell(rhs))) out[id].push(spell(rhs));
        else if(tag(rhs)==="CallExpression" && spell(rhs.expression)==="RegionFromId" &&
                rhs.arguments.length===1 && tag(rhs.arguments[0])==="NumericLiteral" &&
                /^\d+$/.test(spell(rhs.arguments[0]))) out[id].push(Number(spell(rhs.arguments[0])));
        else out[id]=null;
    }
    return JSON.stringify(out);
}

// A library-owned revealer can join the map registry when its array index
// is the player and its only writer takes the immediately preceding creation.
function umsPlayerVision(text, candidate) {
    const file=umsAnalysisFile("vision.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return 0;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=(n,name,count)=>tag(n)==="CallExpression" && spell(n.expression)===name && n.arguments.length===count;
    let region=0;
    const visit=[file];
    while(visit.length) {
        const node=visit.pop();
        sdk_utils.forEachChild(node,c=>{visit.push(c);});
        if(tag(node)!=="Identifier" || spell(node)!==candidate) continue;
        const ref=node.parent;
        if(tag(ref)==="VariableDeclaration" && ref.name===node && !ref.initializer && ref.parent===file) continue;
        if(tag(ref)!=="ElementAccessExpression" || ref.expression!==node) return 0;
        const use=ref.parent;
        if(call(use,"VisRevealerEnable",2) && use.arguments[0]===ref) continue;
        if(region || tag(use)!=="BinaryExpression" || use.left!==ref || spell(use.operatorToken)!=="=" ||
           !call(use.right,"VisRevealerLastCreated",0) || tag(ref.argumentExpression)!=="Identifier") return 0;
        const list=use.parent?.parent?.statements;
        if(!list) return 0;
        const create=list[list.indexOf(use.parent)-1]?.expression;
        if(!call(create,"VisRevealerCreate",2) || spell(create.arguments[0])!==spell(ref.argumentExpression) ||
           !call(create.arguments[1],"RegionFromId",1)) return 0;
        const id=create.arguments[1].arguments[0];
        if(tag(id)!=="NumericLiteral" || !/^[1-9][0-9]*$/.test(spell(id))) return 0;
        region=Number(spell(id));
    }
    return region;
}

// A region parameter can flow only into a known geometry query, another
// proved reader argument, or a comparison against null. Return the required
// callees for a conservative fixed point over all supplied definitions.
function umsShapeRead(node,spell,tag) {
    const p=node.parent;
    if (tag(p)==="BinaryExpression" && ["==","!="].includes(spell(p.operatorToken)) &&
        spell(p.left===node?p.right:p.left)==="null") return "";
    if (tag(p)!=="CallExpression" || tag(p.expression)!=="Identifier") return null;
    const position=p.arguments.indexOf(node);
    if (position<0) return null;
    const name=spell(p.expression);
    if (position===0 && ["RegionRandomPoint","RegionGetCenter","RegionContainsPoint",
        "RegionGetBoundsMin","RegionGetBoundsMax"].includes(name)) return "";
    return name+"/"+p.arguments.length+"/"+position;
}

function umsRegionReaders(source) {
    const file=umsAnalysisFile("reader.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const fn=file.statements[0], out=Object.create(null);
    if (file.statements.length!==1 || !fn?.body || !fn.parameters) return "{}";
    fn.parameters.forEach((arg,i)=>{
        if (spell(arg.type)!=="region") return;
        const id=spell(arg.name), needs=new Set();
        let valid=true;
        function visit(node) {
            if (tag(node)==="Identifier" && spell(node)===id) {
                const reader=umsShapeRead(node,spell,tag);
                if (reader===null) valid=false;
                else if (reader) needs.add(reader);
            }
            sdk_utils.forEachChild(node,c=>{ visit(c); });
        }
        visit(fn.body);
        if (valid) out[spell(fn.name)+"/"+fn.parameters.length+"/"+i]=[...needs];
    });
    return JSON.stringify(out);
}

// Portable only if a local has no observable identity or external mutations.
// Distinguish assignments from reads even in nested calls and short circuits.
function umsLocalShapes(source, names, readers) {
    const file=umsAnalysisFile("shapes.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const allowed=new Set(JSON.parse(names));
    const made=new Map(), unsafe=new Set(), declared=new Set();
    const proven=new Set(JSON.parse(readers));
    function visit(node) {
        if (tag(node)==="Identifier" && allowed.has(spell(node))) {
            const id=spell(node), p=node.parent;
            if (tag(p)==="VariableDeclaration" && p.name===node && !p.initializer && !declared.has(id)) {
                declared.add(id);
            } else if (tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="="
                     && tag(p.parent)==="ExpressionStatement" && tag(p.right)==="CallExpression") {
                const f=spell(p.right.expression);
                const kind=f==="RegionCircle" && p.right.arguments.length===2 ? "localcircle" :
                           f==="RegionRect" && p.right.arguments.length===4 ? "localrect" : null;
                if (!kind || (made.has(id) && made.get(id)!==kind)) unsafe.add(id);
                else made.set(id,kind);
            } else {
                const reader=umsShapeRead(node,spell,tag);
                if (reader===null || (reader && !proven.has(reader))) unsafe.add(id);
            }
        }
        sdk_utils.forEachChild(node,c=>{ visit(c); });
    }
    visit(file);
    const result=Object.create(null);
    for (const [id,kind] of made) if (declared.has(id) && !unsafe.has(id)) result[id]=kind;
    return JSON.stringify(result);
}

// A conditional or duplicate registration cannot be moved to one-time install.
function umsPeriodicSite(source,owner,eventName="TriggerAddEventTimePeriodic") {
    const file=umsAnalysisFile("clock.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const block=file.statements[0]?.body;
    if (!block || file.statements.length!==1) return null;
    let call=null, valid=true;
    function visit(n) {
        if (tag(n)==="ReturnStatement") valid=false;
        if (tag(n)==="CallExpression" && spell(n.expression)===eventName) {
            if (call || n.parent?.parent!==block || tag(n.parent)!=="ExpressionStatement") valid=false;
            call=n;
        }
        sdk_utils.forEachChild(n,c=>{ visit(c); });
    }
    visit(block);
    if (!valid || !call || call.arguments.length!==3) return null;
    const [target,interval,clock]=call.arguments;
    if (spell(target)!==owner || tag(clock)!=="Identifier" || !["c_timeGame","c_timeReal"].includes(spell(clock))) return null;
    const computed=tag(interval)==="CallExpression" && tag(interval.expression)==="Identifier";
    if (!computed && tag(interval)!=="NumericLiteral") return null;
    return JSON.stringify([call.parent.pos,call.parent.end,spell(interval),computed,spell(clock)]);
}

// Direct, one-time startup calls in the editor wrapper for a source-only map.
// Any indirect reference, second call, or branch on the path is ambiguous.
function umsStartupChain(source,entry,parsed,order,guarded=false) {
    const file=parsed || umsAnalysisFile("source.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const bodies=new Map(), unsafe=new Set(), calls=new Map();
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body || !fn.name) continue;
        const name=spell(fn.name);
        if (bodies.has(name) || fn.parameters.length) unsafe.add(name);
        bodies.set(name,fn);
    }
    // A one-shot library guard must be private. Count every use, including
    // shadowed parameters, before trusting the early return in an initializer.
    const flags=new Map(), reads=new Map();
    if (guarded) for (const n of file.statements) {
        if (tag(n)==="VariableDeclaration" && tag(n.initializer)==="FalseKeyword" &&
            spell(n.type)==="bool") flags.set(spell(n.name),n);
    }
    // Parser trees can be thousands of nodes deep for generated expressions.
    // Avoid recursive descent through the host VM for startup ownership.
    const frontier=[file];
    while (frontier.length) {
        const n=frontier.pop();
        if (tag(n)==="Identifier") {
            const name=spell(n), p=n.parent;
            if (flags.has(name)) reads.set(name,(reads.get(name)||0)+1);
            if (bodies.has(name) && !(tag(p)==="FunctionDeclaration" && p.name===n)) {
                const stmt=p?.parent, block=stmt?.parent, fn=block?.parent;
                if (tag(p)!=="CallExpression" || p.expression!==n || p.arguments.length ||
                    tag(stmt)!=="ExpressionStatement" || fn?.body!==block ||
                    tag(fn)!=="FunctionDeclaration" || calls.has(name)) unsafe.add(name);
                else calls.set(name,spell(fn.name));
            }
        }
        if (tag(n)==="StringLiteral") {
            const name=spell(n).slice(1,-1);
            if (bodies.has(name)) unsafe.add(name);
        }
        sdk_utils.forEachChild(n,c=>{ frontier.push(c); });
    }

    const visited=new Set(), pending=[entry];
    if (calls.has(entry)) return "[]";
    while (pending.length) {
        const name=pending.pop(), fn=bodies.get(name);
        if (!fn || unsafe.has(name) || visited.has(name)) continue;
        const rows=fn.body.statements;
        if (!rows.every(stmt=>tag(stmt)==="ExpressionStatement")) {
            const guard=rows[0], set=rows[1]?.expression;
            if (!guarded || tag(guard)!=="IfStatement" || guard.elseStatement ||
                tag(guard.expression)!=="Identifier" || tag(guard.thenStatement)!=="Block" ||
                guard.thenStatement.statements.length!==1 ||
                tag(guard.thenStatement.statements[0])!=="ReturnStatement" ||
                guard.thenStatement.statements[0].expression ||
                tag(set)!=="BinaryExpression" || spell(set.operatorToken)!=="=" ||
                tag(set.left)!=="Identifier" || tag(set.right)!=="TrueKeyword" ||
                !rows.slice(1).every(stmt=>tag(stmt)==="ExpressionStatement")) continue;
            const key=spell(guard.expression);
            if (reads.get(key)!==3 || key!==spell(set.left)) continue;
        }
        visited.add(name);
        for (const [callee,owner] of calls) if (owner===name) pending.push(callee);
    }
    if (order && visited.has(entry)) {
        // Number direct statements by execution order, independent of definition
        // order. A leaf initializer can have array loops before a scalar write.
        // Never step into a branch, a repeated call or a possible early return.
        const queue=[...bodies.get(entry).body.statements].reverse();
        const entered=new Set([entry]);
        while (queue.length) {
            const stmt=queue.pop();
            order.set(stmt,order.size);
            if (tag(stmt)!=="ExpressionStatement" || tag(stmt.expression)!=="CallExpression") continue;
            const name=spell(stmt.expression.expression);
            if (!calls.has(name) || unsafe.has(name) || entered.has(name)) continue;
            const body=bodies.get(name)?.body;
            if (!body) continue;
            entered.add(name);
            if (!visited.has(name)) {
                let early=false;
                const scan=[body];
                while (scan.length && !early) {
                    const node=scan.pop();
                    if (tag(node)==="ReturnStatement") early=true;
                    else sdk_utils.forEachChild(node,c=>{scan.push(c);});
                }
                if (early) continue;
            }
            for (let i=body.statements.length-1;i>=0;i--) queue.push(body.statements[i]);
        }
    }
    return JSON.stringify([...visited]);
}


// Geometry-only global slots can be reconstructed across matches. Reject
// whole-record copies, escaping handles, event registrations, mixed shapes,
// shadowed declarations and any mutation, including writes through aliases.
// A startup handle can escape into a waiting callback. Rebind it to the
// existing object in the new match, preserving identity across all aliases.
function umsStartupRegions(file,source) {
    const order=new Map();
    umsStartupChain(source,"InitMap",file,order);
    if (!order.size) return [];
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const records=new Map(), roots=new Map(), invalid=new Set(), made=new Map();
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration" && ["RegionRect","RegionCircle","Point"].includes(spell(n.name))) return [];
        if (tag(n)==="StructDeclaration")
            records.set(spell(n.name),new Map(n.members.map(m=>[spell(m.name),spell(m.type)])));
        if (tag(n)==="VariableDeclaration") {
            if (n.initializer || roots.has(spell(n.name))) invalid.add(spell(n.name));
            else roots.set(spell(n.name),spell(n.type));
        }
    }
    const num=a=>tag(a)==="NumericLiteral" ||
        (tag(a)==="PrefixUnaryExpression" && spell(a).startsWith("-") && tag(a.operand)==="NumericLiteral");
    function literal(a) {
        if (tag(a)!=="CallExpression") return false;
        const args=a.arguments, name=spell(a.expression);
        if (name==="RegionRect") return args.length===4 && args.every(num);
        const point=args[0];
        return name==="RegionCircle" && args.length===2 && num(args[1]) &&
            tag(point)==="CallExpression" && spell(point.expression)==="Point" &&
            point.arguments.length===2 && point.arguments.every(num);
    }
    const owned=new Set(), targets=new Set(), calls=new Set();
    const writers=new Set(["RegionAddRect","RegionAddCircle","RegionAddRegion"]);
    const todo=[file];
    while (todo.length) {
        let n=todo.pop();
        sdk_utils.forEachChild(n,c=>{todo.push(c);});
        if (tag(n)==="CallExpression" && writers.has(spell(n.expression))) calls.add(n);
        if (tag(n)==="Identifier" && writers.has(spell(n)) &&
            !(tag(n.parent)==="CallExpression" && n.parent.expression===n)) calls.add(n);
        if (tag(n)!=="Identifier" || !roots.has(spell(n))) continue;
        let key=spell(n), type=roots.get(key), p=n.parent;
        if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) continue;
        if (tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        while (tag(p)==="PropertyAccessExpression" && p.expression===n) {
            type=records.get(type)?.get(spell(p.name));
            key+="."+spell(p.name);
            n=p; p=p.parent;
        }
        // Collapse every index of an array into a single may-alias set.
        // Every assignment to that set must construct a fresh shape.
        while (tag(p)==="ElementAccessExpression" && p.expression===n && type?.endsWith("]")) {
            type=type.slice(0,type.indexOf("["));
            key+="[]"; n=p; p=p.parent;
        }
        // Whole-record copies and structref escapes invalidate every child.
        if (type!=="region") { invalid.add(key); continue; }
        if (tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=") {
            if (literal(p.right)) owned.add(key);
            else invalid.add(key);
            if (key.includes("[]")) continue;
            if (made.has(key) || !order.has(p.parent) || p.parent.expression!==p || !literal(p.right))
                made.set(key,null);
            else made.set(key,spell(p.right));
        } else if (tag(p)==="CallExpression" && writers.has(spell(p.expression)) && p.arguments[0]===n) {
            targets.add(key);
            calls.delete(p);
        } else if (p.name===n || tag(p)==="ParenthesizedExpression") invalid.add(key);
    }
    const safe=key=>!key.split(".").some((_,i,arr)=>{
        const prefix=arr.slice(0,i+1).join(".");
        return invalid.has(prefix) || invalid.has(prefix.split("[")[0]);
    });
    const isolated=!calls.size && [...targets].every(key=>owned.has(key) && safe(key));
    return [...made].filter(([key,recipe])=>recipe && safe(key)).map(([key,recipe])=>
        [key,recipe,isolated && !targets.has(key)]);
}

function umsGlobalShapes(file,source) {
    const follows=new Set();
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const roots=new Set(), unsafe=new Set(), made=new Map(), overrides=new Set(), needs=new Map();
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration") overrides.add(spell(n.name));
        if (tag(n)==="VariableDeclaration" && !n.initializer) roots.add(spell(n.name));
    }
    const todo=[file];
    while (todo.length) {
        let n=todo.pop();
        sdk_utils.forEachChild(n,c=>{todo.push(c);});
        if (tag(n)!=="Identifier" || !roots.has(spell(n))) continue;
        let key=spell(n),p=n.parent;
        if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) continue;
        if (tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        while (p.expression===n && ["PropertyAccessExpression","ElementAccessExpression"].includes(tag(p))) {
            key+=tag(p)==="ElementAccessExpression"?"[]":"."+spell(p.name);
            n=p;
            p=p.parent;
        }
        if (tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="="
                && tag(p.parent)==="ExpressionStatement") {
            if (spell(p.right)==="null") continue;
            if (tag(p.right)==="CallExpression") {
                const f=spell(p.right.expression);
                if (!overrides.has(f) && ((f==="RegionRect" && p.right.arguments.length===4) ||
                    (f==="RegionCircle" && p.right.arguments.length===2))) {
                    if (made.has(key) && made.get(key)!==f) unsafe.add(key);
                    made.set(key,f);
                    continue;
                }
            }
        }
        if (tag(p)==="CallExpression" && spell(p.expression)==="RegionAttachToUnit" &&
            p.arguments[0]===n) {
            if (p.arguments.length===3 && !overrides.has("RegionAttachToUnit")) follows.add(key);
            else unsafe.add(key);
            continue;
        }
        const reader=umsShapeRead(n,spell,tag);
        if (reader==="" && !(tag(p)==="CallExpression" && overrides.has(spell(p.expression)))) continue;
        if (reader && tag(p)==="CallExpression") {
            if (!needs.has(key)) needs.set(key,new Set());
            needs.get(key).add(reader);
            continue;
        }
        unsafe.add(key);
    }
    return [...made].filter(([key])=>{
        for (let i=0;i<key.length;i++) if ((key[i]==="." || key[i]==="[") &&
            (unsafe.has(key.slice(0,i)) || needs.has(key.slice(0,i)))) return false;
        return !unsafe.has(key);
    }).map(([key,form])=>[key,form+(follows.has(key)?"Attached":""),[...(needs.get(key)||[])]]);
}

// Identify generation stamps by their executable AST, independent of comments.
function umsPanelStamps(text) {
    const file = umsAnalysisFile("panel.galaxy", text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "null";
    const tag = n => n && sdk_utils.getKindName(n.kind);
    const spell = n => n && text.slice(n.pos,n.end).trim();
    const owns = new Set(), needs = new Set(), stack = [file];
    while (stack.length) {
        const node = stack.pop();
        sdk_utils.forEachChild(node, child => {stack.push(child);});
        if (tag(node)!=="CallExpression" || tag(node.expression)!=="Identifier") continue;
        const name = spell(node.expression), args = node.arguments;
        if (!["DataTableSetInt","DataTableGetInt"].includes(name) || spell(args[0])!=="true") continue;
        const key = args[1];
        if (tag(key)!=="BinaryExpression" || spell(key.left)!=='"UMS47.Sequence."' ||
            text.slice(key.left.end,key.right.pos).trim()!=="+" ||
            tag(key.right)!=="CallExpression" || spell(key.right.expression)!=="IntToString" ||
            key.right.arguments.length!==1) continue;
        const id = spell(key.right.arguments[0]);
        if (name==="DataTableSetInt" && args.length===3 && spell(args[2])==="uwEpoch") owns.add(id);
        if (name==="DataTableGetInt" && args.length===2) needs.add(id);
    }
    return JSON.stringify([Array.from(owns), Array.from(needs)]);
}


// Observe only complete actions on a record's placed doodad. Expressions
// in the subscript or formatting operand must never be executed twice.
function umsDoodadActions(source) {
    const file=umsAnalysisFile("doodads.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const is=(n,name,k)=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" &&
        text(n.expression)===name && n.arguments.length===k;
    const atom=n=>["Identifier","NumericLiteral"].includes(tag(n));
    const unwrap=n=>tag(n)==="ParenthesizedExpression" ? n.expression : n;
    const simple=n=>tag(n)==="Identifier" ||
        (tag(n)==="PropertyAccessExpression" && simple(n.expression)) ||
        (tag(n)==="ElementAccessExpression" && atom(n.argumentExpression) && simple(n.expression));
    const sites=[], stack=[file], declared=new Set();
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (node.name && ["VariableDeclaration","Parameter","ParameterDeclaration","FunctionDeclaration"].includes(tag(node)))
            declared.add(text(node.name));
        if (tag(node)!=="ExpressionStatement") continue;
        const e=node.expression;
        if (!is(e,"ActorSend",2) && !is(e,"libNtve_gf_PlayAnimation",5)) continue;
        const host=e.arguments[0];
        if (!is(host,"ActorFromDoodad",1)) continue;
        const site=host.arguments[0];
        if (!simple(site)) continue;
        if (is(e,"ActorSend",2)) {
            const msg=unwrap(e.arguments[1]);
            if (is(msg,"libNtve_gf_SetTintColor",3) && simple(msg.arguments[0]) &&
                (simple(msg.arguments[1]) || tag(msg.arguments[1])==="NumericLiteral") &&
                tag(msg.arguments[2])==="NumericLiteral" && Number(text(msg.arguments[2]))===0) {
                sites.push([e.pos,e.end,text(site),"T",msg.arguments.slice(0,2).map(text)]);
                continue;
            }
            if (tag(site)==="Identifier") continue;
            if (tag(msg)!=="BinaryExpression" || text(msg.operatorToken)!=="+" || text(msg.left)!=='"SetZ "' ||
                !is(msg.right,"FixedToString",2) || !atom(msg.right.arguments[0]) ||
                text(msg.right.arguments[1])!=="6") continue;
            sites.push([e.pos,e.end,text(site),"Z",[text(msg.right.arguments[0])]]);
        } else if (tag(site)!=="Identifier" && text(e.arguments[1])==="c_animNameDefault" && tag(e.arguments[2])==="StringLiteral") {
            sites.push([e.pos,e.end,text(site),"A",e.arguments.slice(1).map(text)]);
        }
    }
    for (const fn of ["ActorFromDoodad","DoodadFromId","libNtve_gf_PlayAnimation","FixedToString","ActorSend"]) {
        if (declared.has(fn)) return "[]";
    }
    return JSON.stringify(sites.reverse().filter(([, , , kind, values])=>
        kind==="T" ? !declared.has("libNtve_gf_SetTintColor") : kind!=="A" || values.every((arg,i)=>i===1 ||
            !(arg.match(/\b(?:libNtve_)?c_\w+/g)||[]).some(name=>declared.has(name)))));
}


// Prove the origin of a region field independently of its runtime handle.
// Whole-record operations, indirect writes and unresolved callers invalidate
// the proof. A numeric index is always checked against the archive manifest.
function umsPlacedRegionOrigins(file,text) {
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const roots=new Set(), local=new Map(), calls=new Map(), escapes=new Set();
    for (const n of file.statements) {
        if (tag(n)==="VariableDeclaration" && !n.initializer) roots.add(spell(n.name));
        if (tag(n)==="FunctionDeclaration" && n.body) local.set(spell(n.name),n);
    }
    const writes=new Map(), uses=new Set(), invalid=new Set(), stack=[file];
    while (stack.length) {
        let n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if (tag(n)==="StringLiteral") {
            escapes.add(spell(n).slice(1,-1));
            continue;
        }
        if (tag(n)!=="Identifier") continue;
        let key=spell(n), p=n.parent;
        if (local.has(key)) {
            if (tag(p)==="CallExpression" && p.expression===n) {
                if (!calls.has(key)) calls.set(key,[]);
                calls.get(key).push(p);
            } else if (tag(p)!=="FunctionDeclaration" || p.name!==n) escapes.add(key);
        }
        if (!roots.has(key)) continue;
        if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) continue;
        if (tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        while (p.expression===n && ["PropertyAccessExpression","ElementAccessExpression"].includes(tag(p))) {
            key+=tag(p)==="ElementAccessExpression"?"[]":"."+spell(p.name);
            n=p;
            p=p.parent;
        }
        uses.add(key);
        if (tag(p)==="BinaryExpression") {
            const op=spell(p.operatorToken);
            if (["==","!="].includes(op)) continue;
            if (op==="=" && p.left===n && tag(p.parent)==="ExpressionStatement") {
                if (!writes.has(key)) writes.set(key,[]);
                writes.get(key).push(p.right);
                continue;
            }
        }
        if (tag(p)==="CallExpression" && p.arguments.includes(n)) {
            const name=spell(p.expression);
            if (!local.has(name) && !["RegionAddRegion","RegionAddRect","RegionAddCircle"].includes(name)) continue;
        }
        invalid.add(key);
    }
    function prove(n,facts,seen) {
        while (tag(n)==="ParenthesizedExpression") n=n.expression;
        if (tag(n)==="NullKeyword") return true;
        if (tag(n)==="Identifier") {
            let fn=n.parent;
            while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
            if (!fn || seen.has(fn) || seen.size>=64) return false;
            const name=spell(fn.name), sites=calls.get(name);
            if (!sites?.length || escapes.has(name)) return false;
            const slot=fn.parameters.findIndex(v=>spell(v.type)==="region" && spell(v.name)===spell(n));
            if (slot<0) return false;
            // Accept an unmodified parameter, never a local with the same spelling.
            const pending=[fn.body];
            while (pending.length) {
                const item=pending.pop();
                sdk_utils.forEachChild(item,c=>{pending.push(c);});
                if (tag(item)!=="Identifier" || spell(item)!==spell(n)) continue;
                let dest=item;
                while (tag(dest.parent)==="ParenthesizedExpression") dest=dest.parent;
                const p=dest.parent;
                if (tag(p)==="VariableDeclaration" || (tag(p)==="BinaryExpression" &&
                    p.left===dest && spell(p.operatorToken)==="=")) return false;
            }
            const next=new Set(seen).add(fn);
            facts.helpers.add(name);
            return sites.every(site=>site.arguments.length===fn.parameters.length &&
                prove(site.arguments[slot],facts,next));
        }
        if (tag(n)!=="CallExpression" || n.arguments.length!==1) return false;
        const name=spell(n.expression), arg=n.arguments[0];
        if (local.has(name)) return false;
        if (name==="RegionFromName") {
            // A computed lookup can only return a placed handle or null.
            // Its actual ID is checked by the emitted field codec.
            if (tag(arg)!=="StringLiteral" || spell(arg).includes("\\")) facts.computed=true;
            else facts.named.add(spell(arg).slice(1,-1));
            return true;
        }
        if (name!=="RegionFromId" || tag(arg)!=="NumericLiteral" || !/^(0|[1-9][0-9]*)$/.test(spell(arg))) return false;
        facts.ids.add(Number(spell(arg)));
        return true;
    }
    const result=[];
    for (const [key,values] of writes) {
        if (invalid.has(key) || !values.some(n=>["CallExpression","Identifier"].includes(tag(n)))) continue;
        let whole=false;
        for (let i=0;i<key.length;i++) if ((key[i]==="." || key[i]==="[") && uses.has(key.slice(0,i))) whole=true;
        if (whole) continue;
        const facts={ids:new Set(),named:new Set(),helpers:new Set(),computed:false};
        if (values.every(n=>prove(n,facts,new Set())) && (facts.ids.size || facts.named.size || facts.computed))
            result.push([key,[...facts.ids],[...facts.named],[...facts.helpers],facts.computed]);
    }
    return result;
}

// Project string literals and decimal substitutions without executing map code.
// Unknown branches and ambiguous numeric addition retain the computed status.
function umsCatalogSelector(expression) {
    const source="string selector(){return "+expression+";}";
    const file=umsAnalysisFile("Selector.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length ||
        file.statements.length!==1) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const body=file.statements[0].body?.statements;
    if (!body || body.length!==1 || tag(body[0])!=="ReturnStatement") return null;
    function project(n,depth) {
        if (!n || depth>32) return null;
        if (tag(n)==="ParenthesizedExpression") return project(n.expression,depth+1);
        if (tag(n)==="StringLiteral") {
            const literal=text(n);
            return literal.includes("\\") ? null : [literal.slice(1,-1)];
        }
        if (tag(n)==="CallExpression" && tag(n.expression)==="Identifier" &&
            text(n.expression)==="IntToString" && n.arguments.length===1) return [null];
        if (tag(n)!=="BinaryExpression" || text(n.operatorToken)!=="+") return null;
        const left=project(n.left,depth+1), right=project(n.right,depth+1);
        return left && right && left.length+right.length<=16 ? left.concat(right) : null;
    }
    const parts=project(body[0].expression,0);
    return parts ? JSON.stringify(parts) : null;
}

// Record the arguments once in the owning continuation. Do not lift calls
// from expressions or unbraced branches into the enclosing block.
function umsSkipScope(text,begin,end) {
    const file=umsAnalysisFile("skip.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const stack=[[file,null,null]], edits=[];
    let opened=false;
    while(stack.length) {
        const [node,parent,block]=stack.pop();
        if(tag(node)==="CallExpression" && tag(node.expression)==="Identifier") {
            const name=spell(node.expression);
            if(name==="TriggerSkippableBegin" || name==="TriggerSkippableEnd") {
                const start=name==="TriggerSkippableBegin";
                if(tag(parent)!=="ExpressionStatement" || !block?.statements?.includes(parent) ||
                   node.arguments.length!==(start?5:0) || text[parent.end-1]!==";") return null;
                const left=node.expression.pos+text.slice(node.expression.pos,node.expression.end).search(/\S/);
                let body=start?begin:end;
                if(start) {
                    opened=true;
                    body=body.replace(/@([0-4])/g,(_,i)=>spell(node.arguments[i]));
                }
                edits.push([left,parent.end,body]);
            }
        }
        sdk_utils.forEachChild(node,c=>{stack.push([c,node,parent]);});
    }
    if(!opened) return null;
    let limit=text.length;
    for(const [a,b,replacement] of edits.sort((x,y)=>y[0]-x[0])) {
        if(b>limit) return null;
        text=text.slice(0,a)+replacement+text.slice(b);
        limit=a;
    }
    return text;
}

// Return the exact arguments of catalog mutations, excluding user-defined
// overloads, declarations, comments and lookalike names.
function umsCatalogTargets(text, names) {
    const file=umsAnalysisFile("catalog.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const wanted=new Set(JSON.parse(names)), out=[];
    for(const n of file.statements) {
        if(tag(n)==="FunctionDeclaration" && n.name && n.body) wanted.delete(spell(n.name));
    }
    const stack=[[file,""]];
    while(stack.length) {
        let [node,owner]=stack.pop();
        if(tag(node)==="FunctionDeclaration" && node.name) owner=spell(node.name);
        if(tag(node)==="CallExpression" && tag(node.expression)==="Identifier") {
            const name=spell(node.expression);
            if(wanted.has(name)) out.push([owner,name,node.arguments.map(spell)]);
        }
        sdk_utils.forEachChild(node,c=>{stack.push([c,owner]);});
    }
    return JSON.stringify(out.reverse());
}

// A fresh native thread has no useful UnitLastCreated register. Carry a
// register over a straight-line run only to the first possible new producer.
function umsLastUnit(text,known) {
    const file=umsAnalysisFile("register.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const name=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier"?spell(n.expression):"";
    const native=new Set(JSON.parse(known));
    const edits=[], nodes=[file];
    while(nodes.length) {
        const node=nodes.pop();
        sdk_utils.forEachChild(node,c=>{nodes.push(c);});
        if(!node.statements || node===file) continue;
        let parked=null, used=false;
        for(const stmt of node.statements) {
            if(tag(stmt)!=="ExpressionStatement") { parked=null; continue; }
            const expr=stmt.expression;
            if(name(expr)==="Wait" && expr.arguments.length===2) {
                // Evaluate the register before Wait only if its arguments cannot replace it.
                const args=[...expr.arguments];
                let safe=true;
                while(args.length) {
                    const arg=args.pop();
                    sdk_utils.forEachChild(arg,c=>{args.push(c);});
                    if(tag(arg)==="CallExpression" && (!native.has(name(arg)) ||
                        name(arg)==="UnitCreate" || name(arg)==="TriggerExecute")) safe=false;
                }
                if(!safe) { parked=null; continue; }
                if(!parked) { parked=expr; used=false; }
                continue;
            }
            if(!parked) continue;
            const walk=[expr], reads=[];
            let barrier=false;
            const opaque=[];
            while(walk.length) {
                const child=walk.pop();
                sdk_utils.forEachChild(child,c=>{walk.push(c);});
                if(tag(child)!=="CallExpression") continue;
                const target=name(child);
                if(target==="UnitLastCreated" && !child.arguments.length) reads.push(child);
                else if(target==="UnitCreate" || target==="TriggerExecute" || !native.has(target)) {
                    barrier=true;
                    if(child!==expr) opaque.push(child);
                }
            }
            // Enclosing calls cannot run before their own arguments. Keep
            // siblings conservative regardless of VM argument evaluation order.
            const stable=reads.filter(r=>opaque.every(c=>c.pos<=r.pos && r.end<=c.end));
            if(stable.length) {
                if(!used) {
                    const pos=parked.expression.pos+text.slice(parked.expression.pos,parked.expression.end).search(/\S/);
                    edits.push([pos,pos,"uwLastUnit47=UnitLastCreated();\n"]);
                    used=true;
                }
                for(const read of stable) edits.push([read.pos,read.end," uwLastUnit47"]);
            }
            if(barrier) parked=null;
        }
    }
    for(const [a,b,replacement] of edits.sort((x,y)=>y[0]-x[0])) {
        text=text.slice(0,a)+replacement+text.slice(b);
    }
    return edits.length ? text : null;
}
