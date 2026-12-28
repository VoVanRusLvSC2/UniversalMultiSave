// A top-level map-init assignment can identify a persistent window slot.
// Do not replay the surrounding trigger: siblings can include rewards and waits.
function umsFixedWindows(body,chain,output,eagerChildren,projectedRosters,boundedRosters,preset,actions,{tag,spell,call,localNames,safeArguments,stockType,sdkUI}) {
    if(!output) return;
    const setter=e=>preset.setter(e);
    for(let i=0;i<body.length;i++) {
        const stmt=body[i], bind=stmt.expression;
        if(tag(stmt)!=="ExpressionStatement" || tag(bind)!=="BinaryExpression" ||
           spell(bind.operatorToken)!=="=" || !preset.api(bind.right,"DialogLastCreated")) continue;
        let left=bind.left;
        while(tag(left)==="PropertyAccessExpression" || tag(left)==="ElementAccessExpression") {
            if(tag(left)==="ElementAccessExpression" && !/^\d+$/.test(spell(left.argumentExpression))) break;
            left=left.expression;
        }
        if(tag(left)!=="Identifier" || localNames.has(spell(left))) continue;
        let j=i-1;
        while(j>=0 && tag(body[j])==="ExpressionStatement" && setter(body[j].expression)) j--;
        if(j<0 || tag(body[j])!=="ExpressionStatement") continue;
        const make=body[j].expression;
        const helper=preset.get(make);
        if(!helper && !(preset.api(make,"DialogCreate") && make.arguments.every(preset.literal))) continue;
        // A suspension or optional return before publication would allow a
        // bank where the slot is genuinely absent. Leave such sites open.
        let stable=true;
        for(let k=0;k<j;k++) {
            const step=body[k];
            if(tag(step)==="VariableDeclaration" && (!step.initializer ||
               (spell(step.type)==="int" && /^\d+$/.test(spell(step.initializer))))) continue;
            if(tag(step)==="IfStatement" && !step.elseStatement &&
               tag(step.expression)==="PrefixUnaryExpression" && spell(step.expression.operator)==="!" &&
               tag(step.expression.operand)==="Identifier" && spell(step.expression.operand)===spell(actions) &&
               step.thenStatement?.statements?.length===1 &&
               tag(step.thenStatement.statements[0])==="ReturnStatement" &&
               tag(step.thenStatement.statements[0].expression)==="TrueKeyword") continue;
            if(tag(step)!=="ExpressionStatement") {stable=false;break;}
            const e=step.expression;
            // Presentation only. Never copy this unrelated action into a builder.
            if(call(e)==="UISetCursorVisible" && preset.available(call(e)) &&
               !localNames.has(call(e)) && e.arguments.length===2 && preset.all(e.arguments[0]) &&
               ["TrueKeyword","FalseKeyword"].includes(tag(e.arguments[1]))) continue;
            if(setter(e) || preset.get(e) || (preset.api(e,"DialogCreate") && e.arguments.every(preset.literal))) continue;
            if(tag(e)!=="BinaryExpression" || spell(e.operatorToken)!=="=" ||
               !(preset.api(e.right,"DialogLastCreated") ||
                 (tag(e.left)==="Identifier" && localNames.has(spell(e.left)) &&
                  (preset.literal(e.right) || ["c_invalidDialogControlId","c_invalidDialogId"].includes(spell(e.right)))))) {
                stable=false;break;
            }
        }
        // A closed preset and the setter prefix above leave the same
        // dialog cursor as a direct allocation. Require an exact child
        // roster even when the editor decorates a child before publishing it.
        if(stable) {
            const members=umsEagerRoster(body,i,preset,{tag,spell,call,localNames,safeArguments});
            if(members.length) eagerChildren.push([spell(bind.left),members]);
            else if(!helper && projectedRosters) {
                const roster=umsProjectedRoster(body,j,i,preset,{tag,spell,call,localNames});
                if(roster) projectedRosters.push(roster);
                else {
                    const bounded=umsBoundedRoster(body,j,i,preset,{tag,spell,call,localNames,stockType,sdkUI});
                    if(bounded) boundedRosters.push(bounded);
                }
            }
        }
        if(stable) output.push([spell(bind.left),chain,call(make),bind.pos]);
    }
}

// Prove that a local copy of a startup dialog is borrowed solely as
// the parent of new controls. This proves nothing about those controls'
// own persistence, so only the fixed-window verifier consumes this fact.
function umsWindowBorrow(ref,{tag,spell,call,defs,sdkUI,hiddenCalls}) {
    const set=ref.parent, stmt=set.parent;
    if(set.right!==ref || spell(set.operatorToken)!=="=" || tag(set.left)!=="Identifier" ||
       tag(stmt)!=="ExpressionStatement" || stmt.expression!==set) return false;
    const fn=stmt.parent?.parent, alias=spell(set.left);
    if(tag(fn)!=="FunctionDeclaration" || fn.parameters.some(p=>spell(p.name)===alias)) return false;
    const local=fn.body.statements.find(s=>tag(s)==="VariableDeclaration" && spell(s.name)===alias);
    if(!local || local.initializer || spell(local.type)!=="int" || local.pos>=stmt.pos) return false;
    const helpers=new Set();
    const valid=umsEveryNode(fn.body,n=>{
        if(tag(n)!=="Identifier" || spell(n)!==alias || n===local.name || n===set.left) return true;
        const invoke=n.parent;
        if(n.pos<set.end || tag(invoke)!=="CallExpression") return false;
        if(!umsDirectWindowParent(n,{tag,spell,call,defs,sdkUI,hiddenCalls})) return false;
        helpers.add(call(invoke));
        return true;
    });
    return valid && helpers.size ? [...helpers] : null;
}

function umsDirectWindowParent(ref,{tag,spell,call,defs,sdkUI,hiddenCalls}) {
    const invoke=ref.parent;
    if(tag(invoke)!=="CallExpression") return false;
    const name=call(invoke), helper=defs.get(name), slot=invoke.arguments.indexOf(ref);
    if(slot<0 || !helper?.body || hiddenCalls.has(name) ||
       helper.parameters.length!==invoke.arguments.length || spell(helper.type)!=="void") return false;
    const param=helper.parameters[slot];
    if(spell(param.type)!=="int") return false;
    let uses=0;
    const safe=umsEveryNode(helper.body,use=>{
        if(tag(use)!=="Identifier" || spell(use)!==spell(param.name)) return true;
        const make=use.parent;
        if(call(make)!=="DialogControlCreate" || !sdkUI(make) || make.arguments[0]!==use) return false;
        uses++;
        return true;
    });
    return safe && uses>0;
}

// A private helper may run after an earlier wait in its caller. The
// window and every child must be published in a single non-yielding run.
function umsAtomicWindow(body,route,tail,out,{tag,spell,call,preset,sdkUI,localNames,stockType,defs,hiddenCalls}) {
    if(!body.length || !preset.api(body[0].expression,"DialogCreate") ||
       !body[0].expression.arguments.every(preset.literal)) return;
    const allowed=new Set(["DialogCreate","DialogLastCreated","DialogControlLastCreated",
        "DialogSetImageVisible","DialogSetVisible","DialogControlSetPositionRelative",
        "PlayerGroupAll","Color","ColorWithAlpha","StringExternal","IntToText","StringToText",
        "libNtve_gf_SetDialogItemStyle"]);
    let parent, pending=false;
    const children=[];
    for(const stmt of body) {
        if(tag(stmt)!=="ExpressionStatement") return;
        const e=stmt.expression;
        if(tag(e)==="BinaryExpression") {
            if(spell(e.operatorToken)!=="=" || tag(e.left)!=="Identifier" || localNames.has(spell(e.left))) return;
            if(!parent && preset.api(e.right,"DialogLastCreated")) parent=spell(e.left);
            else if(pending && preset.api(e.right,"DialogControlLastCreated")) {
                children.push(spell(e.left));
                pending=false;
            } else return;
            continue;
        }
        if(pending || tag(e)!=="CallExpression") return;
        const creates=stockType(e);
        if(creates) {
            if(!parent || !preset.api(e.arguments[0],"DialogLastCreated")) return;
            pending=true;
        } else if(stmt!==body[0] && !["DialogSetImageVisible","DialogSetVisible",
            "DialogControlSetPositionRelative","libNtve_gf_SetDialogItemStyle"].includes(call(e))) return;
        if(!umsEveryNode(e,n=>{
            if(tag(n)==="BinaryExpression") return spell(n.operatorToken)==="+";
            if(tag(n)!=="CallExpression") return !["PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(n)) ||
                spell(n.operator)==="-";
            const name=call(n);
            return !defs.has(name) && !hiddenCalls.has(name) &&
                ((n===e && creates) || allowed.has(name)) && (n===e || !name.startsWith("Dialog") ||
                name==="DialogLastCreated" || name==="DialogControlLastCreated");
        })) return;
    }
    if(!parent || pending || !children.length || new Set(children).size!==children.length) return;
    // The caller must not borrow a cursor that becomes invalid on retirement.
    if(!umsAtomicExit(tail,{tag,spell,call,stockType,defs,hiddenCalls})) return;
    out.push([parent,route,children]);
}

// Follow direct setup calls until both engine cursors have been replaced.
// A constructor in a branch or a zero-trip loop cannot prove replacement.
function umsAtomicExit(tail,{tag,spell,call,stockType,defs,hiddenCalls}) {
    const transparent=new Set(["Color","ColorWithAlpha","PlayerGetColorIndex","CatalogReferenceSet",
        "libNtve_gf_ConvertPlayerColorToColor","libNtve_gf_ConvertColorToString","PlayerGroupAll",
        "StringExternal","IntToText","StringToText"]);
    let window=false, child=false;
    const visiting=new Set();
    function scan(list) {
        for(const stmt of list) {
            if(window && child) return true;
            const root=tag(stmt)==="ExpressionStatement" && stmt.expression;
            const name=call(root);
            if(!umsEveryNode(stmt,n=>{
                if(tag(n)!=="CallExpression") return true;
                const id=call(n);
                if(hiddenCalls.has(id)) return false;
                if(defs.has(id)) return n===root && !n.arguments.length && !visiting.has(id);
                if(id==="DialogLastCreated") return window;
                if(id==="DialogControlLastCreated") return child;
                if(n===root && (id==="DialogCreate" || id==="DialogControlCreate" || stockType(n))) return true;
                return transparent.has(id) || (window && ["DialogSetVisible","DialogSetImageVisible",
                    "DialogSetPositionRelative","DialogSetPosition"].includes(id));
            })) return false;
            if(defs.has(name)) {
                const fn=defs.get(name);
                if(!fn?.body || visiting.size>32 || fn.body.statements.some(s=>
                    !umsEveryNode(s,n=>tag(n)!=="ReturnStatement"))) return false;
                visiting.add(name);
                if(!scan(fn.body.statements)) return false;
                visiting.delete(name);
            } else if(name==="DialogCreate") window=true;
            else if(name==="DialogControlCreate" || (root && stockType(root))) child=true;
        }
        return true;
    }
    return scan(tail);
}

// This is an ownership proof only. The typed control verifier checks each
// setter and the packed verifier checks the actual factory assignment order.
function umsEagerRoster(body,start,preset,{tag,spell,call,localNames,safeArguments}) {
    const members=[], named=[];
    const owner=field(body[start].expression.left);
    const setup=new Set(["DialogControlSetVisible","DialogControlSetEnabled",
        "libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemImage2",
        "libNtve_gf_SetDialogItemImageType","libNtve_gf_SetDialogItemRenderPriority"]);
    function field(n) {
        const base=tag(n)==="PropertyAccessExpression"?n.expression:n;
        return tag(base)==="Identifier" && !localNames.has(spell(base)) ? spell(n):"";
    }
    let pending=false;
    for(let k=start+1;k<body.length;k++) {
        const stmt=body[k], e=stmt.expression;
        if(k===body.length-1 && tag(stmt)==="ReturnStatement" && tag(e)==="TrueKeyword") break;
        if(tag(stmt)!=="ExpressionStatement") return [];
        const name=call(e);
        if(pending) {
            if(setup.has(name) && preset.api(e,name) &&
               preset.api(e.arguments[0],"DialogControlLastCreated") &&
               e.arguments.slice(1).every(a=>preset.literal(a)||preset.all(a))) continue;
            if(tag(e)!=="BinaryExpression" || spell(e.operatorToken)!=="=" ||
               !preset.api(e.right,"DialogControlLastCreated")) return [];
            const key=field(e.left);
            if(!key || members.includes(key)) return [];
            members.push(key);
            pending=false;
            continue;
        }
        if(preset.setter(e)) continue;
        if(owner && ["DialogSetVisible","DialogSetEnabled"].includes(name) &&
           preset.api(e,name) && field(e.arguments[0])===owner && preset.all(e.arguments[1]) &&
           ["TrueKeyword","FalseKeyword"].includes(tag(e.arguments[2]))) continue;
        if(preset.api(e,"DialogControlSetPositionRelative") && members.length &&
           members.slice(0,-1).includes(field(e.arguments[0])) && preset.all(e.arguments[1]) &&
           preset.api(e.arguments[3],"DialogControlLastCreated") &&
           [2,4,5,6].every(j=>preset.literal(e.arguments[j]))) continue;
        if(!(name==="DialogControlCreate" || name.startsWith("libNtve_gf_CreateDialogItem")) ||
           !preset.api(e,name) ||
           !safeArguments(e.arguments.slice(1))) return [];
        if(!preset.api(e.arguments[0],"DialogLastCreated")) {
            if(!owner || field(e.arguments[0])!==owner) return [];
            named.push(e);
        }
        pending=true;
    }
    if(!pending && named.length) preset.namedRosters.set(owner,new Set(named));
    return pending?[]:members;
}

// A projected array may have an unbound decorative tail. Keep the entire
// constructor sequence so the packed verifier can compare every argument.
function umsProjectedRoster(body,first,start,preset,{tag,spell,call,localNames}) {
    const owner=spell(body[start].expression.left);
    const slots=[], seen=new Set(), recipe=[];
    const values=new Map([["StringExternal",1],["Color",3],["ColorWithAlpha",4]]);
    function constant(a) {
        if(preset.literal(a)) return !localNames.has(spell(a));
        const name=call(a);
        return values.has(name) && preset.available(name) && !localNames.has(name) &&
            values.get(name)===a.arguments.length && a.arguments.every(x=>preset.literal(x));
    }
    let pending="", visible=false;
    for(let i=first;i<body.length;i++) {
        const stmt=body[i], e=stmt.expression;
        if(i===body.length-1 && tag(stmt)==="ReturnStatement" && tag(e)==="TrueKeyword") break;
        if(tag(stmt)!=="ExpressionStatement") return;
        recipe.push(spell(e));
        if(i<=start) continue;
        const name=call(e);
        if(!pending) {
            if(!["libNtve_gf_CreateDialogItemImage","libNtve_gf_CreateDialogItemLabel"].includes(name) ||
               !preset.api(e,name) || !preset.api(e.arguments[0],"DialogLastCreated") ||
               !e.arguments.slice(1).every(constant)) return;
            pending=name.slice("libNtve_gf_CreateDialogItem".length);
            visible=false;
            continue;
        }
        if(!visible && preset.api(e,"DialogControlSetVisible") &&
           preset.api(e.arguments[0],"DialogControlLastCreated") && preset.all(e.arguments[1]) &&
           ["TrueKeyword","FalseKeyword"].includes(tag(e.arguments[2]))) {
            visible=true;
            continue;
        }
        if(tag(e)!=="BinaryExpression" || spell(e.operatorToken)!=="=" ||
           !preset.api(e.right,"DialogControlLastCreated") || tag(e.left)!=="ElementAccessExpression") return;
        const base=e.left.expression, slot=spell(e.left.argumentExpression);
        if(tag(base)!=="Identifier" || localNames.has(spell(base)) ||
           !/^(0|[1-9]\d{0,8})$/.test(slot) || seen.has(spell(base)+":"+slot)) return;
        seen.add(spell(base)+":"+slot);
        slots.push([spell(base)+"[i0]",slot,pending]);
        pending="";
    }
    if(slots.length && !(pending && visible)) return [owner,slots,recipe];
}

// Prove one contiguous creation phase ending at the first suspension.
// A loop contributes one AST publication but several physical control slots.
// The compiler must also check this sequence against the actual replay body.
function umsBoundedRoster(body,first,start,preset,{tag,spell,call,localNames,stockType,sdkUI}) {
    const owner=spell(body[start].expression.left), named=[], slots=[], recipe=[];
    const field=n=>tag(n)==="Identifier" ? !localNames.has(spell(n)) :
        tag(n)==="PropertyAccessExpression" && field(n.expression);
    const plain=(e,name)=>call(e)===name && preset.available(name) && !localNames.has(name);
    const values=new Set(["DialogLastCreated","DialogControlLastCreated","DialogGetWidth",
        "DialogGetHeight","PlayerGroupAll","Color","ColorWithAlpha","StringToText","StringExternal"]);
    function argumentsSafe(e) {
        return umsEveryNode(e,n=>tag(n)!=="CallExpression" || n===e ||
            (values.has(call(n)) && plain(n,call(n))));
    }
    function scan(list,loop) {
        const before=slots.length;
        for(let i=0;i<list.length;i++) {
            const stmt=list[i], e=stmt.expression;
            if(!loop && tag(stmt)==="ReturnStatement" && tag(e)==="TrueKeyword") break;
            if(!loop && tag(stmt)==="ExpressionStatement" && plain(e,"Wait") &&
               e.arguments.length===2 && preset.literal(e.arguments[0]) &&
               spell(e.arguments[1])==="c_timeGame") break;
            if(!loop) recipe.push(spell(stmt));
            if(!loop && tag(stmt)==="ForStatement" && tag(stmt.statement)==="Block") {
                if(!scan(stmt.statement.statements,stmt)) return false;
                continue;
            }
            if(tag(stmt)!=="ExpressionStatement" || !argumentsSafe(e)) return false;
            if(tag(e)==="BinaryExpression" && tag(e.left)==="Identifier" &&
               localNames.has(spell(e.left)) && ["=","+="].includes(spell(e.operatorToken)) &&
               preset.literal(e.right)) continue;
            const kind=stockType(e) || (preset.api(e,"DialogControlCreate") &&
                spell(e.arguments[1])==="c_triggerControlTypeProgressBar" &&
                preset.available(spell(e.arguments[1])) && spell(e.arguments[1]));
            if(!kind) {
                if(preset.setter(e)) continue;
                if(!sdkUI(e) || !/^(?:DialogControl(?:FadeTransparency|Set\w+)|libNtve_gf_SetDialogItem\w+)$/.test(call(e))) return false;
                continue;
            }
            if(!sdkUI(e) || !e.arguments.length) return false;
            const host=e.arguments[0];
            if(!preset.api(host,"DialogLastCreated")) {
                if(!field(host) || spell(host)!==owner) return false;
                named.push(e);
            }
            const stmt2=list[++i], bind=stmt2?.expression;
            if(!stmt2 || tag(stmt2)!=="ExpressionStatement" || tag(bind)!=="BinaryExpression" ||
               spell(bind.operatorToken)!=="=" || !preset.api(bind.right,"DialogControlLastCreated")) return false;
            if(!loop) recipe.push(spell(stmt2));
            const lhs=bind.left;
            if(tag(lhs)==="ElementAccessExpression") {
                if(!field(lhs.expression) || (loop && tag(lhs.argumentExpression)==="NumericLiteral")) return false;
                const range=umsCellRange(lhs,{tag,spell});
                if(!range || range[0]>range[1] || range[1]>=512) return false;
                slots.push([spell(lhs.expression)+"[i0]",...range,kind]);
            } else {
                if(loop || !field(lhs)) return false;
                slots.push([spell(lhs),0,0,kind]);
            }
        }
        return slots.length>before;
    }
    if(!scan(body.slice(start+1),null) || !slots.some(s=>s[2]>s[1])) return;
    if(named.length) preset.namedRosters.set(owner,new Set(named));
    const locals=body.slice(0,first).filter(s=>tag(s)!=="IfStatement" &&
        !(tag(s)==="ExpressionStatement" && call(s.expression)==="UISetCursorVisible"));
    return [owner,slots,[...locals,...body.slice(first,start+1)].map(s=>spell(s)).concat(recipe)];
}
