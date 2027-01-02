function umsRawControlType(name) {
    return /^c_triggerControlType(Button|Label|CheckBox|Image)$/.test(name) ? name : undefined;
}

// Resolve the dialog parameter of a control created by an author helper.
// This is an ownership proof for LastCreated, never permission to replay the
// helper. Every path executes the same first constructor. The remaining
// operations must preserve its result, including both arms of conditionals.
function umsControlConstructors(declarations, tag, spell, call, sdkUI, hidden, placements) {
    const ready=new Map(), types=new Map(), targets=new Map();
    // Carry a type argument independently from the owner through wrappers.
    function kindOf(node, origins) {
        const expr=unwrap(node);
        if (tag(expr)!=="Identifier") return;
        const id=spell(expr);
        if (origins.has(id)) return origins.get(id)>=0 ? origins.get(id) : undefined;
        return umsUIConstants.has(id) ? id : undefined;
    }
    const pure=new Map([["PlayerGroupAll",0],["FixedToInt",1],["IntToFixed",1],
        ["DialogControlLastCreated",0],["DialogLastCreated",0]]);
    function safe(node,created) {
        const valid=child=>safe(child,created);
        if (!node) return true;
        switch (tag(node)) {
            case "Block": return node.statements.every(valid);
            case "IfStatement": return valid(node.expression) && valid(node.thenStatement) && valid(node.elseStatement);
            case "ExpressionStatement": return tag(node.expression)==="CallExpression" && valid(node.expression);
            case "ParenthesizedExpression": return valid(node.expression);
            case "BinaryExpression":
                return ["==","!=",">","<",">=","<=","&&","||","+","-","*"].includes(spell(node.operatorToken))
                    && valid(node.left) && valid(node.right);
            case "CallExpression": {
                const name=call(node);
                if ((!created && name==="DialogControlLastCreated") || hidden.has(name) || declarations.has(name)) return false;
                if (pure.get(name)===node.arguments.length) return node.arguments.every(valid);
                if (!sdkUI(node) || !/^(?:DialogControlSet|libNtve_gf_SetDialogItem)/.test(name) ||
                    call(node.arguments[0])!=="DialogControlLastCreated") return false;
                return node.arguments.every(valid);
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
            if (!fn?.body || hidden.has(cursor) || umsUIArities.has(cursor) || spell(fn.type)!=="void") return -1;
            ready.set(cursor,-1);
            const step=prefix(fn);
            if (!step || !step.expr.arguments.every(arg=>safe(arg,false)) ||
                !step.rest.every(stmt=>safe(stmt,true))) return -1;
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
            const kind=direct ? 1 : types.get(step.target);
            types.set(step.name,typeof kind==="number" ?
                kindOf(step.expr.arguments[kind],step.origins) : kind);
            targets.set(step.name,step.target);
            ready.set(step.name,index);
        }
        return ready.get(name);
    }
    return (expr,dependencies=null)=>{
        const name=call(expr), id=slot(name);
        if (id<0 || expr.arguments.length!==declarations.get(name).parameters.length) return null;
        // The flow linker needs all helper names, including cached inner
        // wrappers. A sibling library can invalidate any link in the chain.
        if(dependencies) {
            for(let at=name;at;at=targets.get(at)) dependencies.add(at);
        }
        const kind=types.get(name);
        const declared=typeof kind==="number" ? kindOf(expr.arguments[kind],new Map()) : kind;
        // A known frame class is evidence for diagnostics, not permission
        // to use a stock control codec on e.g. a model, portrait or panel.
        return {arg:unwrap(expr.arguments[id]),slot:id+1,declared,kind:umsRawControlType(declared)};
    };
}

// Opt-in inventory. A constructor location identifies a site within this
// source, never a saved handle, an iteration or a permission to replay code.
function umsDialogTrace(text) {
    const file=umsAnalysisFile("cursor.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const reads=[];
    const facts=umsWidgets(file,text,[],new Map(),new Map(),new Map(),reads);
    return JSON.stringify({reads,owners:facts.widgetOwners,publications:facts.dialogPublications});
}

function umsWidgets(file,text,lazy=[],stockRecipes=new Map(),stockWriters=new Map(),linked=new Map(),trace=null) {
    // Constructor provenance is diagnostic only. A declared type at allocation
    // cannot prove which handle survives a later LastCreated publication.
    const factoryOrigins=[];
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
    const placements=[], helperControls=[], unprovenGetters=[], literalSlots=[], widgetRetirements=[], localRetirements=[], widgetOwners=[], registrations=[], invalidWrites=new Set(), sentinels=[], written=new Set();
    const projectionRows = new Map();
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
    const defs=new Map(), hiddenCalls=new Set(), localNames=new Set(), scalarGlobals=new Set();
    const customWrites=[], duplicateGlobals=new Set(), declaredGlobals=new Set(), controlArrays=new Set();
    const scan=[file];
    while (scan.length) {
        const node=scan.pop();
        sdk_utils.forEachChild(node,c=>{scan.push(c);});
        if (node.name && ["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(node))) {
            const id=spell(node.name);
            hiddenCalls.add(id);
            if (node.parent!==file) localNames.add(id);
            else {
                if (declaredGlobals.has(id)) duplicateGlobals.add(id);
                declaredGlobals.add(id);
                if (tag(node)==="VariableDeclaration" && spell(node.type)==="int") scalarGlobals.add(id);
                if (tag(node)==="VariableDeclaration" && tag(node.type)==="ArrayType" &&
                    !node.initializer && spell(node.type.elementType)==="int") controlArrays.add(id);
            }
        }
        if (tag(node)==="BinaryExpression" && tag(node.operatorToken)==="EqualsToken" &&
            ["Identifier","ElementAccessExpression"].includes(tag(node.left)) && tag(node.right)==="CallExpression" &&
            (uiCreators.has(call(node.right)) || ["DialogLastCreated","DialogControlLastCreated"].includes(call(node.right))))
            customWrites.push(node);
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
    // A handwritten scalar or array can own the same native handles as an editor
    // global. Resolve declarations before recording uses, including earlier
    // callbacks. A local collision makes the entire spelling ambiguous.
    const extraGlobals=new Set();
    for (const assignment of customWrites) {
        const left=assignment.left;
        const indexed=tag(left)==="ElementAccessExpression";
        if(indexed && tag(left.expression)!=="Identifier") continue;
        const name=spell(indexed ? left.expression : left);
        if ((indexed ? controlArrays : scalarGlobals).has(name) && !duplicateGlobals.has(name) && !localNames.has(name) &&
            !defs.has(name) && sdkUI(assignment.right)) extraGlobals.add(name);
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
            if (tag(node)==="CallExpression") {
                const child=call(node);
                if (umsHandoffReads.has(child)) {
                    if (defs.has(child) || hiddenCalls.has(child) ||
                        node.arguments.length!==umsHandoffReads.get(child)) return false;
                } else if (!preservesLast(child)) return false;
            }
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        stable.set(name,true);
        return true;
    }
    // Recognize a private, lazily initialized trigger. No other reader
    // may replace, destroy, subscribe or dispatch the handle. This proof
    // applies only to dialog identity, never to replaying the callback.
    const dispatches=new Map();
    function privateWorker(name) {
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
        return callback;
    }
    function privateDispatch(name) {
        if (dispatches.has(name)) return dispatches.get(name);
        dispatches.set(name,false);
        const callback=privateWorker(name);
        if (!callback) return false;
        const body=defs.get(name).body.statements;
        const stack=[...body.slice(0,-2),callback.body];
        while (stack.length) {
            const node=stack.pop();
            if (tag(node)==="CallExpression" && !preservesLast(call(node)) &&
                !(sdkUI(node) && /^(DialogControlSet|libNtve_gf_SetDialogItem|DialogControlFadeTransparency$)/.test(call(node)))) return false;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        dispatches.set(name,true);
        return true;
    }
    // A verified setter has the same effect inside an ordinary helper.
    // The traversal still checks every argument and rejects opaque calls.
    function preservesWindowCall(node) {
        return sdkUI(node) && /^(?:DialogControlGetOffset[XY]|DialogControlCreate|DialogControlSet[A-Za-z0-9_]+|libNtve_gf_SetDialogItem[A-Za-z0-9_]+|DialogControlFadeTransparency|DialogSetSize|DialogSetVisible|DialogSetImage(?:Visible)?|DialogSetFullscreen|DialogSetTransparency|libNtve_gf_CreateDialogItem(?:Image|Label|Button|CheckBox)|libNtve_gf_SetDialogItem(?:Color|Style))$/.test(call(node));
    }
    const preservesWindow = new Map();
    // Setting a model can yield even though it never creates a window.
    // Only the literal non-waiting form preserves the engine cursor.
    function ownerNative(node) {
        const name=call(node);
        return umsOwnerNeutral.get(name)===node.arguments.length &&
            (name!=="PortraitSetModel" || tag(node.arguments[2])==="FalseKeyword");
    }
    function ownerHelper(name) {
        if(!defs.get(name)?.body || hiddenCalls.has(name)) return false;
        if(preservesWindow.has(name)) return preservesWindow.get(name);
        // Recursive or opaque calls cannot establish dominance. This cache
        // is separate from replay safety: a helper can write to a bank.
        preservesWindow.set(name,false);
        const stack=[defs.get(name).body];
        let safe=true;
        while(stack.length && safe) {
            const node=stack.pop();
            if(tag(node)==="CallExpression") {
                const child=call(node);
                safe=!!child && !hiddenCalls.has(child) && (defs.has(child)
                    ? ownerHelper(child)
                    : ownerNative(node) || preservesLast(child) || preservesWindowCall(node));
            }
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        preservesWindow.set(name,safe);
        return safe;
    }
    // Include loop back edges and branches even if a particular run skips them.
    const setupCalls=new Set(["PortraitLastCreated","PortraitGetTriggerControl","PortraitSetModel",
        "PortraitSetBorderVisible","PortraitSetRenderType","FixedToInt","IntToFixed"]);
    function keepsDialog(root,ownerTrace=false,foreign=null,publication=false) {
        const stack=[root];
        while (stack.length) {
            const a=stack.pop();
            const name=call(a);
            const setup=publication && setupCalls.has(name);
            if(setup && (defs.has(name) || hiddenCalls.has(name) || !ownerNative(a))) return false;
            const neutral=name && (umsDialogNeutral.get(name)===a.arguments.length ||
                setup || (ownerTrace && ownerNative(a))) &&
                !defs.has(name) && !hiddenCalls.has(name);
            if (tag(a)==="CallExpression" && !neutral && !(ownerTrace && ownerHelper(name)) && !preservesLast(name) && !controlParent(a) && !privateDispatch(name) && !preservesWindowCall(a)) {
                if (!foreign || !name || defs.has(name) || hiddenCalls.has(name) ||
                    tag(a.expression)!=="Identifier") return false;
                foreign.add(name+"/"+a.arguments.length);
            }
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
                if (!keepsDialog(list[j],false,null,true)) return false;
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
    const transferIndex=umsTransferIndex(file,tag,spell,call,defs,privateCallbacks);
    const candidates=[], unboundChildren=[], anonymousPlans=[], loopExits=[];
    function anonymousChildren(left) {
        const statement=left.parent.parent, list=statement.parent?.statements;
        if (!list) return;
        // A branch can leave an unnamed child even if it is not taken
        // in this execution. Check both arms before approving the family.
        function inspect(items) {
            for (const [i,stmt] of items.entries()) {
                if (tag(stmt)==="IfStatement") {
                    if (!keepsDialog(stmt.expression)) return false;
                    const arms=[stmt.thenStatement,stmt.elseStatement].filter(Boolean);
                    const safe=arms.map(arm=>inspect(tag(arm)==="Block" ? arm.statements : [arm]));
                    if (safe.includes(false)) return false;
                    continue;
                }
                const node=stmt.expression, name=call(node);
                if (!node || !keepsDialog(stmt)) return false;
                if (!(name==="DialogControlCreate" || /^libNtve_gf_CreateDialogItem/.test(name)) ||
                    !sdkUI(node) || call(node.arguments[0])!=="DialogLastCreated") continue;
                const next=items[i+1]?.expression;
                if (tag(next)==="BinaryExpression" && call(next.right)==="DialogControlLastCreated") continue;
                unboundChildren.push([path(left),name,node.expression.pos,containingFunction(node)]);
            }
            return true;
        }
        inspect(list.slice(list.indexOf(statement)+1));
    }
    const shadowedConstants=new Set();
    function argument(a) {
        const k=tag(a);
        if (["StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(k)) return spell(a);
        if (k==="PrefixUnaryExpression" && spell(a.operator)==="-" && tag(a.operand)==="NumericLiteral")
            return "-"+spell(a.operand);
        if (k==="Identifier" && /^c_(?:anchor(?:TopLeft|Top|TopRight|Left|Center|Right|BottomLeft|Bottom|BottomRight)|triggerImageType(?:None|Normal|Border|HorizontalBorder|EndCap|NineSlice|Circular)|triggerBlendMode(?:Normal|Multiply|Lighten|Darken|Add|Subtract|Alpha))$/.test(spell(a))) return spell(a);
        if (["Color","ColorWithAlpha","StringToText"].includes(call(a)) && !defs.has(call(a)) &&
            !hiddenCalls.has(call(a)) && a.arguments.length===({Color:3,ColorWithAlpha:4,StringToText:1})[call(a)]) {
            const args=a.arguments.map(argument);
            if (!args.includes(null)) return call(a)+"("+args.join(",")+")";
        }
        return null;
    }
    function recipe(left,create,child) {
        const fn=call(create);
        if (!sdkUI(create) || (child ? !/^libNtve_gf_CreateDialogItem(Image|Button|Label|CheckBox)$/.test(fn)
                                      : fn!=="DialogCreate")) return;
        if (tag(left)!=="ElementAccessExpression" || tag(left.argumentExpression)!=="Identifier"
            || path(left.expression).includes("[")) return;
        const parent=child ? create.arguments[0] : null;
        if (child && (tag(parent)!=="ElementAccessExpression" ||
            spell(parent.argumentExpression)!==spell(left.argumentExpression))) return;
        const args=create.arguments.slice(child?1:0).map(argument);
        // Mutable offsets and artwork have independent capture channels. Never
        // re-evaluate a caller's locals or array expression during reconstruction.
        if (!child) {
            for (const i of [3,4]) {
                if (args[i]===null && tag(create.arguments[i])==="Identifier")
                    args[i]=i===3 ? "@offsetX" : "@offsetY";
            }
        }
        if (fn==="libNtve_gf_CreateDialogItemImage" && args[6]===null &&
            localIndices(create.arguments[7]) && !path(create.arguments[7]).includes("?")) args[6]="@artwork";
        if (args.includes(null)) return;
        if (!child) {
            anonymousChildren(left);
            const anonymous=umsAnonymousSlots(left,file,{tag,spell,call,path,argument,sdkUI,keepsDialog,defs,hiddenCalls,privateCallbacks,transferIndex,loopExits});
            if (anonymous) anonymousPlans.push(anonymous);
        }
        candidates.push([path(left),child?path(parent):"",args,spell(left.argumentExpression),left.parent.parent.end,fn]);
    }
    const factorySites=[];
    function conditionalControls(stmt,id) {
        const sites=[];
        let labels=true;
        while (tag(stmt)==="IfStatement") {
            const body=stmt.thenStatement?.statements;
            if (body?.length!==1 || !sdkUI(body[0].expression) || !/^libNtve_gf_CreateDialogItem(?:Image|Label|Button|CheckBox)$/.test(call(body[0].expression))) return false;
            labels=labels && call(body[0].expression)==="libNtve_gf_CreateDialogItemLabel";
            sites.push(body[0].end);
            stmt=stmt.elseStatement;
            if (tag(stmt)==="Block" && stmt.statements.length===1) stmt=stmt.statements[0];
        }
        if (!sites.length) return false;
        if(stmt) {
            if(!labels || tag(stmt)!=="ExpressionStatement" || !sdkUI(stmt.expression) ||
               call(stmt.expression)!=="libNtve_gf_CreateDialogItemLabel") return false;
            sites.push(stmt.end);
        }
        factorySites.push(...sites.map(end=>[id,end]));
        return true;
    }
    // Tie a control to its actual dialog constructor. A LastCreated result
    // must not cross a branch, a yield or another unproven call.
    // A prior constructor is only a candidate after a foreign call.
    // Keep this separate from ownerOf: no static claim may use it.
    const cursorCandidates=[], cursorRequirements=[];
    const candidateMemo=new WeakMap();
    function candidateStep(stmt) {
        if(candidateMemo.has(stmt)) return candidateMemo.get(stmt);
        const stack=[stmt];
        let valid=true;
        while(stack.length && valid) {
            const node=stack.pop();
            if(tag(node)==="CallExpression") {
                const name=call(node);
                if(!name || hiddenCalls.has(name) || /^(DialogCreate|DialogDestroy|TriggerExecute|Wait)/.test(name) ||
                   (defs.has(name) && !ownerHelper(name))) valid=false;
            }
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        candidateMemo.set(stmt,valid);
        return valid;
    }
    function cursorCandidate(list,at,foreign) {
        while(at>=0) {
            for(let i=at-1;i>=0;i--) {
                const stmt=list[i], expr=stmt.expression;
                if(call(expr)==="DialogCreate" && sdkUI(expr)) return "#"+expr.pos;
                if(!candidateStep(stmt)) return null;
                if(!keepsDialog(stmt,true,foreign)) foreign.add("");
            }
            const outer=list[at]?.parent?.parent;
            if(!["IfStatement","WhileStatement","ForStatement"].includes(tag(outer)) ||
               tag(outer.parent)!=="Block" || !candidateStep(outer)) return null;
            if(!keepsDialog(outer,true,foreign)) foreign.add("");
            list=outer.parent.statements;
            at=list.indexOf(outer);
        }
        return null;
    }
    function ownerOf(list,at) {
        // A loop may create many controls under a single outer dialog.
        // Check the whole loop before ascending, including its back edge.
        while (at>=0) {
            for (let i=at-1;i>=0;i--) {
                const stmt=list[i], expr=stmt.expression;
                if ((call(expr)==="DialogCreate" && sdkUI(expr)) ||
                    (expr && !hiddenCalls.has(call(expr)) && preset.get(expr))) return "#"+expr.pos;
                if (!keepsDialog(stmt,true)) {
                    // A helper can publish its own window before returning.
                    // Use the inner allocation site, never the outer call ID.
                    const created=windowConstructor(stmt,true);
                    return created ? "#"+created.pos : "?";
                }
            }
            let outer=list[at]?.parent?.parent;
            if (tag(outer)==="IfStatement") {
                // Only conditions on the path into this arm run before its
                // first statement. Sibling arms and the suffix in this arm
                // cannot affect that read. A surrounding loop is still
                // checked in full below, including every arm on re-entry.
                for (;;) {
                    if (!keepsDialog(outer.expression,true)) return "?";
                    const prev=outer.parent;
                    if (tag(prev)!=="IfStatement" || prev.elseStatement!==outer) break;
                    outer=prev;
                }
            } else if (!["WhileStatement","ForStatement"].includes(tag(outer)) ||
                       !keepsDialog(outer,true)) return "?";
            if (tag(outer.parent)!=="Block") return "?";
            list=outer.parent.statements;
            at=list.indexOf(outer);
        }
        return "?";
    }
    // Both the direct-result and the LastCreated form must use the same
    // window cursor. A computed destination or argument can create another
    // dialog before the getter runs, even inside a single statement.
    function dialogRead(node) {
        if(call(node)!=="DialogLastCreated" || !sdkUI(node)) return "?";
        const outer=node.parent;
        const use=tag(outer)==="CallExpression" ? outer : node;
        if(use!==node && (use.arguments[0]!==node || tag(use.expression)!=="Identifier" ||
            !use.arguments.slice(1).every(arg=>keepsDialog(arg,true)))) return "?";
        let stmt=use.parent;
        if(tag(stmt)==="BinaryExpression") {
            if(tag(stmt.operatorToken)!=="EqualsToken" || stmt.right!==use ||
                path(stmt.left).includes("?") || !keepsDialog(stmt.left,true)) return "?";
            stmt=stmt.parent;
        }
        if(tag(stmt)!=="ExpressionStatement" || tag(stmt.parent)!=="Block") return "?";
        const list=stmt.parent.statements;
        return ownerOf(list,list.indexOf(stmt));
    }
    // Keep an explicit index projection, not just the erased path. Only an
    // adjacent handoff can use the constructor's local index without having
    // to prove that intervening statements preserved its value.
    const cellRanges=[], rawKinds=[], dialogAliases=[], dialogSlots=[], aliasOf=umsDialogAliases(tag,spell,call,sdkUI,ownerOf);
    const parameterOwner=umsParameterOwners(file,{tag,spell,path,localIndices,defs,hiddenCalls,localNames});
    const parameterOwners=[];
    const ownerIndices=[], liveWindows=[], badLiveWindows=new Set();
    function localIndices(node) {
        const indices=[];
        while (tag(node)==="ElementAccessExpression" || tag(node)==="PropertyAccessExpression") {
            if (tag(node)==="ElementAccessExpression") {
                if (tag(node.argumentExpression)!=="Identifier") return null;
                indices.unshift(spell(node.argumentExpression));
            }
            node=node.expression;
        }
        return tag(node)==="Identifier" ? indices : null;
    }
    // A named window array and its child may use the same local cursor
    // across stock decoration calls. No writes, alias handoffs, or unknown
    // argument effects can intervene between reading and publishing it.
    function keepsControlAxis(statement) {
        const expr=statement.expression;
        if (tag(statement)!=="ExpressionStatement" || !sdkUI(expr) ||
            !/^(DialogControlSet|libNtve_gf_SetDialogItem)/.test(call(expr))) return false;
        const [item,...pending]=expr.arguments;
        if (call(item)!=="DialogControlLastCreated" || !sdkUI(item)) return false;
        while (pending.length) {
            const node=pending.pop();
            if (tag(node)==="CallExpression") {
                const name=call(node);
                const count=umsHandoffReads.get(name) ?? umsControlArguments.get(name);
                if (count!==node.arguments.length || defs.has(name) || hiddenCalls.has(name)) return false;
                pending.push(...node.arguments);
            } else if (tag(node)==="ElementAccessExpression") {
                pending.push(node.expression,node.argumentExpression);
            } else if (tag(node)==="PropertyAccessExpression") {
                pending.push(node.expression);
            } else if (!["NumericLiteral","StringLiteral","Identifier","TrueKeyword","FalseKeyword"].includes(tag(node))) {
                return false;
            }
        }
        return true;
    }
    function projection(lhs, parent, stableAxes, fixed=false) {
        // Constant indices cannot drift during intervening stock setters.
        // Keep them as strings, distinct from numeric child-axis ordinals.
        const literal=fixed && localIndices(lhs)?.length===0 && claimIndices(parent);
        if(literal && literal.every(n=>/^(0|[1-9][0-9]{0,8})$/.test(n))) return literal;
        // A literal child column still occupies an axis, but cannot select a
        // dynamic window. Reject repeated cursors, not repeated constants.
        const child=claimIndices(lhs), host=localIndices(parent);
        if (!stableAxes || !child || !host || !host.length) return null;
        const cursors=child.filter(axis=>!/^\d+$/.test(axis));
        if (new Set(cursors).size!==cursors.length) return null;
        // Locals cannot be changed by a nested author call in a later
        // constructor argument. A global loop cursor does not have that guarantee.
        let fn=lhs;
        while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if (!fn?.body) return null;
        const locals=[...fn.parameters,...fn.body.statements.filter(s=>tag(s)==="VariableDeclaration")];
        if (!host.every(name=>locals.some(v=>spell(v.type)==="int" && spell(v.name)===name))) return null;
        const axes=host.map(name=>child.indexOf(name));
        return axes.includes(-1) ? null : axes;
    }
    // A window builder may decorate its dialog before the caller stores it.
    // This only establishes the origin for owner checks. Never replay the helper.
    function windowHandoff(n) {
        const list=n.parent?.parent?.statements;
        if (!list || !sdkUI(n.right)) return null;
        let j=list.indexOf(n.parent)-1;
        const prior=list[j]?.expression;
        if (tag(prior)==="BinaryExpression" && tag(prior.operatorToken)==="EqualsToken" &&
            call(prior.right)==="DialogControlLastCreated" && sdkUI(prior.right) &&
            claimIndices(prior.left)) j--;
        return windowConstructor(list[j],false) ? "#"+list[j].expression.pos : null;
    }
    // A caller-side assignment identifies a specific invocation. An implicit
    // child instead needs a named global written by the builder itself.
    function windowConstructor(statement,requirePublication) {
        if (tag(statement)!=="ExpressionStatement") return null;
        const expr=statement.expression, name=call(expr), fn=defs.get(name);
        if (!fn || spell(fn.type)!=="void" || hiddenCalls.has(name) || fn.parameters.length!==expr.arguments.length)
            return null;
        const body=fn.body.statements, first=body[0]?.expression;
        if (tag(body[0])!=="ExpressionStatement" || call(first)!=="DialogCreate" || !sdkUI(first)) return null;
        let published=false;
        for (const stmt of body.slice(1)) {
            if (tag(stmt)!=="ExpressionStatement" || !keepsDialog(stmt)) return null;
            const assign=stmt.expression;
            if (tag(assign)==="BinaryExpression" && tag(assign.operatorToken)==="EqualsToken" &&
                tag(assign.left)==="Identifier" && /^(?:lib\w+_)?gv_/.test(spell(assign.left)) &&
                call(assign.right)==="DialogLastCreated" && sdkUI(assign.right)) published=true;
        }
        return !requirePublication || published ? first : null;
    }
    const unsafeScalar=new Set(), unsafeNative=new Set(), scalarEscapes=[];
    // A window can be the reference frame for several other windows.
    // Keep it escaped for ordinary consumers. Only the stamped dialog
    // planner can prove that every use has a corresponding deferred link.
    const relativeReads=new Map();
    const artworkBorrow=umsLocalArtworkBorrow({tag,spell,call,sdkUI,defs,hiddenCalls});
    const panelCandidates=[];
    const claimSlots=[], assignmentAxes=[], dialogPublications=[], buttonTransfers=[], panelSites=[], panelShells=[], panelRoots=[];
    const cursorBlocks=new Map();
    function panelSite(list,i,create,assignment,id) {
        if(!sdkUI(create)) return;
        if(call(create)==="DialogControlCreate" && tag(create.arguments[0])==="Identifier" &&
           spell(create.arguments[1])==="c_triggerControlTypePanel" &&
           !shadowedConstants.has("c_triggerControlTypePanel") && tag(assignment.left)==="ElementAccessExpression" &&
           tag(assignment.left.expression)==="Identifier" && tag(assignment.left.argumentExpression)==="Identifier") {
            const shell=umsPanelShell(create,id,{tag,spell,call,sdkUI,defs,hiddenCalls,shadowedConstants});
            if(shell) {
                panelShells.push(shell);
                panelCandidates.push([create,assignment]);
            }
            panelRoots.push([id,spell(create.arguments[0]),assignment.right.expression.pos,
                assignment.parent.parent.pos,spell(assignment.left.argumentExpression)]);
        }
        const raw=call(create)==="DialogControlCreateInPanel";
        if(!raw && call(create)!=="DialogControlCreateInPanelFromTemplate") return;
        const [host,type,layout]=create.arguments, kind=spell(type);
        if(!["c_triggerControlTypeImage","c_triggerControlTypeLabel"].includes(kind) ||
           shadowedConstants.has(kind) || (!raw && (tag(layout)!=="StringLiteral" || spell(layout)==='""'))) return;
        let owner=host;
        if(call(host)==="DialogControlLastCreated" && sdkUI(host)) {
            const prev=list[i-1]?.expression;
            if(tag(prev)!=="BinaryExpression" || spell(prev.operatorToken)!=="=" ||
               call(prev.right)!=="DialogControlLastCreated" || !sdkUI(prev.right)) return;
            owner=prev.left;
        }
        // A template can depend on the exact panel cell and its lifetime.
        // Match only the same simple subscript, without executing it twice.
        const axes=claimIndices(assignment.left), parents=claimIndices(owner);
        if(!axes || !parents || axes.length>2 || parents.length!==1 ||
           (axes.length===2 && !/^(0|[1-9]\d*)$/.test(axes[1])) ||
           axes[0]!==parents[0] || path(owner)===id || tag(owner)!=="ElementAccessExpression" ||
           tag(owner.expression)!=="Identifier" || tag(assignment.left)!=="ElementAccessExpression" ||
           tag(axes.length===2 ? assignment.left.expression?.expression : assignment.left.expression)!=="Identifier") return;
        // Reserve the empty layout for native creation. Empty author templates
        // were rejected above and cannot be replayed as raw children.
        panelSites.push([id,path(owner),kind,raw?'""':spell(layout),assignment.right.expression.pos,create.pos,assignment.parent.parent.pos,axes]);
    }
    function claimIndices(lhs, allowMember=false) {
        const names=[];
        while (["ElementAccessExpression","PropertyAccessExpression"].includes(tag(lhs))) {
            if (tag(lhs)==="ElementAccessExpression") {
                const a=lhs.argumentExpression;
                // LastCreated does not mutate a record cursor. Reject calls,
                // increments and indexed expressions anywhere in the selector.
                let base=a;
                if (allowMember) while (tag(base)==="PropertyAccessExpression") base=base.expression;
                if (tag(base)!=="Identifier" && !(tag(a)==="NumericLiteral" && /^\d+$/.test(spell(a)))) return null;
                names.unshift(spell(a));
            }
            lhs=lhs.expression;
        }
        return names.length && tag(lhs)==="Identifier" ? names : null;
    }
    // A native return and a LastCreated assignment have different syntax
    // but the same lifecycle once the handle has a single named destination.
    function stockType(expr) {
        if (!sdkUI(expr)) return;
        const args=expr.arguments;
        switch (call(expr)) {
            case "DialogControlCreate": return umsRawControlType(spell(args[1]));
            // NativeLib always allocates a Label. Writeout settings now
            // travel with the caption in the typed property journal.
            case "libNtve_gf_CreateDialogItemLabel": return "c_triggerControlTypeLabel";
            // The constructor records non-empty hover artwork per seat.
            // Never evaluate the source texture expression during rollback.
            case "libNtve_gf_CreateDialogItemButton": return "c_triggerControlTypeButton";
            case "libNtve_gf_CreateDialogItemCheckBox": return "c_triggerControlTypeCheckBox";
            case "libNtve_gf_CreateDialogItemImage": return "c_triggerControlTypeImage";
        }
    }
    const replacedControls=[];
    const retirement=umsControlReplacements({tag,spell,call,sdkUI,defs,visibilityOnly,localIndices,stableArguments});
    const columnUpdate=umsColumnUpdates({tag,spell,call,defs,hiddenCalls,sdkUI,stockType,retirement});
    // A window handoff does not consume LastCreated for controls. Only
    // cross simple native statements whose arguments cannot export it.
    function journalOnly(node) {
        if (retirement.hidden(node)) return true;
        if (tag(node)==="BinaryExpression" && tag(node.operatorToken)==="EqualsToken")
            return claimIndices(node.left)!==null && call(node.right)==="DialogLastCreated" && sdkUI(node.right);
        if (!sdkUI(node)) return false;
        const literal=v=>["TrueKeyword","FalseKeyword","NumericLiteral"].includes(tag(v));
        const plain=v=>literal(v) || tag(v)==="Identifier" || claimIndices(v)!==null;
        const [item,group,...values]=node.arguments;
        const name=call(node);
        if (name==="DialogCreate") return node.arguments.every(v=>plain(v) ||
            (tag(v)==="PrefixUnaryExpression" && tag(v.operand)==="NumericLiteral"));
        if (name==="DialogSetImageVisible") return plain(item) && literal(group);
        if (name==="DialogSetTitle") return plain(item) && call(group)==="StringExternal" &&
            group.arguments.length===1 && tag(group.arguments[0])==="StringLiteral" &&
            !defs.has("StringExternal") && !hiddenCalls.has("StringExternal");
        if (!["DialogControlFadeTransparency","DialogControlSetFullDialog",
            "DialogControlSetVisible","DialogControlSetEnabled","DialogSetVisible"].includes(name)) return false;
        const getter=name==="DialogSetVisible" ? "DialogLastCreated" : "DialogControlLastCreated";
        return (claimIndices(item)!==null || (call(item)===getter && sdkUI(item))) &&
            ((call(group)==="PlayerGroupAll" && !group.arguments.length) ||
             (call(group)==="PlayerGroupSingle" && group.arguments.length===1 && plain(group.arguments[0]))) &&
            !defs.has(call(group)) && !hiddenCalls.has(call(group)) && values.every(literal);
    }
    function stableArguments(expr) {
        const stack=[...expr.arguments];
        while (stack.length) {
            const node=stack.pop(), type=tag(node);
            if (type==="BinaryExpression" && !["==","!=","<",">","<=",">=","&&","||","+","-","*","/","%"]
                .includes(spell(node.operatorToken))) return false;
            if (type==="PostfixUnaryExpression" || (type==="PrefixUnaryExpression" &&
                /^[+-]{2}/.test(spell(node)))) return false;
            sdk_utils.forEachChild(node,child=>{stack.push(child);});
        }
        return true;
    }
    // Resolve a LastCreated window through its indexed handoff only inside
    // the same straight-line block. The ordinary owner proof already ruled
    // out calls that change the window. Also rule out cursor changes here.
    // These setters borrow the current control. They neither publish a
    // different parent nor write the local loop cursor. Keep this proof
    // separate from the property journal and from general call purity.
    function keepsWindowAxis(expr) {
        if (journalOnly(expr)) return true;
        // A per-player progress update can sit between a window handoff
        // and the labels that still refer to that window via LastCreated.
        if (sdkUI(expr) && ["DialogControlSetPosition","DialogControlSetSize",
            "libNtve_gf_SetDialogItemMinimumValue","libNtve_gf_SetDialogItemMaximumValue",
            "libNtve_gf_SetDialogItemCurrentValue"].includes(call(expr))) {
            const [item,...args]=expr.arguments;
            const group=call(expr).startsWith("libNtve_") ? args.pop() : args.shift();
            const audience=(call(group)==="PlayerGroupAll" && !group.arguments.length) ||
                (call(group)==="PlayerGroupSingle" && group.arguments.length===1 &&
                 ["NumericLiteral","Identifier"].includes(tag(group.arguments[0])));
            return audience && !defs.has(call(group)) && !hiddenCalls.has(call(group)) &&
                call(item)==="DialogControlLastCreated" && sdkUI(item) &&
                args.every(arg=>["NumericLiteral","Identifier"].includes(tag(arg)));
        }
        if (!sdkUI(expr) || !["libNtve_gf_SetDialogItemStyle",
                "libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemImage",
                "libNtve_gf_SetDialogItemImageType","libNtve_gf_SetDialogItemColor",
                "libNtve_gf_SetDialogItemTooltip"].includes(call(expr))) return false;
        const [item,value,group]=expr.arguments;
        return expr.arguments.length===3 && call(item)==="DialogControlLastCreated" &&
            sdkUI(item) && call(group)==="PlayerGroupAll" && !group.arguments.length &&
            !defs.has(call(group)) && !hiddenCalls.has(call(group)) &&
            stableArguments(expr) && safeArguments([value]);
    }
    // A branch may populate a list or another control under the same
    // window. Scan both arms, including nested loops and update clauses.
    // The local integer indices are not writable through a Galaxy value call.
    function branchPreservesAxis(stmt,lhs) {
        const slots=localIndices(lhs);
        if (!slots?.length || !keepsDialog(stmt,true)) return false;
        const stack=[stmt];
        while(stack.length) {
            const node=stack.pop(), kind=tag(node);
            if(kind==="CallExpression" && ["DialogLastCreated","DialogCreate"].includes(call(node))) {
                if(call(node)==="DialogCreate" || node.parent.arguments?.[0]!==node ||
                   !sdkUI(node.parent) || !(stockType(node.parent) || call(node.parent)==="DialogControlCreate")) return false;
            }
            if(kind==="BinaryExpression" && /^(?:=|[+*/%&|^-]=|<<=|>>=)$/.test(spell(node.operatorToken))) {
                const publishesControl=spell(node.operatorToken)==="=" && claimIndices(node.left) &&
                    call(node.right)==="DialogControlLastCreated" && sdkUI(node.right);
                if(!publishesControl && (tag(node.left)!=="Identifier" || slots.includes(spell(node.left)))) return false;
            }
            if(kind==="PostfixUnaryExpression" || (kind==="PrefixUnaryExpression" &&
                /^[+-]{2}/.test(spell(node))) || kind==="VariableDeclaration") return false;
            sdk_utils.forEachChild(node,child=>{stack.push(child);});
        }
        return true;
    }
    function windowAxis(list,at,site,lhs) {
        if (!site.startsWith("#") || at<0 || (tag(list[at])!=="IfStatement" && !stableArguments(list[at].expression))) return null;
        // An arm can inherit the window that precedes the condition.
        // Check both arms, including the condition and loop back edges.
        const branch=list[at]?.parent?.parent;
        if(tag(branch)==="IfStatement" && tag(branch.parent)==="Block" &&
           branchPreservesAxis(branch,lhs)) {
            const outer=branch.parent.statements;
            return windowAxis(outer,outer.indexOf(branch),site,lhs);
        }
        let target=null;
        for (let i=at-1;i>=0;i--) {
            const stmt=list[i], expr=stmt.expression;
            if (!target && tag(stmt)==="IfStatement" && branchPreservesAxis(stmt,lhs)) continue;
            if (tag(stmt)!=="ExpressionStatement") return null;
            if ("#"+expr.pos===site) return target;
            if (tag(expr)==="BinaryExpression" && tag(expr.operatorToken)==="EqualsToken" &&
                call(expr.right)==="DialogLastCreated" && sdkUI(expr.right)) {
                if (target || !localIndices(expr.left)?.length) return null;
                const axes=projection(lhs,expr.left,true);
                if (!axes) return null;
                target={parent:path(expr.left),axes};
                continue;
            }
            if (!target && !keepsWindowAxis(expr) && !(tag(expr)==="BinaryExpression" &&
                tag(expr.operatorToken)==="EqualsToken" && claimIndices(expr.left) &&
                call(expr.right)==="DialogControlLastCreated" && sdkUI(expr.right)) &&
                !(sdkUI(expr) && (stockType(expr) || (call(expr)==="DialogControlCreate" &&
                    spell(expr.arguments[1])==="c_triggerControlTypeProgressBar")) && stableArguments(expr))) return null;
        }
        return null;
    }
    const relativeControls=[], anchorUses=new Map(), selectionUses=new Map();
    const safeArguments=umsControlBoundary({tag,call,defs,hiddenCalls});
    // This traversal has its own proof cache. A bank wait in a terminal
    // loop must never qualify the helper as a safe constructor argument.
    const tailCalls=new Map([...umsControlArguments,...umsControlTail]);
    const independentTail=umsControlBoundary({tag,call,defs,hiddenCalls},tailCalls);
    const needsFrame=new Set();
    const claimTail=umsControlClaimTail({tag,spell,call,sdkUI,defs,hiddenCalls,shadowedConstants,
        path,claimIndices,localIndices,journalOnly});
    // Keep distinct objects even when a scalar is immediately overwritten.
    // Only cross plain stock constructors in the very same statement list.
    const scalarClaims=new Map();
    function overwrittenClaims() {
        const result=[];
        for (const [name,claims] of scalarClaims) {
            if (claims.length!==2 || shadows.has(name) || destroyed.has(name)) continue;
            const [a,b]=claims.sort((x,y)=>x.pos-y.pos);
            const block=a.parent.parent;
            if (block!==b.parent.parent || tag(block)!=="Block") continue;
            const decl=file.statements.filter(v=>tag(v)==="VariableDeclaration" &&
                spell(v.name)===name && spell(v.type)==="int" && !v.initializer);
            if (decl.length!==1 || decl[0].end>=a.pos) continue;
            const list=block.statements, start=list.indexOf(a.parent), end=list.indexOf(b.parent);
            if (start<1 || end<=start+1) continue;
            const plain=node=>{
                if (tag(node)==="Identifier") return spell(node)!==name;
                if (["TrueKeyword","FalseKeyword","StringLiteral","NumericLiteral"].includes(tag(node))) return true;
                const f=call(node);
                return !!f && !defs.has(f) && !hiddenCalls.has(f) &&
                    umsControlArguments.get(f)===node.arguments.length && node.arguments.every(plain);
            };
            const stock=stmt=>tag(stmt)==="ExpressionStatement" && stockType(stmt.expression) &&
                stmt.expression.arguments.every(plain);
            if (!stock(list[start-1]) || !list.slice(start+1,end).every(stock)) continue;
            result.push([name,decl[0].end,a.left.pos]);
        }
        return result;
    }
    const branchWrites=new WeakMap();
    const effects49=umsControlEffects({decorations:branchWrites,tag,spell,call,defs,sdkUI,hiddenCalls,artworkBorrow,shadowedConstants,containingFunction,visibilityOnly,borrowedReads});
    // A window allocation does not establish a new control cursor. Scan
    // through unrelated statements until a real control replaces it.
    const dispatchTail=umsDispatchTail(file,{tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
    const dispatchProofs=new Map(), flowCandidates=[];
    const cursorFlow=umsCursorFlow(file,{linked,controlParent,tag,spell,call,defs,hiddenCalls,stockType,sdkUI,localNames,shadowedConstants});
    function deferFlow(list,end,n,kind,creator) {
        const axes=claimIndices(n.left);
        // The player iterator is read once by the original assignment.
        // Leave axes null so no later pass treats it as a replayable index.
        const arg=n.left.argumentExpression, getter=call(arg);
        const loopCell=tag(n.left)==="ElementAccessExpression" && tag(n.left.expression)==="Identifier" &&
            ["PlayerGroupLoopCurrent","PlayerGroupLoopCurrentDeprecated"].includes(getter) &&
            umsControlArguments.get(getter)===0 && !arg.arguments.length && !defs.has(getter) && !hiddenCalls.has(getter);
        if((!axes && !loopCell && !/^[a-zA-Z_]\w*(?:\.\w+)*$/.test(path(n.left))) ||
           !["c_triggerControlTypeButton","c_triggerControlTypeLabel","c_triggerControlTypeImage"].includes(kind)) return;
        flowCandidates.push([[widgetOwners.length,kind,axes,creator.pos],list,end]);
    }
    const cursorExit=umsCursorExit({tag,spell,call,defs,hiddenCalls,scalarGlobals,localNames,sdkUI,stockType,safeArguments,claimIndices,path,shadowedConstants});
    // A worker that only animates an explicit handle may sleep between
    // moves. This does not authorize replay or a caller-side suspension.
    function motionWorker(expr) {
        const name=call(expr), worker=privateWorker(name);
        if(!worker || expr.arguments.length || defs.get(name).parameters.length) return;
        const body=defs.get(name).body.statements;
        if(body.length!==2 || tag(body[0])!=="IfStatement") return;
        const id=spell(body[1].expression.arguments[0]), callback=privateCallbacks.get(id);
        if(hiddenCalls.has(callback) || tag(body[0].expression)!=="BinaryExpression" ||
           spell(body[0].expression.left)!==id) return;
        let moves=0, ticks=0;
        const safe=umsEveryNode(worker.body,n=>{
            if(tag(n)!=="CallExpression") return true;
            const action=call(n);
            if(!action || defs.has(action) || hiddenCalls.has(action)) return false;
            if(action==="Wait") {
                if(n.arguments.length!==2 || tag(n.arguments[0])!=="NumericLiteral" ||
                   spell(n.arguments[1])!=="c_timeGame" || shadowedConstants.has("c_timeGame")) return false;
                ticks++;
                return true;
            }
            if(action==="DialogControlSetPosition" && sdkUI(n) &&
               (tag(n.arguments[0])==="Identifier" || claimIndices(n.arguments[0]))) {
                moves++;
                return true;
            }
            return umsControlArguments.get(action)===n.arguments.length && action!=="DialogLastCreated";
        });
        if(safe && moves && ticks) return [name,id,callback];
    }
    // A wait may invalidate LastCreated. Only accept the sequence when
    // every fade names its own target and a fresh creation ends the borrow.
    function namedFadeRun(list,start,site) {
        const dependencies=new Set();
        let fades=0;
        for(let i=start;i<list.length;i++) {
            if(tag(list[i])!=="ExpressionStatement") return false;
            const e=list[i].expression, name=call(e);
            if(name==="DialogControlFadeTransparency" && sdkUI(e)) {
                const [target,group,duration,opacity]=e.arguments;
                if(!claimIndices(target) || call(group)!=="PlayerGroupAll" || group.arguments.length ||
                   defs.has("PlayerGroupAll") || hiddenCalls.has("PlayerGroupAll") ||
                   tag(duration)!=="NumericLiteral" || tag(opacity)!=="NumericLiteral") return false;
                fades++;
            } else if(name && i===start && i+1<list.length &&
                      tag(list[i+1])==="ExpressionStatement" && stockType(list[i+1].expression) &&
                      safeArguments(list[i+1].expression.arguments) && privateWorker(name) && !privateDispatch(name)) {
                const symbols=motionWorker(e);
                if(!symbols) return false;
                dispatchProofs.set(site,symbols);
                return true;
            } else if(name && privateDispatch(name)) {
                // A helper that preserves the cursor can still READ it. Check
                // the worker and wrapper independently of the ownership proof.
                const fn=defs.get(name), body=fn.body.statements;
                const id=spell(body.at(-1).expression.arguments[0]);
                const callback=privateCallbacks.get(id);
                const guard=body.at(-2);
                if(tag(guard)!=="IfStatement" || tag(guard.expression)!=="BinaryExpression" ||
                   spell(guard.expression.left)!==id ||
                   fn.parameters.length!==e.arguments.length || !safeArguments(e.arguments) ||
                   hiddenCalls.has(callback)) return false;
                const stack=[...body.slice(0,-2),defs.get(callback).body];
                while(stack.length) {
                    const node=stack.pop();
                    if(tag(node)==="CallExpression") {
                        const action=call(node);
                        if(!sdkUI(node) || !["DialogControlFadeTransparency","DialogControlSetPosition"].includes(action) ||
                           !claimIndices(node.arguments[0]) || !safeArguments(node.arguments)) return false;
                        if(action==="DialogControlFadeTransparency") fades++;
                        continue;
                    }
                    sdk_utils.forEachChild(node,c=>{stack.push(c);});
                }
                for(const symbol of [name,id,callback]) dependencies.add(symbol);
            } else if(name==="Wait" && !defs.has(name) && !hiddenCalls.has(name)) {
                if(e.arguments.length!==2 || tag(e.arguments[0])!=="NumericLiteral" ||
                   spell(e.arguments[1])!=="c_timeGame" || shadowedConstants.has("c_timeGame")) return false;
            } else {
                if(!fades || !name || !stockType(e) || !safeArguments(e.arguments)) return false;
                if(dependencies.size) dispatchProofs.set(site,[...dependencies]);
                return true;
            }
        }
        return false;
    }
    // A named anchor is only read. The target still needs an independent
    // placement proof, especially when it belongs to a different window.
    const namedHostReads=new Set(), namedAnchors=[], siblingReads=new Set();
    function sameSibling(e,anchors) {
        if(call(e)!=="DialogControlSetPositionRelative" || !sdkUI(e) || anchors.size!==1) return false;
        const [item,group,a,ref,b,x,y]=e.arguments;
        const [previous]=anchors;
        return localIndices(ref)?.length===0 && localIndices(item)?.length===0 &&
            spell(ref)===spell(previous) && spell(ref)!==spell(item) &&
            call(group)==="PlayerGroupAll" && !group.arguments.length &&
            !defs.has("PlayerGroupAll") && !hiddenCalls.has("PlayerGroupAll") &&
            [a,b,x,y].every(v=>["Identifier","NumericLiteral"].includes(tag(v)));
    }
    function readsNamedHost(stmt,host) {
        const e=stmt.expression;
        if(tag(stmt)!=="ExpressionStatement" || call(e)!=="DialogControlSetPositionRelative" ||
           !sdkUI(e) || e.arguments.length!==7) return false;
        const [item,group,a,ref,b,x,y]=e.arguments;
        const indices=claimIndices(host), target=claimIndices(item);
        return indices && target && indices.join()===target.join() &&
            path(item)!==path(host) && spell(ref)===spell(host) &&
            (tag(group)==="Identifier" || localIndices(group)?.length===0) &&
            [a,b,x,y].every(v=>["Identifier","NumericLiteral"].includes(tag(v)));
    }
    function closedControlTail(list,start,top) {
        for(let i=start;i<list.length;i++) {
            const stmt=list[i], e=stmt.expression;
            if(tag(stmt)!=="ExpressionStatement") return false;
            // The next native creation takes over LastCreated even for
            // types outside our property journal. Inspect its arguments
            // first, since they still see the previous cursor.
            if(call(e)==="DialogControlCreate" && sdkUI(e) && e.arguments.length===2 &&
               tag(e.arguments[1])==="Identifier" && !shadowedConstants.has(spell(e.arguments[1])) &&
               ["c_triggerControlTypePulldown","c_triggerControlTypeListBox","c_triggerControlTypeEditBox"]
               .includes(spell(e.arguments[1]))) return safeArguments(e.arguments);
            if(call(e)==="IntLoopBegin")
                return umsLoopTakesCursor(list,i,{tag,spell,call,defs,hiddenCalls,stockType,controlParent,safeArguments});
            if(call(e) && (controlParent(e) || stockType(e))) return safeArguments(e.arguments);
            if(sdkUI(e) && ["DialogCreate","DialogSetVisible","DialogSetImageVisible",
                    "DialogSetFullscreen","DialogSetImage","DialogSetSize","DialogSetPosition","DialogSetPositionRelative"].includes(call(e))) {
                if(!safeArguments(e.arguments)) return false;
                continue;
            }
            // General arithmetic and index writes require the dedicated
            // sibling-step proof. Only a simple window handoff may pass here.
            if(tag(e)!=="BinaryExpression" || spell(e.operatorToken)!=="=" ||
               call(e.right)!=="DialogLastCreated" || !sdkUI(e.right)) return false;
            let target=e.left;
            const fixed=claimIndices(target);
            if(fixed && fixed.every(axis=>/^\d+$/.test(axis))) continue;
            while(tag(target)==="PropertyAccessExpression") target=target.expression;
            if(tag(target)!=="Identifier") return false;
        }
        // A nested block can fall through to a cursor read in its parent.
        return top;
    }
    const exclusiveSeats=umsExclusiveSeats({tag,spell,call,defs,hiddenCalls});
    // Keep EditBox out of the generic raw allocator. Only a registered
    // factory with the exact native type can use the edit-text getter.
    const editControls=[], editPositions=new Map(), listControls=[];
    const listExit=umsListExit({tag,spell,call,sdkUI,defs,hiddenCalls,safeArguments,
        shadowedConstants,cursorExit,dispatchTail});
    function recordEditor(n,creator,list,i) {
        const site=widgetOwners.length, at=list.indexOf(n.parent);
        if(at<=i || tag(n.parent.parent.parent)!=="FunctionDeclaration" ||
           shadowedConstants.has("c_triggerControlTypeEditBox") || path(n.left).includes("[")) return;
        const setters=new Set(["DialogControlSetPosition","DialogControlSetSize","libNtve_gf_SetDialogItemEditorValue"]);
        let end=i+1;
        for(;end<list.length;end++) {
            if(end===at) continue;
            const e=list[end].expression;
            if(!setters.has(call(e))) break;
            const args=e.arguments;
            if(!sdkUI(e) || call(args[0])!=="DialogControlLastCreated" || !sdkUI(args[0]) ||
               !safeArguments(args.slice(1))) return;
        }
        if(end<=at) return;
        effects49.factory(site,creator,n,end);
        const row=[site,"c_triggerControlTypeEditBox"];
        if(cursorExit(list,end,n.left,true)) {
            editControls.push(row);
            editPositions.set(site,creator.pos);
        }
        else flowCandidates.push([[...row,[],creator.pos],list,end]);
    }
    // A seat-local bar publishes its handle after initial visibility.
    // Prove the complete range and cursor handoff before emitting a raw codec.
    const seatMeters=[];
    function seatMeter(n,creator,list,at,shared=false) {
        const axes=localIndices(n.left);
        if(axes?.length!==1 || tag(n.left)!=="ElementAccessExpression" || !sdkUI(creator) ||
           call(creator)!=="DialogControlCreate" || call(creator.arguments[0])!=="DialogLastCreated" ||
           !sdkUI(creator.arguments[0]) || creator.arguments[0].arguments.length) return false;
        const start=list.indexOf(creator.parent);
        if(start<0 || start>=at) return false;
        const axis=spell(n.left.argumentExpression);
        // A shared window needs an explicit audience for each new bar.
        // Both setters must address the same freshly created control.
        if(shared && (at!==start+3 || tag(n.parent.parent.parent)!=="WhileStatement" ||
            exclusiveSeats.cursor(n.parent.parent.parent)!==axis)) return false;
        for(const stmt of list.slice(start+1,at)) {
            const e=stmt.expression;
            if(call(e)!=="DialogControlSetVisible" || !journalOnly(e) ||
               e.arguments.length!==3 || call(e.arguments[0])!=="DialogControlLastCreated" ||
               e.arguments[0].arguments.length) return false;
            const [,group,flag]=e.arguments;
            if(shared && (stmt===list[start+1]
                ? call(group)!=="PlayerGroupAll" || tag(flag)!=="FalseKeyword"
                : call(group)!=="PlayerGroupSingle" || spell(group.arguments[0])!==axis ||
                  tag(flag)!=="TrueKeyword")) return false;
        }
        const required=new Set(["DialogControlSetPosition","DialogControlSetSize",
            "libNtve_gf_SetDialogItemMinimumValue","libNtve_gf_SetDialogItemMaximumValue",
            "libNtve_gf_SetDialogItemCurrentValue"]);
        let end=at+1;
        for(;end<list.length;end++) {
            const e=list[end].expression;
            if(!required.has(call(e))) break;
            const arity=call(e)==="DialogControlSetPosition" ? 5 : call(e)==="DialogControlSetSize" ? 4 : 3;
            if(e.arguments.length!==arity) return false;
            const pg=call(e).startsWith("libNtve_") ? e.arguments.at(-1) : e.arguments[1];
            if(call(e.arguments[0])!=="DialogControlLastCreated" || e.arguments[0].arguments.length ||
                call(pg)!=="PlayerGroupSingle" || pg.arguments.length!==1 ||
                defs.has(call(pg)) || hiddenCalls.has(call(pg)) || spell(pg.arguments[0])!==axis) return false;
            // A plain read from the same player's numeric array cannot
            // replace either cursor. Reject calls, selectors and other seats.
            if(!keepsWindowAxis(e)) {
                const [target,value]=e.arguments;
                if(!call(e).startsWith("libNtve_") || !sdkUI(e) ||
                    call(target)!=="DialogControlLastCreated" || !sdkUI(target) ||
                    tag(value)!=="ElementAccessExpression" || tag(value.expression)!=="Identifier" ||
                    tag(value.argumentExpression)!=="Identifier" || spell(value.argumentExpression)!==axis) return false;
            }
            required.delete(call(e));
        }
        const next=list[end]?.expression;
        return !required.size && !!next && !!stockType(next) && safeArguments(next.arguments);
    }
    function scalarMeter(n,creator,list,at) {
        const start=list.indexOf(creator.parent);
        if(start<0 || start>=at || tag(n.left)!=="Identifier" || localNames.has(spell(n.left)) ||
           !stockType(list[at+1]?.expression) || !safeArguments(list[at+1].expression.arguments)) return false;
        const available=name=>!defs.has(name) && !hiddenCalls.has(name) && !shadowedConstants.has(name);
        const value=e=>umsControlValue(e,{tag,spell,call,defs,hiddenCalls});
        return umsMeterSetup(list,start,at,{tag,spell,call,available,value});
    }
    const retainedLabelSites=[],writerBands=[];
    function recordNative(n,kind,creator,scratch=null) {
        effects49.factory(widgetOwners.length,creator,n);
        const stmt=n.parent, list=stmt.parent?.statements;
        if (!kind || !list || stmt.expression!==n) return;
        const at=list.indexOf(stmt);
        if (at<0) return;
        if (tag(n.left)==="Identifier" && call(n.right)==="DialogControlLastCreated" && sdkUI(n.right)) {
            const field=spell(n.left);
            if (!scalarClaims.has(field)) scalarClaims.set(field,[]);
            scalarClaims.get(field).push(n);
        }
        if (kind==="c_triggerControlTypeProgressBar" && seatMeter(n,creator,list,at)) {
            seatMeters.push(widgetOwners.length);
            rawKinds.push([widgetOwners.length,kind,claimIndices(n.left),creator.pos]);
            return;
        }
        const range=umsCellRange(n.left,{tag,spell});
        if(range) cellRanges.push([widgetOwners.length,...range]);
        const band=umsWriterBand(n.left,{tag,spell});
        if(band) writerBands.push([widgetOwners.length,...band]);
        if(kind==="c_triggerControlTypeProgressBar" && range) {
            if(umsProgressTail(list,at,n.left,{tag,spell,call,sdkUI,defs,hiddenCalls}))
                rawKinds.push([widgetOwners.length,kind,claimIndices(n.left),creator.pos]);
            return;
        }
        const anchors=new Set();
        // A GUI action may place the new item before assigning its handle.
        // Include that edge in the same deferred placement proof.
        if (creator.parent!==n) {
            for(let j=at-1;j>=0 && list[j].expression!==creator;j--) {
                const prior=list[j];
                if (call(prior.expression)!=="DialogControlSetPositionRelative") continue;
                if (call(prior.expression.arguments[0])!=="DialogControlLastCreated" ||
                    claimTail([prior],0,n.left,anchors)!==1) return;
            }
        }
        // A proven replacement remains a replacement when its tail
        // needs the interprocedural cursor proof rather than a local one.
        if (columnUpdate(n,creator) || retirement.replacement(list,creator,n.left))
            replacedControls.push(widgetOwners.length);
        let end=claimTail(list,at+1,n.left,anchors);
        // A numeric sibling cursor may advance between the final anchor and
        // the next constructor. Do not treat it as a replayable UI setter.
        if (end+1<list.length && anchors.size && tag(list[end])==="ExpressionStatement" &&
            stockType(list[end+1].expression) && umsSiblingStep(list[end].expression,n.left,{tag,spell,claimIndices}))
            end++;
        if(end<list.length && tag(list[end])==="ExpressionStatement" &&
           sameSibling(list[end].expression,anchors) &&
           (end+1===list.length ? terminalSibling(stmt.parent.parent) :
            stockType(list[end+1].expression) && safeArguments(list[end+1].expression.arguments))) {
            siblingReads.add(list[end].expression);
            end++;
        }
        effects49.factory(widgetOwners.length,creator,n,end,scratch);
        // Only a named scalar handoff can own a subsequent alignment run.
        // Leave general raw allocation unchanged when its cursor is borrowed.
        const anchorStart=end;
        if(end===at+1 && call(n.right)==="DialogControlLastCreated" && sdkUI(n.right)) {
            end=effects49.anchorRun(list,end,n.left);
            if(end===anchorStart && end<list.length && readsNamedHost(list[end],n.left)) {
                namedHostReads.add(list[end].expression);
                end++;
            }
        }
        if(end>anchorStart && end===list.length-1 && tag(stmt.parent.parent)==="FunctionDeclaration" &&
           tag(list[end])==="ReturnStatement" && ["TrueKeyword","FalseKeyword"].includes(tag(list[end].expression)))
            end++;
        if (end<list.length && tag(list[end])==="ForStatement" &&
            tag(stmt.parent.parent)==="FunctionDeclaration" && tag(n.left)==="Identifier") {
            const tail=list.slice(end);
            if (!umsIndependentGrid(tail,{tag,spell,call,sdkUI,stockType,hiddenCalls,defs})) {
                if (independentTail(tail)) needsFrame.add(widgetOwners.length);
                else if ((anchors.size || !cursorExit(list,end,n.left,true)) && !scalarHandoff(list,end,n.left)) {
                    if(!anchors.size) deferFlow(list,end,n,kind,creator);
                    return;
                }
            }
        } else if (end<list.length) {
            const top=tag(stmt.parent.parent)==="FunctionDeclaration";
            if (!closedControlTail(list,end,top) && !namedFadeRun(list,end,widgetOwners.length) && (anchors.size || !cursorExit(list,end,n.left,top,at))) {
                const fixedCell=claimIndices(n.left)?.every(axis=>/^\d+$/.test(axis));
                const proof=top && !anchors.size && dispatchTail(list,end,tag(n.left)==="Identifier",
                    tag(n.left)==="PropertyAccessExpression" && !path(n.left).includes("["),fixedCell);
                if(proof) dispatchProofs.set(widgetOwners.length,proof);
                else if(!(top && scalarHandoff(list,end,n.left)) && !indexedWindowHandoff(list,end,n.left,at+1)) {
                    if(!anchors.size) deferFlow(list,end,n,kind,creator);
                    return;
                }
            }
        }
        if(kind==="c_triggerControlTypeLabel") retainedLabelSites.push([widgetOwners.length,n,creator]);
        if(kind==="c_triggerControlTypeButton") exclusiveSeats.record(widgetOwners.length,n,creator);
        for (const host of anchors) {
            relativeControls.push([widgetOwners.length,path(host)]);
            anchorUses.set(host,widgetOwners.length);
        }
        rawKinds.push([widgetOwners.length,kind,claimIndices(n.left),creator.pos]);
    }
    const callerOwners=[];
    let callerDialog,captionExit;
    function callers() {
        if(!callerDialog) callerDialog=umsCallerDialog(file,{tag,spell,call,defs,hiddenCalls,keepsDialog,ownerOf});
        return callerDialog;
    }
    function indexedWindowHandoff(list,end,ref,afterPublication) {
        // A new window does not consume the old control cursor. A void
        // builder can do so if its first allocation dominates every exit.
        // claimTail has already checked the two journal statements.
        const axes=claimIndices(ref), head=list[end-2], slot=list[end-1], next=list[end];
        if(!axes) {
            // A plain scalar or record member has no mutable selectors.
            // Reuse only the guaranteed allocation proof, never the indexed
            // handoff paths (their axis checks would be vacuously true).
            let root=ref;
            while(tag(root)==="PropertyAccessExpression") root=root.expression;
            if(tag(root)!=="Identifier") return false;
            if(!captionExit) captionExit=umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
            return captionExit.grid(list,afterPublication,[],controlParent);
        }
        if(axes.length===1 && !shadowedConstants.has("c_timeGame") && localIndices(ref)?.length===1) {
            if(!captionExit) captionExit=umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
            if(captionExit.loopExit(list,end,axes[0],file)) return true;
        }
        // Literal slots cannot move while the suffix runs. A synchronous
        // helper must still replace the cursor before any possible read.
        if(axes.every(axis=>/^\d+$/.test(axis))) {
            if(!captionExit) captionExit=umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
            if(captionExit(list.slice(end),list.slice(0,end))) return true;
        }
        // claimTail may already have consumed every setup assignment.
        // Recover the contiguous local seeds without crossing publication.
        let seed=end;
        while(seed>afterPublication) {
            const prev=list[seed-1], expr=prev.expression;
            if(tag(prev)!=="ExpressionStatement" || tag(expr)!=="BinaryExpression" ||
               tag(expr.operatorToken)!=="EqualsToken" || tag(expr.left)!=="Identifier") break;
            seed--;
        }
        if(tag(list[seed])==="ExpressionStatement" && tag(list[seed].expression)==="BinaryExpression") {
            if(!captionExit) captionExit=umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
            if(captionExit.grid(list,seed,axes,controlParent)) return true;
        }
        // A conditional update to existing items can precede the next
        // constructor. Require both the window axis and control cursor.
        if(tag(next)==="IfStatement" && end+1<list.length &&
           tag(list[end+1])==="ExpressionStatement" && stockType(list[end+1].expression) &&
           branchPreservesAxis(next,ref)) {
            if(!captionExit) captionExit=umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
            return captionExit([next,list[end+1]]);
        }
        if(!head || !next || ![head,slot,next].every(s=>tag(s)==="ExpressionStatement")) return false;
        const create=head.expression, bind=slot.expression, invoke=next.expression;
        if(call(create)!=="DialogCreate" || !journalOnly(create) ||
           tag(bind)!=="BinaryExpression" || !journalOnly(bind) ||
           claimIndices(bind.left)?.join()!==axes.join() || tag(invoke)!=="CallExpression") return false;
        const fn=defs.get(call(invoke));
        if(!fn?.body || spell(fn.type)!=="void" || fn.parameters.length!==invoke.arguments.length ||
           !fn.parameters.every(p=>spell(p.type)==="int") ||
           !invoke.arguments.every(a=>tag(a)==="Identifier" || claimIndices(a))) return false;
        const scope=head.parent.parent;
        if(tag(scope)!=="FunctionDeclaration" && tag(scope)!=="ForStatement") return false;
        let owner=scope;
        while(owner && tag(owner)!=="FunctionDeclaration") owner=owner.parent;
        if(!owner || !axes.every(axis=>owner.body.statements.some(s=>
            tag(s)==="VariableDeclaration" && spell(s.type)==="int" && spell(s.name)===axis))) return false;
        if(!captionExit) captionExit=umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
        return captionExit([next]);
    }
    function scalarHandoff(list,end,ref) {
        // An indexed handoff needs separate proof that its selectors do
        // not change as control crosses a helper or a loop.
        while(tag(ref)==="PropertyAccessExpression") ref=ref.expression;
        if(tag(ref)!=="Identifier") return false;
        if(!captionExit) captionExit=umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
        return captionExit(list.slice(end),list.slice(0,end));
    }
    function terminalSibling(fn) {
        if(!captionExit) captionExit=umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
        return callers().closes(fn,captionExit);
    }
    const fixedControlSlot=umsFixedControlSlot(tag,spell);
    const pendingControlSlots=[];
    // A window builder can return two different cursors. The caller must
    // publish both in one straight-line sequence, before another action can
    // replace either cursor. Only link ownership; never replay the builder.
    function pairedChild(n,id,list,at) {
        if(at<1 || list[at].expression!==n || !sdkUI(n.right) || !claimIndices(n.left)) return false;
        const window=list[at+1]?.expression, invocation=list[at-1]?.expression;
        if(tag(list[at+1])!=="ExpressionStatement" || tag(window)!=="BinaryExpression" ||
           tag(window.operatorToken)!=="EqualsToken" || call(window.right)!=="DialogLastCreated" ||
           !sdkUI(window.right) || !windowHandoff(window)) return false;
        const parent=path(window.left), axes=projection(n.left,window.left,true);
        if(!axes || parent.includes("?") || !invocation || !safeArguments(invocation.arguments)) return false;
        const body=defs.get(call(invocation)).body.statements;
        if(!safeArguments(body[0].expression.arguments)) return false;
        const create=body[body.length-1].expression, kind=stockType(create);
        if(!kind || call(create.arguments[0])!=="DialogLastCreated" ||
           !sdkUI(create.arguments[0]) || !safeArguments(create.arguments.slice(1))) return false;
        // A setup action may decorate the new window but must not publish
        // another object, expose its ID, or suspend before the first child.
        for(const stmt of body.slice(1,-1)) {
            const e=stmt.expression;
            if(!sdkUI(e) || !["DialogSetImageVisible","DialogSetVisible"].includes(call(e)) ||
               call(e.arguments[0])!=="DialogLastCreated" || !sdkUI(e.arguments[0]) ||
               !safeArguments(e.arguments.slice(1))) return false;
        }
        ownerIndices.push([id,parent,axes]);
        effects49.pairedConstructors.set(invocation,create);
        recordNative(n,kind,invocation);
        widgetOwners.push([id,"Control",parent]);
        claimSlots.push([id,claimIndices(n.left),n.right.expression.pos]);
        registrations.push([id,"Control",n.right.expression.pos]);
        return true;
    }
    function observe(n,id,c) {
        const block=n.parent?.parent, list=block?.statements;
        if (tag(block)!=="Block" || !list) return false;
        const at=list.indexOf(n.parent);
        function literalSlot() {
            if (tag(n.left)!=="ElementAccessExpression") return;
            const index=n.left.argumentExpression;
            const slot=tag(index)==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(spell(index))
                ? spell(index) : c ? fixedControlSlot(block,index) : undefined;
            if (slot!==undefined) {
                literalSlots.push([id,slot,n.right.expression.pos]);
                // Other consumers need the innermost literal only. The replay
                // verifier also needs the row actually used by this writer.
                const outer=n.left.expression;
                if(c && tag(outer)==="ElementAccessExpression") {
                    const row=outer.argumentExpression;
                    if(["Identifier","NumericLiteral"].includes(tag(row)) &&
                       /^(?:[A-Za-z_]\w*|0|[1-9]\d*)$/.test(spell(row)))
                        projectionRows.set(n.right.expression.pos,spell(row));
                }
                if (!c) dialogSlots.push([widgetOwners.length,slot]);
            }
        }
        if (!c && enclosingDialog(n)) {
            literalSlot();
            const token=ownerOf(list,at);
            if(token.startsWith("#")) {
                const create=list.findIndex(s=>call(s.expression)==="DialogCreate" &&
                    sdkUI(s.expression) && "#"+s.expression.pos===token);
                if(create>=0) cursorBlocks.set(widgetOwners.length,{list,create,publish:at});
            }
            widgetOwners.push([id,"Dialog",token]);
            registrations.push([id,"Dialog",n.right.expression.pos]);
            return true;
        }
        if (c && pairedChild(n,id,list,at)) return true;
        if (c && conditionalControls(list[at-1],id)) return true;
        // LastCreated remains valid across setters with pure literal/field
        // arguments. Stop at calls that might have created a different widget.
        let listWrites=false, decorated=false;
        for (let i=at-1;i>=0;i--) {
            if(c && tag(list[i])==="IfStatement") {
                const writes=umsDecoratesControl(list[i],{tag,spell,call,defs,hiddenCalls,keepsControlAxis});
                if(!writes) return false;
                branchWrites.set(list[i],writes);
                decorated=true;
                continue;
            }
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
                // List operations are transparent only for the exact typed
                // constructor and a complete sequence of localized rows.
                if (decorated && listWrites) return false;
                if (listWrites && (factory!=="DialogControlCreate" || !sdkUI(expr) ||
                    !["c_triggerControlTypePulldown","c_triggerControlTypeListBox"].includes(spell(expr.arguments[1])) ||
                    !listExit(n,expr,list,i))) return false;
                const arg=parentArg || expr.arguments[0];
                let parent=!c ? "#"+expr.pos : call(arg)==="DialogLastCreated" ? ownerOf(list,i)
                    : arg ? path(arg) : "?";
                // A literal runtime ID or opaque computation is not a traceable owner.
                if (parentArg) {
                    const inherited=call(parentArg)==="DialogLastCreated" && sdkUI(parentArg);
                    if (!inherited && (!parent || parent.includes("?"))) return false;
                    helperControls.push([id,factory,origin.slot,parent,
                        expr.expression.pos,n.right.expression.pos,containingFunction(n)]);
                    if (!parent || parent.includes("?")) return false;
                }
                const indirect=c && !parentArg && call(arg)==="DialogLastCreated" && sdkUI(arg) &&
                    list.slice(i+1,at).every(s=>keepsWindowAxis(s.expression)) &&
                    windowAxis(list,i,parent,n.left);
                if (indirect) parent=indirect.parent;
                if(c && !parentArg && stockType(expr)) {
                    const projected=parameterOwner(arg,n.left);
                    if(projected) parameterOwners.push([widgetOwners.length,...projected]);
                }
                if (c && parent.includes("[]"))
                    ownerIndices.push([id,parent,indirect ? indirect.axes :
                        projection(n.left,arg,!parentArg &&
                            list.slice(i+1,at).every(keepsControlAxis),
                            !parentArg && sdkUI(expr))]);
                const alias=c && !factory.startsWith("DialogControlCreateInPanel") && aliasOf(arg);
                if (alias) dialogAliases.push([widgetOwners.length,alias]);
                // A second LastCreated handoff would also need rebinding.
                const bar=call(expr)==="DialogControlCreate" && sdkUI(expr) &&
                    spell(expr.arguments[1])==="c_triggerControlTypeProgressBar" &&
                    (list[i+1]===n.parent || seatMeter(n,expr,list,at,!indirect) ||
                     scalarMeter(n,expr,list,at));
                if(c && call(expr)==="DialogControlCreate" && sdkUI(expr) &&
                   spell(expr.arguments[1])==="c_triggerControlTypeEditBox") recordEditor(n,expr,list,i);
                if(c && call(expr)==="DialogControlCreate" && sdkUI(expr) && !id.includes("[") &&
                   ["c_triggerControlTypePulldown","c_triggerControlTypeListBox"].includes(spell(expr.arguments[1]))) {
                    const proof=listExit(n,expr,list,i);
                    if(proof) {
                        effects49.factory(widgetOwners.length,expr,n,proof.end);
                        listControls.push([widgetOwners.length,spell(expr.arguments[1]),proof.symbols,proof.labels,proof.selected,proof.publication,...(proof.placement.length?[proof.placement]:[])]);
                    }
                }
                // A raw panel child has a native type, but its parent is a
                // control. Keep it out of stockType's window cursor proofs.
                const panelChild=c && factory==="DialogControlCreateInPanel" && sdkUI(expr) &&
                    tag(expr.arguments[1])==="Identifier" && !shadowedConstants.has(spell(expr.arguments[1]));
                const panelKind=panelChild ? umsRawControlType(spell(expr.arguments[1])) : undefined;
                const nativeType=bar ? "c_triggerControlTypeProgressBar" : origin?.kind || panelKind || stockType(expr);
                if (nativeType) {
                    const between=list.slice(i+1,at);
                    const scratch=between.some(s=>!call(s.expression))
                        ? umsPlacementScratch(n,{tag,spell,call,sdkUI}) : null;
                    const typed=s=>branchWrites.has(s)
                        ? branchWrites.get(s).every(name=>["DialogControlSetEnabled","DialogControlSetVisible",
                              "libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemTooltip",
                              "libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemImage2"].includes(name))
                        : call(s.expression) || (scratch && s.expression===scratch);
                    if (between.every(typed))
                        recordNative(n,nativeType,expr,scratch);
                }
                if(c && parent==="?" && !parentArg && nativeType &&
                   call(arg)==="DialogLastCreated" && sdkUI(arg) && safeArguments(expr.arguments.slice(1))) {
                    const caller=callers().owner(list,i);
                    if(caller) callerOwners.push([widgetOwners.length,...caller]);
                }
                if(c && parent==="?" && !parentArg && nativeType &&
                   call(arg)==="DialogLastCreated" && sdkUI(arg)) {
                    const foreign=new Set();
                    const prior=cursorCandidate(list,i,foreign);
                    if(prior) {
                        cursorCandidates.push([widgetOwners.length,prior]);
                        if(foreign.size && !foreign.has("")) cursorRequirements.push([widgetOwners.length,[...foreign].sort()]);
                    }
                }
                if(c) {
                    const kindArg=factory==="DialogControlCreate" || panelChild ? expr.arguments[1] : null;
                    const declared=kindArg && tag(kindArg)==="Identifier" &&
                        umsUIConstants.has(spell(kindArg)) ? spell(kindArg) : "";
                    factoryOrigins.push([widgetOwners.length,{factory,declared:declared||origin?.declared||"",
                        inferred:nativeType||"",line:expr.expression.line+1,publication:n.left.line+1}]);
                }
                if(parent?.startsWith("#") && !parentArg && sdkUI(expr) && (!c || !id.includes("[")) &&
                   (!c || (call(arg)==="DialogLastCreated" && sdkUI(arg) && !arg.arguments.length))) {
                    cursorBlocks.set(widgetOwners.length,{list,create:i,publish:at});
                }
                widgetOwners.push([id,c?"Control":"Dialog",parent]);
                literalSlot();
                if (c) panelSite(list,i,expr,n,id);
                if (c) claimSlots.push([id,claimIndices(n.left),n.right.expression.pos]);
                registrations.push([id,c?"Control":"Dialog",n.right.expression.pos]);
                return true;
            }
            if (c && (factory==="DialogControlAddItem" || factory==="DialogControlSelectItem")) {
                listWrites=true;
                continue;
            }
            if (!/^(Dialog(Control)?(Set|Fade)|libNtve_gf_SetDialogItem)/.test(factory)) break;
            const stack=[...expr.arguments];
            while (stack.length) {
                const a=stack.pop();
                if (tag(a)==="CallExpression") {
                    const op=call(a);
                    // A typed SDK loop cursor used to select a setter value
                    // reads the running loop, never the control ID. This is
                    // observation only: the selector is not a replay recipe.
                    if (umsPlacementCursors.has(op)) {
                        if (a.arguments.length || defs.has(op) || hiddenCalls.has(op)) return false;
                    } else if (c && umsHandoffReads.has(op)) {
                        // Only the SDK call itself is transparent. The stack
                        // still visits every nested argument for UI effects.
                        if (a.arguments.length!==umsHandoffReads.get(op) ||
                            defs.has(op) || hiddenCalls.has(op)) return false;
                    } else if (!preservesLast(op)) return false;
                }
                sdk_utils.forEachChild(a, child=>{stack.push(child);});
            }
        }
        return false;
    }
    // A scratch control read and discarded inside one block cannot be an
    // earlier field's owner. Only accept reads that cannot retain its ID.
    // Keep the general retirement barrier for other lifetime analyses.
    function scratchRelease(node) {
        const last=node.arguments[0], stmt=node.parent;
        if (call(node)!=="DialogControlDestroy" || !sdkUI(node) ||
            call(last)!=="DialogControlLastCreated" || !sdkUI(last) ||
            tag(stmt)!=="ExpressionStatement" || tag(stmt.parent)!=="Block") return false;
        const list=stmt.parent.statements;
        for (let i=list.indexOf(stmt)-1;i>=0;i--) {
            const s=list[i], expr=s.expression;
            if (tag(s)!=="ExpressionStatement") return false;
            if (call(expr)==="libNtve_gf_CreateDialogItemImage" && sdkUI(expr)) return true;
            if (tag(expr)!=="BinaryExpression" || tag(expr.operatorToken)!=="EqualsToken" ||
                tag(expr.left)!=="Identifier") return false;
            const pending=[expr.right];
            while (pending.length) {
                const child=pending.pop(), fn=call(child);
                if (tag(child)==="CallExpression") {
                    if (fn==="DialogControlLastCreated") {
                        const getter=child.parent;
                        if (!sdkUI(child) || !borrowedReads.has(call(getter)) ||
                            getter.arguments.length!==2 || getter.arguments[0]!==child) return false;
                    } else if (!(borrowedReads.has(fn) && child.arguments.length===2) &&
                               !(["StringExternal","StringToText"].includes(fn) && child.arguments.length===1)) return false;
                    if (hiddenCalls.has(fn) || defs.has(fn)) return false;
                }
                sdk_utils.forEachChild(child,c=>{pending.push(c);});
            }
        }
        return false;
    }
    const columns=umsLoopPublications(file,{tag,spell,call,defs,hiddenCalls,sdkUI,stockType,shadows});
    const clicks=umsClickRoutes({tag,spell,call,defs,hiddenCalls,localNames,containingFunction});
    let all=false, opaqueRetirement=false, unknownRetirement=false, genericEvents=true;
    const pending=[file];
    while (pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node, c=>{pending.push(c);});
        if (tag(node)==="CallExpression") clicks.observe(node);
        if (call(node)==="TriggerAddEventDialogControl" &&
            (node.arguments.length<3 || spell(node.arguments[2])!=="c_invalidDialogControlId"))
            genericEvents=false;
        if (["VariableDeclaration","ParameterDeclaration"].includes(tag(node)) && spell(node.name).startsWith("c_"))
            shadowedConstants.add(spell(node.name));
        if (tag(node)==="Identifier" && !(tag(node.parent)==="FunctionDeclaration" && node.parent.name===node)) {
            const symbol=spell(node);
            referenced.add(symbol);
            cursorFlow.reference(node,symbol);
            columns.reference(node,symbol);
        }
        if (tag(node)==="StringLiteral") {
            const id=spell(node).slice(1,-1);
            if (/^\w+$/.test(id)) {
                strings.set(id,strings.has(id) ? null : node);
                cursorFlow.literal(node,id);
            }
        }
        if(trace && call(node)==="DialogLastCreated") {
            const parent=node.parent;
            const operation=call(parent) || (tag(parent)==="BinaryExpression" &&
                tag(parent.operatorToken)==="EqualsToken" && parent.right===node ? "=" : "?");
            trace.push([node.expression.pos,dialogRead(node),operation,containingFunction(node)]);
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
            if (!sdkUI(node)) opaqueRetirement=true;
            widgetRetirements.push([arg ? path(arg) : "*",call(node),node.expression.pos,containingFunction(node)]);
            // Local IDs are scoped to a worker. Join by constructor site,
            // never by spelling (generated locals repeat across callbacks).
            if(call(node)==="DialogDestroy" && sdkUI(node) && arg) {
                const origin=aliasOf(arg);
                if(origin?.startsWith("#")) localRetirements.push([widgetRetirements.length-1,origin]);
            }
            if (call(node)==="DialogDestroy" && call(arg)==="DialogLastCreated"
                    && node.arguments.length===1 && !arg.arguments.length
                    && tag(node.parent)==="ExpressionStatement" && tag(node.parent.parent)==="Block") {
                late.push(node.expression.pos);
            } else if (call(node).endsWith("All") || !arg || path(arg).includes("?")) {
                all=true;
                if (!scratchRelease(node)) unknownRetirement=true;
            }
            else destroyed.add(path(arg));
        }
        if (tag(node)!=="Identifier" || (!/^(?:lib\w+_)?gv_/.test(spell(node)) && !extraGlobals.has(spell(node)))) continue;
        let n=node, p=n.parent;
        if (tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        if ((tag(p)==="VariableDeclaration" || tag(p)==="ParameterDeclaration") && p.name===n) {
            if (p.parent!==file) shadows.add(spell(n));
            if (p.initializer && !/^(?:0|c_invalidDialog(?:Control)?Id)$/.test(spell(p.initializer))) {
                unsafeScalar.add(spell(n));
                unsafeNative.add(spell(n));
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
        effects49.observe(id,n);
        if (tag(p)==="BinaryExpression") {
            const op=tag(p.operatorToken);
            // A standalone scalar self-assignment cannot publish a widget.
            // Visit both sides normally for shadow and effect evidence. Never
            // apply this to paths with subscripts or to an expression result.
            if (op==="EqualsToken" && tag(p.parent)==="ExpressionStatement" &&
                tag(p.left)==="Identifier" && tag(p.right)==="Identifier" &&
                spell(p.left)===spell(p.right)) continue;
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
                // Expanded workers can split the creator and publication across
                // branches. This range locates an edit only. Ownership still
                // requires the full constructor proof on the author AST.
                if (origin==="DialogLastCreated" && !id.includes("[]"))
                    dialogPublications.push([id,p.right.expression.pos]);
                const registered=getter && observe(p,id,origin==="DialogControlLastCreated");
                if (registered || uiCreators.has(origin))
                    assignmentAxes.push([id,claimIndices(p.left,registered),p.right.expression.pos]);
                // Direct results are already unique. Never consult LastCreated again
                // or evaluate a dynamic parent expression twice.
                if (uiCreators.has(origin)) {
                    const dialog=origin==="DialogCreate";
                    const kind=dialog?"Dialog":"Control";
                    if (!dialog && path(p.right.arguments[0]).includes("[]"))
                        ownerIndices.push([id,path(p.right.arguments[0]),projection(p.left,p.right.arguments[0],sdkUI(p.right),sdkUI(p.right))]);
                    directWidgets.push([id,kind,p.right.expression.pos]);
                    if (!dialog && !origin.startsWith("DialogControlCreateInPanel")) {
                        const alias=aliasOf(p.right.arguments[0]);
                        if (alias) dialogAliases.push([widgetOwners.length,alias]);
                    }
                    if (!dialog) recordNative(p,stockType(p.right),p.right);
                    const host=p.right.arguments[0];
                    const implicit=!dialog && !origin.startsWith("DialogControlCreateInPanel") &&
                        call(host)==="DialogLastCreated";
                    widgetOwners.push([id,kind,dialog?"#"+p.right.pos:implicit?dialogRead(host):path(host)]);
                    unsafeScalar.add(id);
                    continue;
                }
                if (!registered && origin==="DialogControlLastCreated" &&
                    umsRepeatedHandoff(p,{tag,spell,call,path,claimIndices,defs,hiddenCalls,sdkUI,stockType})) continue;
                if (!registered) {
                    invalidWrites.add(id);
                    const site=origin==="DialogLastCreated" && windowHandoff(p);
                    if (site) liveWindows.push([id,"Dialog",site]);
                    else badLiveWindows.add(id);
                }
                const stmt=p.parent, seq=stmt.parent?.statements;
                const at=seq?.indexOf(stmt) ?? -1;
                const prev=at>0 ? seq[at-1].expression : null;
                // Expanded may have already routed the constructor to the
                // observer. Keep executable locations separate from author
                // ownership proofs. Require an adjacent same-index parent.
                if (origin==="DialogControlLastCreated" && tag(stmt)==="ExpressionStatement" &&
                    stmt.expression===p && tag(seq?.[at-1])==="ExpressionStatement" &&
                    ["libNtve_gf_CreateDialogItemButton","UMSX_libNtve_gf_CreateDialogItemButton"].includes(call(prev)) &&
                    prev.arguments.length===9 && !p.right.arguments.length) {
                    const axes=claimIndices(p.left), host=prev.arguments[0];
                    if (axes?.length===1 && claimIndices(host)?.length===1 && claimIndices(host)[0]===axes[0])
                        buttonTransfers.push([id,axes,p.right.expression.pos,path(host)]);
                }
                // Keep unproven handoffs separate. A getter after a yield is
                // useful diagnostic evidence but is not a constructor proof.
                if (getter && !registered) {
                    const direct=tag(stmt)==="ExpressionStatement" && stmt.expression===p;
                    const preceding=direct && tag(seq?.[at-1])==="ExpressionStatement" ? call(prev) : "";
                    const before=preceding==="Wait" && at>1 && tag(seq[at-2])==="ExpressionStatement"
                        ? call(seq[at-2].expression) : "";
                    // A fixed destination survives a yield, but the engine cursor
                    // need not. Never feed these sites into literalSlots.
                    if(direct && origin==="DialogControlLastCreated" && tag(p.left)==="ElementAccessExpression") {
                        const slot=fixedControlSlot(stmt.parent,p.left.argumentExpression);
                        if(slot!==undefined) pendingControlSlots.push([id,slot,p.right.expression.pos]);
                    }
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
                ["DialogLastCreated","DialogControlLastCreated"].includes(call(p.right)))) {
            if (call(p)==="DialogSetPositionRelative" && sdkUI(p) && p.arguments[2]===n &&
                call(p.arguments[0])==="DialogLastCreated" && sdkUI(p.arguments[0]) &&
                tag(p.parent)==="ExpressionStatement" && !id.includes("[")) {
                relativeReads.set(id,(relativeReads.get(id)||0)+1);
            } else {unsafeScalar.add(id); scalarEscapes.push([id,n]);}
            if (!artworkBorrow(n) && !umsUnusedLocalCopy(n,tag,spell)) {
                if (!selectionUses.has(id)) selectionUses.set(id,[]);
                selectionUses.get(id).push(n);
            }
        }
        if (!(tag(p)==="BinaryExpression" && p.left===n &&
                tag(p.operatorToken)==="EqualsToken" && call(p.right)==="DialogLastCreated"))
            otherEscapes.add(id);
        escaped.add(id);
    }
    const unusedActions=umsUnusedActions({tag,spell,defs,hiddenCalls,referenced,strings,dynamicCallback});
    const sentinelReads=shadowedConstants.has("c_invalidDialogControlId") ? [] : umsSentinelReads(file,{tag,spell,call,defs,hiddenCalls,sdkUI,sentinels,written,escaped,shadows,
        writers,unusedActions,containingFunction});
    // Match whole path components. A write to a parent invalidates its
    // descendants, while similarly named siblings stay independent.
    function changedAncestor(key) {
        for(let i=0;i<key.length;i++) {
            if(key[i]!=="." && key[i]!=="[") continue;
            const parent=key.slice(0,i);
            if(written.has(parent) || escaped.has(parent)) return true;
        }
        return false;
    }
    const vacant=sentinels.filter(([key])=>!written.has(key) && !escaped.has(key) &&
        !shadows.has(key.split(/[.\[]/)[0]) &&
        !changedAncestor(key));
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
        && !changedAncestor(key));
    const safePlans=anonymousPlans.filter(plan=>plan[4].every(([,args])=>!args.some(arg=>shadowedConstants.has(arg))));
    // Interprocedural proofs retain their own dependencies. A shadowing
    // include must not invalidate unrelated siblings or alter bank keys.
    if(genericEvents && !dynamicCallback) for(const [row,list,writes] of loopExits) {
        const dependencies=cursorFlow.proof(list,list.length);
        if(dependencies) row[7]=[writes,dependencies];
    }
    const accepted=new Set();
    const workerWrites=new Map();
    const borrowedControls=umsBorrowedControls(file,claimSlots,{tag,spell,call,sdkUI,defs,privateCallbacks,transferIndex},path,accepted,workerWrites);
    // A transfer can explain only the exact references the private callback
    // consumed. A second alias invalidates the entire field.
    const directFields=new Set(directWidgets.map(([id])=>id));
    const borrowed=new Set(), rejected=new Set(), escapesByField=new Map();
    for(const [id,n] of scalarEscapes) {
        (accepted.has(n) ? borrowed : rejected).add(id);
        if(!escapesByField.has(id)) escapesByField.set(id,[]);
        escapesByField.get(id).push(n);
    }
    const borrowedOnly=[...borrowed].filter(id=>
        !rejected.has(id) && !directFields.has(id) && !invalidWrites.has(id));
    const delayedChildren=[], explicitChildren=[], sparseButtons=[], suspendedPanels=[], captionChildren=[];
    const branchCaptions=[];
    function joinCaption(list,index,origin,recipe,ends,dependencies) {
        const [owner,id]=recipe, kind="c_triggerControlTypeLabel";
        if(!genericEvents || dynamicCallback || invalidWrites.has(id) || unsafeNative.has(id) ||
           shadowedConstants.has("c_invalidDialogControlId") || shadowedConstants.has(kind) ||
           selectionUses.has(id) || stockType(origin)!==kind) return;
        const bind=list[index+1].expression;
        const tail=cursorFlow.proof(list,index+2,dependencies);
        if(!tail) return;
        // Keep tentative sites out of the public inventory. The linker
        // still needs to rule out foreign assignments to the selector.
        const site=-1-branchCaptions.length;
        effects49.factory(site,origin,bind,0,null,list[index]);
        const [effects]=effects49.collect([[site]],{[site]:[id,"Control",owner]});
        if(!effects || effects[3].length || effects[4].length) return;
        branchCaptions.push([recipe,ends,tail,effects,origin.pos]);
    }
    const reusedImages=[];
    const delayedParents=umsDelayedParents(file,{reusedImages,children:delayedChildren,explicitChildren,sparseButtons,suspendedPanels,captionChildren,localNames,tag,spell,call,sdkUI,keepsDialog,hiddenCalls,defs,joinCaption});
    // A selected ID or a relative anchor can survive recreation only if
    // every consumer has its own recovery route. Keep these out of the
    // unconditional constructor inventory until the typed pass checks it.
    const gridAnchors=effects49.gridAnchors(widgetOwners,rawKinds,anchorUses,{path});
    const fixedLinks=[];
    effects49.literalAnchors(widgetOwners,rawKinds,relativeControls,anchorUses,{path,claimIndices,namedHostReads,namedAnchors,siblingReads,fixedLinks});
    const dependencies=umsControlConsumers(selectionUses,anchorUses,{tag,path});
    const rawControls=genericEvents && !shadowedConstants.has("c_invalidDialogControlId")
        ? rawKinds.filter(([i,kind])=>!shadowedConstants.has(kind) && !unsafeNative.has(widgetOwners[i][0])) : [];
    const linkedControls=[], independent=[], waitBorrows=[], dispatchControls=[];
    for (const row of rawControls) {
        const name=widgetOwners[row[0]][0];
        if (needsFrame.has(row[0]) && (!selectionUses.has(name) || dependencies.has(name))) continue;
        if(dispatchProofs.has(row[0])) {
            if(!selectionUses.has(name)) dispatchControls.push([row,dispatchProofs.get(row[0])]);
            continue;
        }
        if (!selectionUses.has(name)) independent.push(row);
        else if (dependencies.has(name)) linkedControls.push([row[0],row[1],row[2],dependencies.get(name)]);
        else if (!name.includes("[") && !name.includes(".")) {
            const callers=umsBorrowedWaitSites(selectionUses.get(name),{
                tag,spell,call,defs,hiddenCalls,sdkUI,containingFunction,borrowedReads});
            if (callers) waitBorrows.push([row,callers]);
        }
    }
    const stockSlots=[], stockParts=[];
    const layoutRuns=[], layoutGroups=[], startupCaptions=[], startupWindows=[], startupPositions=[], fixedWindows=[], eagerChildren=[], projectedRosters=[], boundedRosters=[], atomicWindows=[], broadcasts=[];
    const startupAnchors=dynamicCallback || (!text.includes("DialogControlSetPositionRelative") && !text.includes("DialogControlHookupStandard") && !text.includes("DialogLastCreated")) ? [] :
        umsStartupAnchors(file,{preservesLast,stockParts,stockSlots,stockRecipes,stockWriters,layoutRuns,layoutGroups,tag,spell,call,defs,hiddenCalls,sdkUI,stockType,strings,referenced,claimTail,controlParent,startupCaptions,safeArguments,startupWindows,shadowedConstants,localNames,startupPositions,fixedWindows,eagerChildren,projectedRosters,boundedRosters,atomicWindows,preset,seatCursor:exclusiveSeats.cursor,broadcasts,broadcastCursor:exclusiveSeats.broadcast});
    const linkedSites=new Set(linkedControls.map(row=>row[0]));
    const linkedOrigins=rawControls.filter(row=>linkedSites.has(row[0])).map(row=>[row[0],row[3]]);
    const decorations=genericEvents ? umsDecorations(file,widgetOwners.map(row=>row[0]),{tag,spell,call,sdkUI,localNames,defs,hiddenCalls,scalarHandoff}) : [];
    const stockForms=genericEvents && !shadowedConstants.has("c_triggerControlTypeCheckBox") &&
        !shadowedConstants.has("c_invalidDialogControlId") && rawKinds.some(row=>row[1]==="c_triggerControlTypeCheckBox") ?
        umsStockForms(file,{tag,spell,call,argument,sdkUI,defs,hiddenCalls,localNames,containingFunction,shadowedConstants}) : [];
    // Anchors are borrows only when there are no selected-ID copies.
    // Python still proves every consumer has a live reconstruction route.
    const anchored=linkedControls.filter(([, , , [children,copies]])=>children.length && !copies.length);
    const delayedClicks=effects49.delayedClicks(shadows);
    const registeredEdits=editControls.filter(([site])=>genericEvents &&
        !unsafeNative.has(widgetOwners[site][0]) && !selectionUses.has(widgetOwners[site][0]));
    const registeredLists=[];
    for(const entry of listControls) {
        const name=widgetOwners[entry[0]][0];
        if(!genericEvents || unsafeNative.has(name)) continue;
        if(!entry[3].length) {
            const rows=effects49.listWriters(name);
            // Row operations are named consumers, never handle aliases.
            if(!rows || (selectionUses.get(name)||[]).some(ref=>
                !["DialogControlAddItem","DialogControlRemoveAllItems"].includes(call(ref.parent)))) continue;
            if(!/^[a-zA-Z_]\w*$/.test(name) || shadows.has(name) || relativeReads.has(name) ||
               invalidWrites.has(name) || directFields.has(name) ||
               (escapesByField.get(name)||[]).some(n=>
                   !["DialogControlAddItem","DialogControlRemoveAllItems"].includes(call(n.parent)))) continue;
            entry.push(rows);
        } else if(selectionUses.has(name)) continue;
        registeredLists.push(entry);
    }
    // Resolve only the sites that the local passes did not prove. Keep
    // these separate until the linker has checked external declarations.
    const flowControls=[], cursorFailures=[];
    if(genericEvents && !dynamicCallback && !shadowedConstants.has("c_invalidDialogControlId")) {
        for(const [row,list,end] of flowCandidates) {
            const field=widgetOwners[row[0]][0];
            if(unsafeNative.has(field) || selectionUses.has(field) || shadowedConstants.has(row[1])) continue;
            const context=new Set(), branches=[];
            let next=end;
            while(tag(list[next])==="IfStatement") {
                const writes=cursorFlow.decorations(list[next],keepsControlAxis,context);
                if(!writes) break;
                branches.push(...writes);
                next++;
            }
            const symbols=cursorFlow.proof(list,next,context);
            if(!symbols) {
                const cause=cursorFlow.diagnostic();
                if(cause) cursorFailures.push([row[0],cause]);
                continue;
            }
            if(branches.length) effects49.conditionalWrites.set(row[0],branches);
            // Editors require the registered value codec even when the
            // cursor lifetime is proved across helpers and suspensions.
            // Keep their external dependencies out of the raw allocation pass.
            const destination=row[1]==="c_triggerControlTypeEditBox" ? dispatchControls : flowControls;
            destination.push([row,symbols]);
        }
    }
    // Keep source offsets in widgetOwners. An implicit parent is usable
    // by a dispatched child only when the very same block first published
    // that dialog into one unambiguous scalar. A callee's allocation, a
    // later publication or a second alias does not identify this handle.
    // A locally closed edit cursor has no external dispatch dependencies.
    // Keep the registered proof intact, and offer it to the direct child
    // linker only when that linker can also resolve the owning dialog.
    const localEdits=registeredEdits.map(([site,kind])=>[[site,kind,[],editPositions.get(site)],[]]);
    const dispatchParents=[], projectedEdits=new Set();
    for (const [[site]] of [...dispatchControls,...localEdits]) {
        const child=cursorBlocks.get(site);
        if(!child) continue;
        const token=widgetOwners[site][2];
        const dialogs=widgetOwners.filter(([,role,id])=>role==="Dialog" && id===token);
        if(dialogs.length!==1) continue;
        const parent=dialogs[0][0], slot=widgetOwners.indexOf(dialogs[0]);
        const owner=cursorBlocks.get(slot);
        if(!owner || owner.list!==child.list || owner.publish>=child.create ||
           owner.create>=owner.publish || invalidWrites.has(parent) ||
           shadows.has(parent.split(".")[0].split("[")[0])) continue;
        // A literal dialog slot can own a scalar edit even when the map
        // publishes other windows in the same array. Require the exact
        // cursor, a single writer for this slot, and no dynamic index.
        // The live graph still checks bounds and the resolved parent.
        if(parent.includes("[")) {
            if(!localEdits.some(([[id]])=>id===site) || parent.indexOf("[")!==parent.length-2 || !parent.endsWith("[]")) continue;
            const slots=new Map(dialogSlots);
            const key=slots.get(slot);
            if(key===undefined || !/^(?:0|[1-9]\d*)$/.test(key)) continue;
            const peers=widgetOwners.flatMap(([name,role],i)=>name===parent && role==="Dialog"?[i]:[]);
            if(peers.every(i=>slots.has(i)) && peers.filter(i=>slots.get(i)===key).length===1)
                projectedEdits.add(site);
            continue;
        }
        if(!writers.get(parent) ||
           registrations.filter(([name])=>name===parent).length!==1 ||
           dialogPublications.filter(([name])=>name===parent).length!==1) continue;
        dispatchParents.push([site,slot]);
    }
    effects49.broadcastClicks(broadcasts);
    const activeImages=[];
    const controlEffects=effects49.collect([...registeredLists,...registeredEdits,...independent,...anchored,...flowControls.map(([row])=>row),...dispatchControls.map(([row])=>row)],widgetOwners,false,null,null,activeImages);
    for (const edit of localEdits) {
        const destination=projectedEdits.has(edit[0][0]) ? flowControls : dispatchControls;
        destination.push(edit);
    }
    // A dispatch after the last array element has the same cursor
    // obligations as the other image writers. Offer it to the live linker
    // only when the field has one window, distinct literal slots and a
    // closed set of writers. Keep the callee dependencies on the row.
    const image="c_triggerControlTypeImage";
    for (let i=dispatchControls.length-1;i>=0;i--) {
        const [row]=dispatchControls[i], [site,kind,axes]=row;
        const [name,role,token]=widgetOwners[site];
        if (role!=="Control" || kind!==image || axes?.length!==1 ||
            !name.endsWith("[]") || !token.startsWith("#") || invalidWrites.has(name) ||
            dynamicCallback || unsafeNative.has(name) || shadowedConstants.has(kind)) continue;
        const parents=widgetOwners.filter(([,role,id])=>role==="Dialog" && id===token);
        if(parents.length!==1 || parents[0][0].includes("[") || !writers.get(parents[0][0])) continue;
        const slots=new Set();
        let valid=true;
        for(let j=0;j<widgetOwners.length;j++) {
            const [other,ty,owner]=widgetOwners[j];
            if(other!==name) continue;
            const peer=j===site ? row : independent.find(r=>r[0]===j);
            const key=peer?.[2]?.[0];
            if(ty!=="Control" || owner!==token || peer?.[1]!==image || peer[2]?.length!==1 ||
               !/^(?:0|[1-9]\d*)$/.test(key) || slots.has(key)) { valid=false; break; }
            slots.add(key);
        }
        if(valid && slots.size>1) flowControls.push(...dispatchControls.splice(i,1));
    }
    const branchRuns=[];
    const branchFactories=umsBranchFactories(file,{tag,spell,call,sdkUI,defs,shadows},branchRuns);
    const selectionEffects=effects49.selected(linkedControls,widgetOwners);
    const workerSites=[];
    if(borrowedOnly.length) widgetOwners.forEach(([name,role],site)=>{
        if(role==="Control" && borrowedOnly.includes(name) && !unsafeNative.has(name))
            workerSites.push([site]);
    });
    const workerEffects=effects49.collect(workerSites,widgetOwners,false,null,workerWrites);
    const retainedLabels=dynamicCallback?[]:umsRetainedLabels(file,retainedLabelSites,
        {tag,spell,call,defs,hiddenCalls,strings,referenced,scalarGlobals,localNames,hides:retirement.hides,sdkUI});
    const loopPublications=columns.finish();
    const panelRows=[];
    if(genericEvents && !dynamicCallback) for(const [create,assignment] of panelCandidates) {
        const rows=umsPanelRows(file,create,assignment,{tag,spell,call,path,defs,hiddenCalls,sdkUI,shadowedConstants,accepted,localNames});
        if(rows) panelRows.push(rows);
    }
    return {reusedImages,branchCaptions,captionChildren,suspendedPanels,sparseButtons,workerEffects,panelRows,loopPublications,cursorFailures,factoryOrigins,flowControls,stockParts,stockSlots,retainedLabels,selectionEffects,closedNamed:effects49.closedNamed(preset),broadcasts,callerOwners:dynamicCallback?[]:callerOwners,registeredEdits,registeredLists,selectionChanged:clicks.selectionChanged,gridAnchors,panelRoots,panelShells,panelSites,parameterOwners,fixedWindows,eagerChildren,projectedRosters,boundedRosters,atomicWindows,borrowedOnly,branchRuns,branchFactories,cursorCandidates,cursorRequirements,stagedControls:effects49.staged(shadows),stagedPositions:effects49.stagedPositions,priorPositions:effects49.priorPositions,selectorArrays:effects49.selectors,placementHosts:[...effects49.placements].map(([n,s])=>[n,[...s]]),localClicks:effects49.localRoutes,delayedClicks,literalCells:effects49.literalCells(file,shadows),windowEffects:effects49.windows(widgetOwners,fixedWindows),fixedBorrows:effects49.fixedBorrows,fixedHides:effects49.fixedHides,clickPredicates:clicks.predicates(file),checkedListeners:clicks.checked,pointerListeners:clicks.pointer,subscriptionCounts:[...clicks.subscriptions],excludedClicks:clicks.excluded,reverseClicks:clicks.reversed,indexedClicks:clicks.indexed,controlEffects,slotEffects:effects49.slotEffects,slotWrites:effects49.slotWrites(),stockForms,decorations,startupPositions,linkedOrigins,startupWindows,startupCaptions,startupAnchors,layoutGroups,layoutRuns,overwrittenClaims:overwrittenClaims(),clicks:[clicks.listeners,clicks.comparisons],clickSelections:clicks.selections,cellRanges,rawControls:independent,exclusiveSeats:exclusiveSeats.pairs,dispatchControls,waitBorrows,linkedControls,relativeControls,namedAnchors,replacedControls,dialogSlots,dialogAliases,explicitChildren,delayedChildren,delayedParents,borrowedControls,claimSlots,assignmentAxes,dialogPublications,buttonTransfers,anonymousPlans:safePlans,unboundChildren,ownerIndices,liveWindows,badLiveWindows:[...badLiveWindows,...shadows],
        writerBands,fixedLinks,seatMeters,constructors,directWidgets,placements,helperControls,unprovenGetters,pendingControlSlots,unsafeScalar:[...new Set([...unsafeScalar,...relativeReads.keys(),...shadows])],
        dispatchParents,activeImages,relativeOnly:[...relativeReads].filter(([id])=>!unsafeScalar.has(id) && !shadows.has(id.split(".")[0])),
        projectedSlots:literalSlots.map(([id,cell,at])=>[id,projectionRows.has(at)?projectionRows.get(at)+":"+cell:cell,at]),
        recipes,dormant,vacant,sentinelReads,unusedActions:[...unusedActions],literalSlots,opaqueRetirement,widgetRetirements,localRetirements,widgetOwners,registrations,factorySites,invalidWrites:[...invalidWrites,...shadows],made,late,escaped:[...escaped,...shadows],destroyed:[...destroyed],all,unknownRetirement};
}
