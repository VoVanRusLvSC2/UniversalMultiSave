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
    const releases=new Set(), permanent=new Map();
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
    if(strict && (snippet || ["PingDestroy","PingSetPosition","PingGetPosition","PingGetUnit",
        "PingSetDuration","PingGetDuration","GameGetMissionTime"].some(id=>shadow.has(id)))) return null;
    const initName=strict ? umsStartupSymbols(file,tag,spell).globals : "";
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
    // A permanent marker needs no release when the only writer runs once
    // on a private elapsed-time subscription. Reset and replay still use the
    // ordinary persistent marker runtime, with the same position readback.
    function elapsedOnce(write) {
        const block=write.parent?.parent, fn=block?.parent;
        if(tag(fn)!=="FunctionDeclaration" || fn.body!==block || fn.parent!==file ||
            spell(fn.type)!=="bool" || !/^gt_\w+_Func$/.test(spell(fn.name))) return false;
        const callback=spell(fn.name), handle=callback.slice(0,-5), setup=handle+"_Init";
        const main=umsStartupSymbols(file,tag,spell).entry;
        const counts=new Map([handle,callback,setup,"InitTriggers",main].map(k=>[k,0]));
        if(counts.size!==5 || ["TriggerCreate","TriggerAddEventTimeElapsed"].some(n=>shadow.has(n))) return false;
        const stack=[file];
        let literal=0, declared=false, initialized=false, registered=false, started=false;
        while(stack.length) {
            const n=stack.pop(), p=n.parent;
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(call(n)==="TriggerFind" || (call(n)==="TriggerCreate" &&
               (n.arguments.length!==1 || tag(n.arguments[0])!=="StringLiteral"))) return false;
            if(tag(n)==="StringLiteral" && spell(n)==='"'+callback+'"') literal++;
            if(tag(n)!=="Identifier") continue;
            const id=spell(n);
            if(!counts.has(id)) continue;
            counts.set(id,counts.get(id)+1);
            if(id===handle && tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
                spell(p.type)==="trigger" && !p.initializer) declared=true;
            if(id===setup && tag(p)==="FunctionDeclaration" && p.body && !p.parameters.length) {
                const list=p.body.statements;
                if(list.length!==2) return false;
                const create=list[0].expression, add=list[1].expression;
                if(tag(create)!=="BinaryExpression" || spell(create.left)!==handle ||
                   spell(create.operatorToken)!=="=" || call(create.right)!=="TriggerCreate" ||
                   create.right.arguments.length!==1 || spell(create.right.arguments[0])!=='"'+callback+'"' ||
                   call(add)!=="TriggerAddEventTimeElapsed" || add.arguments.length!==3 ||
                   spell(add.arguments[0])!==handle || !/^\d+(?:\.\d+)?$/.test(spell(add.arguments[1])) ||
                   spell(add.arguments[2])!=="c_timeGame") return false;
                registered=true;
            }
            if((id===setup || id==="InitTriggers") && call(p)===id) {
                const body=p.parent?.parent, caller=body?.parent;
                if(tag(caller)!=="FunctionDeclaration" || caller.body!==body || p.parent.expression!==p ||
                    p.arguments.length || spell(caller.name)!==(id===setup?"InitTriggers":main)) return false;
                if(id===setup) initialized=true;
                else started=true;
            }
        }
        return declared && registered && initialized && started && literal===1 && counts.get(handle)===3 &&
            counts.get(callback)===1 && counts.get(setup)===2 && counts.get("InitTriggers")===2 && counts.get(main)===1;
    }
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(strict && tag(node)==="Identifier" && globals.has(spell(node))) {
            const id=spell(node), p=node.parent;
            if(call(p)==="PingDestroy" && p.arguments.length===1 && p.arguments[0]===node)
                releases.add(id);
            else if(tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=") {
                if(spell(p.right)==="c_invalidPingId") {
                    let fn=p;
                    while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
                    if(!fn || spell(fn.name)!==initName) unsafe.add(id);
                } else if(call(p.right)!=="PingLastCreated") unsafe.add(id);
            } else if(tag(p)!=="VariableDeclaration" || p.name!==node) unsafe.add(id);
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
        if(strict==="readback" && scalar && choice && Number(choice[1])===0)
            permanent.set(id,node);
        if(strict && (recipes.has(id) || !choice || (strict!=="readback" && Number(choice[1])!==0))) unsafe.add(id);
        if(!choice || (recipes.has(id) && String(recipes.get(id))!==String(choice))) unsafe.add(id);
        else recipes.set(id,choice);
    }
    return JSON.stringify([...recipes].filter(([id])=>!unsafe.has(id) && !locals.has(roots.get(id)) &&
        (!strict || releases.has(id) || (permanent.has(id) && elapsedOnce(permanent.get(id)))))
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
                const left=reach(prev.thenStatement.statements || [prev.thenStatement],found);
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
function umsStorage(text,sizes,allGlobals=false) {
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
        if(tag(n)==="VariableDeclaration" && (allGlobals || /^(?:gv|gt)_/.test(spell(n.name))) &&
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
    const refs=new Set(), ops=[], locals=[], pins=[];
    let binding=null, claim="", last=null;
    const cursorReads=[], claimedItems=[], localSites=[];
    const anonymous=new Map(), published=new Set();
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
            if(!expr.arguments.every(literal) || !assign(bind) || !umsClaimedLastCreated(bind,false,tag,spell)) return null;
            key=spell(bind.left);
            if(!/^gv_\w+$/.test(key)) return null;
            binding=[i,spell(nodes[i])];
            if (spell(bind.right.expression)==="UMSL47_Claim") claim=spell(bind.right.arguments[0]);
            ops.push([phase,spell(node)],[phase,spell(nodes[i])]);
            continue;
        }
        if(fn===image || fn==="libNtve_gf_CreateDialogItemLabel") {
            const parent=spell(expr.arguments[0]);
            if(!key && /^gv_\w+$/.test(parent)) key=parent;
            if(!key || !(parent===key || (owns && parent==="DialogLastCreated()")) ||
               !expr.arguments.slice(1).every(literal)) return null;
            last=[phase,i,ops.length,spell(node)];
            // Keep the invocation's own panel through asynchronous companion
            // triggers. Only rewrite the parent expression of this constructor.
            if (owns && phase>1 && parent==="DialogLastCreated()") {
                const target=expr.arguments[0];
                const rewrite=id=>(text.slice(node.pos,target.pos)+id+text.slice(target.end,node.end)).trim();
                pins.push([i,spell(node),rewrite("uwSequenceOwner48")]);
                ops.push([phase,rewrite(key)]);
                created=true;
                continue;
            }
            created=true;
        } else if(assign(expr) && (control(expr.right) || umsClaimedLastCreated(expr,true,tag,spell)) && created) {
            const ref=spell(expr.left);
            if(last) published.add(last[2]);
            refs.add(ref);
            if(ref.startsWith("lv_")) {
                locals.push(ref);
                // Only a direct capture from this same literal constructor can
                // be reconstructed without reading an old integer handle.
                if(owns && tag(expr.left)==="Identifier" && control(expr.right) && last &&
                   last[0]===phase && last[1]+1===i && fn==="") {
                    localSites.push([phase,ref,i,spell(node),ops.length]);
                }
            }
            else if(fn==="" && tag(expr.right)==="CallExpression" &&
                    spell(expr.right.expression)==="UMSL47_Claim" &&
                    umsClaimedLastCreated(expr,true,tag,spell)) {
                const address=spell(expr.right.arguments[0]);
                // A second publication needs a distinct lifetime, not a second
                // reader of the first child's frame record.
                if(claimedItems.some(item=>item[1]===ref || item[2]===address)) return null;
                claimedItems.push([phase,ref,address,i,spell(node),ops.length]);
            }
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
            // The resumed stack has a different implicit cursor. Associate
            // each post-wait read with its own last literal constructor.
            const item=expr.arguments[0];
            // Capture the anonymous control at creation, before another
            // worker can replace the last-created cursor during a wait.
            if(last && phase===last[0] && control(item)) anonymous.set(last[2],last);
            if(owns && last && phase>last[0] && spell(item)==="DialogControlLastCreated()") {
                const replacement=(text.slice(node.pos,item.pos)+"uwSequenceItem50"+
                                   text.slice(item.end,node.end)).trim();
                cursorReads.push([last,i,ops.length,spell(node),replacement]);
            }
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
    const localItems=localSites.filter(([step,id,i])=>{
        if(step>=phase || locals.filter(n=>n===id).length!==1) return false;
        // A reference before capture, after release, or escaping via a
        // helper requires an independent lifetime proof. Keep it out.
        const writer=nodes[i].expression.left;
        const uses=new Set([writer]);
        for(let j=0;j<nodes.length;j++) {
            const stmt=nodes[j], e=stmt.expression;
            if(j<i && assign(e) && spell(e.left)===id && spell(e.right)==="c_invalidDialogControlId")
                uses.add(e.left);
            if(j<=i) continue;
            const fn=call(stmt);
            if(fn==="DialogDestroy") break;
            if(["DialogControlFadeTransparency","Fade","libNtve_gf_SetDialogItemDesaturated",
                "libNtve_gf_SetDialogItemDesaturationColor","libNtve_gf_SetDialogItemStyle",
                "libNtve_gf_SetDialogItemText"].includes(fn) && e.arguments.length && spell(e.arguments[0])===id)
                uses.add(e.arguments[0]);
        }
        return uses.size>1 && umsEveryNode(file,n=>tag(n)!=="Identifier" || spell(n)!==id || uses.has(n));
    });
    const anonymousItems=[...anonymous.values()].filter(([step,,op])=>step<phase && !published.has(op));
    return JSON.stringify({key,ops,owns,locals,audiences:[...audiences],binding,pins,claim,cursorReads,claimedItems,localItems,anonymousItems});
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
    // A replacement body can grant resources or dispatch gameplay events
    // even if its call has exactly the shape of the stock visual helper.
    const visualCalls=["Color","Point","ActorSend","libNtve_gf_CreateActorAtPoint",
        "libNtve_gf_ActorLastCreated","libNtve_gf_SetPosition","libNtve_gf_SetScale",
        "libNtve_gf_SetRotation","libNtve_gf_SetTintColor"];
    if(visualCalls.some(id=>named.has(id))) return null;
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
            // The counter indexes the saved recipe. Its sole writer must be
            // the append statement, even when other functions use the array.
            if(tag(n)==="Identifier" && spell(n)===count && n!==bump.left.expression) {
                if(tag(n.parent)==="VariableDeclaration" && n.parent.name===n && n.parent.parent===file) continue;
                let access=n.parent;
                if(tag(access)!=="ElementAccessExpression" || access.expression!==n) return null;
                while(tag(access.parent)==="ParenthesizedExpression") access=access.parent;
                const use=access.parent;
                if(tag(use)==="BinaryExpression" && use.left===access &&
                   ["=","+=","-=","*=","/=","%=","<<=",">>=","&=","|=","^="].includes(spell(use.operatorToken))) return null;
                if(["PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(use)) &&
                   /\+\+|--/.test(spell(use))) return null;
            }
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
function umsCampaignPings(text,checked=false) {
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
    if(checked) return JSON.stringify(umsStaticMarkers(file,recipes,unsafe,{tag,spell,call}));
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
