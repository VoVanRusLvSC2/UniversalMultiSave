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
    const declarations=[], first=new Map(), calls=new Map(), bodies=[];
    for (const n of file.statements) {
        const kind=tag(n);
        if (!["FunctionDeclaration","VariableDeclaration"].includes(kind)) continue;
        const id=spell(n.name);
        if (kind==="FunctionDeclaration" && n.body && /^ums/i.test(id)) bodies.push([id,n.line+1]);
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
    return JSON.stringify([declarations,[...first.values()],[...calls.values()],bodies]);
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
