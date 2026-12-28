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
        if (call(value)==="UMSL47_Claim") {
            const bind={left:lhs,right:value};
            if (umsClaimedLastCreated(bind,false,tag,spell)) source="DialogLastCreated()";
            if (umsClaimedLastCreated(bind,true,tag,spell)) source="DialogControlLastCreated()";
        }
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
                || !((["DialogControlLastCreated","UMSL47_DialogControlLastCreated"].includes(call(assign.right))
                      && assign.right.arguments.length===0)
                     || umsClaimedLastCreated(assign,true,tag,spell))) continue;
            const [parent,...args]=ctor.arguments;
            if (tag(parent)!=="Identifier" || !args.every(literal) ||
                    tag(args[6])!=="StringLiteral" || spell(args[6]).length<=2) continue;
            sites.push([ctor.expression.pos,ctor.end,stmt.end,spell(assign.left),spell(parent)]);
        }
    }
    return JSON.stringify({sites,writes,drops,hidden});
}

// A lowered parameter can still be an integer in the Galaxy type system.
// Require a single direct copy and only SDK uses in the control position.
// Any ambiguous read (including a use as a number) invalidates the proof.
function umsFrameControls(text, variables, fields, hidden) {
    const file=umsAnalysisFile("frame.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const candidates=new Set(JSON.parse(variables)), controls=new Set(JSON.parse(fields));
    const shadows=new Set(JSON.parse(hidden)), writers=new Map(), reads=new Map();
    const stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,child=>{stack.push(child);});
        if (tag(node)!=="Identifier") continue;
        const id=spell(node), p=node.parent;
        if (!candidates.has(id)) continue;
        if (tag(p)==="BinaryExpression" && p.left===node && tag(p.operatorToken)==="EqualsToken" &&
            tag(p.right)==="Identifier" && controls.has(spell(p.right)) &&
            tag(p.parent)==="ExpressionStatement" && tag(p.parent.parent)==="Block" &&
            !writers.has(id)) {
            writers.set(id,p.parent);
            continue;
        }
        if (tag(p)==="CallExpression" && p.arguments[0]===node && tag(p.expression)==="Identifier") {
            const fn=spell(p.expression), sdk=fn.replace(/^UMSX_/,"");
            if (!shadows.has(fn) && !shadows.has(sdk) && umsControlArities.get(sdk)===p.arguments.length) {
                if (!reads.has(id)) reads.set(id,[]);
                reads.get(id).push(node);
                continue;
            }
        }
        candidates.delete(id);
    }
    // A copy in a conditional block dominates later uses in that block
    // and its descendants. Sibling branches or a use after the join do
    // not inherit this proof, even if they follow the copy in the file.
    return JSON.stringify([...candidates].filter(name=>{
        const writer=writers.get(name);
        if (!writer || !reads.has(name)) return false;
        return reads.get(name).every(use=>{
            if (use.pos<writer.end) return false;
            for (let n=use.parent;n;n=n.parent) {
                if (n===writer.parent) return true;
            }
            return false;
        });
    }).map(name=>[name,spell(writers.get(name).expression.right)]));
}

// Only statements directly inside a block can safely acquire a sibling
// observation. An unbraced if/loop body must not leak its effect outside.
function umsActionStatements(text) {
    const file=umsAnalysisFile("actions.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "null";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const stack=[file], rows=[];
    while(stack.length) {
        const node=stack.pop();
        if(tag(node)==="ExpressionStatement" && tag(node.parent)==="Block") {
            const expr=node.expression;
            const name=tag(expr)==="CallExpression" && tag(expr.expression)==="Identifier"
                ? text.slice(expr.expression.pos,expr.expression.end).trim() : "";
            rows.push([node.pos,node.end,name]);
            continue;
        }
        sdk_utils.forEachChild(node,child=>{stack.push(child);});
    }
    return JSON.stringify(rows.sort((a,b)=>a[0]-b[0]));
}

// An unassigned emitter still affects the world. Require a reproducible
// region at every creation site before opting a fieldless script in.
function umsAnonymousVision(text, placed) {
    const file=umsAnalysisFile("anonymous-vision.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "null";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const allowed=new Set(JSON.parse(placed).map(String));
    const reserved=new Set(["VisRevealerCreate","VisRevealerLastCreated","VisRevealerEnable",
        "VisRevealerDestroy","RegionFromId","RegionEntireMap","RegionPlayableMap","RegionRect","RegionCircle"]);
    const constructors=new Map([["RegionEntireMap",0],["RegionPlayableMap",0],
        ["RegionRect",4],["RegionCircle",2]]);
    const output=[], stack=[file];
    while(stack.length) {
        const node=stack.pop();
        if(tag(node)==="FunctionDeclaration" && node.body && reserved.has(spell(node.name))) return "null";
        if(tag(node)==="CallExpression" && tag(node.expression)==="Identifier" &&
           spell(node.expression)==="VisRevealerCreate") {
            const region=node.arguments[1];
            if(node.arguments.length!==2 || tag(node.parent)!=="ExpressionStatement" ||
               tag(region)!=="CallExpression" || tag(region.expression)!=="Identifier") return "null";
            const name=spell(region.expression), args=region.arguments;
            if(name==="RegionFromId") {
                if(args.length!==1 || tag(args[0])!=="NumericLiteral" || !allowed.has(spell(args[0]))) return "null";
            } else if(constructors.get(name)!==args.length) return "null";
            output.push([node.expression.pos,node.expression.end,name]);
        }
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
    }
    return JSON.stringify(output);
}

// Only direct, non-cliff reveals with reconstructible geometry may be
// replaced. Preserve every argument expression at its original call site.
function umsRevealDurations(text, placed) {
    const file=umsAnalysisFile("reveal-durations.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "null";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const allowed=new Set(JSON.parse(placed).map(String));
    const shapes=new Map([["RegionEntireMap",0],["RegionPlayableMap",0],["RegionRect",4],["RegionCircle",2]]);
    const stack=[file], out=[];
    while(stack.length) {
        const node=stack.pop();
        if(tag(node)==="FunctionDeclaration" && node.body &&
           (shapes.has(spell(node.name)) || ["RegionFromId","VisRevealArea"].includes(spell(node.name)))) return "null";
        if(tag(node)==="CallExpression" && tag(node.expression)==="Identifier" &&
           spell(node.expression)==="VisRevealArea" && node.arguments.length===4 &&
           tag(node.parent)==="ExpressionStatement" && tag(node.arguments[3])==="FalseKeyword") {
            const region=node.arguments[1];
            if(tag(region)==="CallExpression" && tag(region.expression)==="Identifier") {
                const name=spell(region.expression), args=region.arguments;
                if(shapes.get(name)===args.length || (name==="RegionFromId" && args.length===1 &&
                   tag(args[0])==="NumericLiteral" && allowed.has(spell(args[0]))))
                    out.push([node.expression.pos,node.expression.end,name]);
            }
        }
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
    }
    return JSON.stringify(out);
}
