// Only value reads accepted by the continuation compiler can be
// substituted by an already evaluated caption during reconstruction.
function umsCaptionTerm(node,tag,spell) {
    const visit=n=>{
        if (tag(n)==="ParenthesizedExpression") return visit(n.expression);
        if (tag(n)==="BinaryExpression" && spell(n.operatorToken)==="+")
            return visit(n.left) && visit(n.right);
        if (tag(n)!=="CallExpression" || n.arguments.length!==1) return false;
        const value=n.arguments[0], name=spell(n.expression);
        if (name==="StringExternal" || name==="StringToText") return tag(value)==="StringLiteral";
        if (name!=="IntToText") return false;
        return tag(value)==="Identifier" || (tag(value)==="ElementAccessExpression" &&
            tag(value.expression)==="Identifier" && tag(value.argumentExpression)==="NumericLiteral");
    };
    return visit(node);
}

// Only native constructors with immutable arguments may run again in the
// gap before LastCreated is assigned. Arbitrary helpers and expressions
// have no such guarantee, even if they return the same Galaxy type.
function umsPendingUI(text, delay="0") {
    const clock="void Tick(){Wait("+delay+",c_timeGame);}";
    const tick=umsAnalysisFile("tick.galaxy",clock);
    if (tick.parseDiagnostics.length || tick.additionalSyntacticDiagnostics.length ||
        tick.statements.length!==1 || tick.statements[0].body?.statements.length!==1) return null;
    const wait=tick.statements[0].body.statements[0].expression;
    if (wait?.arguments?.length!==2) return null;
    let duration=wait.arguments[0];
    while (sdk_utils.getKindName(duration.kind)==="ParenthesizedExpression") duration=duration.expression;
    if (sdk_utils.getKindName(duration.kind)!=="NumericLiteral" ||
        !/^0(?:[.]0+)?$/.test(clock.slice(duration.pos,duration.end).trim())) return null;
    const file=umsAnalysisFile("pending.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? text.slice(n.pos,n.end).trim() : "";
    const stmts=file.statements[0]?.body?.statements;
    if (!stmts || ![2,3].includes(stmts.length) || !stmts.every(n=>tag(n)==="ExpressionStatement")) return null;
    const ctor=stmts[0].expression, bind=stmts[stmts.length-1].expression;
    if (tag(ctor)!=="CallExpression" || tag(bind)!=="BinaryExpression" ||
        spell(bind.operatorToken)!=="=" ||
        tag(bind.right)!=="CallExpression" || bind.right.arguments.length) return null;
    const fn=spell(ctor.expression);
    const button=fn==="libNtve_gf_CreateDialogItemButton", label=fn==="libNtve_gf_CreateDialogItemLabel";
    const child=fn==="DialogControlCreate" || button || label;
    if (!child && fn!=="DialogCreate") return null;
    if (spell(bind.right.expression)!==(child?"DialogControlLastCreated":"DialogLastCreated")) return null;
    const args=ctor.arguments;
    const constants=[];
    function handle(n) {
        const indices=[];
        while (tag(n)==="ElementAccessExpression") {
            let idx=n.argumentExpression;
            while (tag(idx)==="ParenthesizedExpression") idx=idx.expression;
            if (tag(idx)==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(spell(idx))) {
                indices.unshift([true,spell(idx)]);
            } else if (tag(idx)==="Identifier") {
                indices.unshift([false,spell(idx)]);
            } else return null;
            n=n.expression;
        }
        return tag(n)==="Identifier" ? [spell(n),indices] : null;
    }
    const target=handle(bind.left), parent=child?handle(args[0]):null;
    if (!target || (child && (!parent || target[0]===parent[0]))) return null;
    function literal(n) {
        if (tag(n)==="ParenthesizedExpression") return literal(n.expression);
        if (tag(n)==="PrefixUnaryExpression") return spell(n.operator)==="-" && literal(n.operand);
        if (tag(n)==="Identifier") { constants.push(spell(n)); return true; }
        return tag(n)==="NumericLiteral";
    }
    function textArgument(n) {
        return tag(n)==="CallExpression" && ["StringExternal","StringToText"].includes(spell(n.expression))
            && n.arguments.length===1 && tag(n.arguments[0])==="StringLiteral";
    }
    // Evaluate a computed caption once on the original path. Never read a
    // price or counter again on resume, even if its owning global changed.
    let caption=null;
    function colorArgument(n) {
        if (tag(n)!=="CallExpression") return false;
        const name=spell(n.expression);
        return (name==="Color" && n.arguments.length===3 || name==="ColorWithAlpha" && n.arguments.length===4)
            && n.arguments.every(literal);
    }
    if (child) {
        if (button || label) {
            if (args.length!==(button?9:10) || !args.slice(1,6).every(literal)) return null;
            if (!textArgument(args[6])) {
                if (!umsCaptionTerm(args[6],tag,spell)) return null;
                caption=args[6];
            }
            if (button && (!textArgument(args[7]) || tag(args[8])!=="StringLiteral")) return null;
            if (label && (!colorArgument(args[7]) || !["false","true"].includes(spell(args[8])) || !literal(args[9]))) return null;
        } else if (args.length!==2 || !literal(args[1])) return null;
    } else if (args.length!==6 || !args.slice(0,5).every(literal) || !["true","false"].includes(spell(args[5]))) return null;
    let setup="";
    if (stmts.length===3) {
        const call=stmts[1].expression;
        if (!child || tag(call)!=="CallExpression" || spell(call.expression)!=="DialogControlSetPosition" ||
            call.arguments.length!==5) return null;
        const [getter,group,...coords]=call.arguments;
        if (tag(group)!=="CallExpression" || spell(group.expression)!=="PlayerGroupAll" ||
            group.arguments.length || !coords.every(literal)) return null;
        if (tag(getter)==="CallExpression" && spell(getter.expression)==="DialogControlLastCreated" &&
            !getter.arguments.length) {
            setup=text.slice(call.pos,getter.pos)+"uwHandoffNew"+text.slice(getter.end,call.end)+";";
        } else if (tag(getter)==="Identifier" && spell(getter)===spell(bind.left)) {
            // The assignment follows the setter. The author is targeting
            // the old slot, even if it is still empty on the first run.
            setup=spell(call)+";";
        } else return null;
    }
    const recipe=caption ? text.slice(ctor.pos,caption.pos).trimStart()+"uwHandoffText"+
        text.slice(caption.end,ctor.end) : spell(ctor);
    return JSON.stringify([child,spell(bind.left),[target,parent].filter(Boolean),recipe,constants,setup,spell(caption)]);
}

// Guard the projected creation statement itself, before any use of LastCreated.
// Never touch an author's handler or evaluate the constructor arguments again.
function umsGuardDialogRecipe(body, identity, names, releasePair=false) {
    const source="void Project(){"+body+"\n}";
    const file=umsAnalysisFile("projection.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const constructors=new Set(JSON.parse(names));
    const owner="umsPair"+identity;
    // A window published after static artwork is still private if any of
    // the image allocations fail. Retire the entire unpublished subtree.
    const ops=file.statements[0].body.statements.map(s=>s.expression);
    const action=n=>tag(n)==="CallExpression" ? text(n.expression) : "";
    const end=ops[ops.length-1];
    const images=["libNtve_gf_CreateDialogItemImage","UMSX_libNtve_gf_CreateDialogItemImage"];
    const artTypes=[...images,"libNtve_gf_CreateDialogItemLabel","UMSX_libNtve_gf_CreateDialogItemLabel"];
    const privateArt=!releasePair && action(ops[0])==="DialogCreate" &&
        tag(end)==="BinaryExpression" && text(end.operatorToken)==="=" &&
        action(end.right)==="DialogLastCreated" && ops.slice(1,-1).every(op=>
            (["DialogSetImageVisible","DialogSetTransparency",...artTypes].includes(action(op)) &&
             action(op.arguments[0])==="DialogLastCreated") ||
            (["libNtve_gf_SetDialogItemStyle","UMSX_libNtve_gf_SetDialogItemStyle"].includes(action(op)) &&
             action(op.arguments[0])==="DialogControlLastCreated"));
    let cleanup=0;
    const edits=[], nodes=[file];
    while (nodes.length) {
        const node=nodes.pop();
        sdk_utils.forEachChild(node,child=>{nodes.push(child);});
        if (tag(node)!=="ExpressionStatement") continue;
        const expr=node.expression;
        const assigns=tag(expr)==="BinaryExpression" && text(expr.operatorToken)==="=";
        const invoke=assigns ? expr.right : expr;
        if (tag(invoke)!=="CallExpression" || !constructors.has(text(invoke.expression))) continue;
        const message='"Widget constructor failed '+identity+' '+text(invoke.expression)+'"';
        const fail='DataTableSetString(true,"UMS.VerifyError",'+message+'); return;';
        let value="if ("+text(invoke)+"<=0) { "+fail+" }";
        if (!assigns && ((privateArt && artTypes.includes(action(invoke))) || (releasePair && images.includes(action(invoke))))) {
            // The projected pair has not been published yet. Never leave a
            // newly created, visible window behind on child allocation failure.
            value=owner+"=DialogLastCreated();\n    if ("+text(invoke)+"<=0) { UMSX_DialogDestroy("+owner+"); "+fail+" }";
            cleanup++;
        }
        if (assigns) {
            // Projection allows constant array offsets and simple local cursors.
            // Avoid re-evaluating an arbitrary lvalue even if future recipes widen.
            const stack=[expr.left];
            while (stack.length) {
                const child=stack.pop();
                if (["CallExpression","PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(child))) return null;
                sdk_utils.forEachChild(child,x=>{stack.push(x);});
            }
            value="{ "+text(node)+" if ("+text(expr.left)+"<=0) { "+fail+" } }";
        }
        edits.push([node.pos,node.end,value]);
    }
    let out=source;
    for (const [start,end,edit] of edits.sort((a,b)=>b[0]-a[0]))
        out=out.slice(0,start)+edit+out.slice(end);
    if (releasePair && (cleanup!==1 || body.includes(owner))) return null;
    if (privateArt && cleanup && body.includes(owner)) return null;
    return (releasePair || (privateArt && cleanup) ? "\n    int "+owner+";" : "")+out.slice("void Project(){".length,-2);
}

// A saved selection references an array slot, never a later control ID.
// Account for every writer including declaration initializers and nested
// assignments. Unknown origins and shadowing invalidate the proof.
function umsControlOrigins(source, dimensions, external, dialog=false, auditPages=false) {
    const sentinel=dialog?"c_invalidDialogId":"c_invalidDialogControlId";
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const rank=new Map(JSON.parse(dimensions)), unsafe=new Set(JSON.parse(external));
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const declared=new Set(), origins=new Map(), mixed=new Set();
    function unwrap(n) {
        while (tag(n)==="ParenthesizedExpression") n=n.expression;
        return n;
    }
    function slot(n) {
        let count=0;
        n=unwrap(n);
        while (tag(n)==="ElementAccessExpression") {
            count++;
            n=unwrap(n.expression);
        }
        if (tag(n)!=="Identifier" || !rank.has(text(n))) return "";
        const name=text(n);
        if (rank.get(name)!==count) unsafe.add(name);
        return name;
    }
    function write(dest,rhs) {
        if (!dest) return;
        rhs=unwrap(rhs);
        if (tag(rhs)==="NumericLiteral" && text(rhs)==="0") return;
        if (tag(rhs)==="Identifier" && text(rhs)===sentinel) return;
        let src=slot(rhs);
        if (!dialog && !rank.get(dest) && tag(rhs)==="CallExpression" && !rhs.arguments.length &&
            tag(rhs.expression)==="Identifier" && text(rhs.expression)==="EventDialogControl") src="EventDialogControl";
        if (!src || src===dest || (origins.has(dest) && origins.get(dest)!==src)) mixed.add(dest);
        else origins.set(dest,src);
    }
    // Audit reads separately from assignments. A page may be the target of
    // visibility changes or a reference point for another dialog. An opaque
    // consumer might store the transient engine ID beyond the restore pass.
    const pageReads=new Map(), reserved=new Set(unsafe);
    function pageUse(n) {
        const name=text(n);
        if(!rank.has(name) || n.parent.name===n) return;
        let item=n;
        while(tag(item.parent)==="ElementAccessExpression" && item.parent.expression===item)
            item=item.parent;
        if(!slot(item)) return;
        while(tag(item.parent)==="ParenthesizedExpression") item=item.parent;
        const p=item.parent;
        if(tag(p)==="BinaryExpression" && p.left===item && text(p.operatorToken)==="=") return;
        const fn=tag(p)==="CallExpression" && tag(p.expression)==="Identifier" && text(p.expression);
        let consumer="?";
        if(fn) {
            const pos=p.arguments.indexOf(item), count=p.arguments.length;
            if((pos===0 && ((fn==="DialogSetVisible" && count===3) ||
                (fn==="DialogIsVisible" && count===2))) ||
               (pos===2 && fn==="DialogSetPositionRelative" && count===6)) consumer=fn;
        }
        if(!pageReads.has(name)) pageReads.set(name,new Set());
        pageReads.get(name).add(consumer);
    }
    const todo=[file];
    while (todo.length) {
        const node=todo.pop(), kind=tag(node);
        sdk_utils.forEachChild(node,c=>{todo.push(c);});
        if (auditPages && kind==="Identifier") pageUse(node);
        if (["VariableDeclaration","Parameter","ParameterDeclaration","FunctionDeclaration"].includes(kind) && node.name) {
            const name=text(node.name);
            if(auditPages) reserved.add(name);
            if (name==="EventDialogControl" || name===sentinel) unsafe.add(name);
            if (!rank.has(name)) continue;
            if (kind!=="VariableDeclaration" || node.parent!==file || declared.has(name)) unsafe.add(name);
            else {
                declared.add(name);
                if (node.initializer) write(name,node.initializer);
            }
        }
        if (kind==="BinaryExpression") {
            const op=text(node.operatorToken);
            if (op==="=") write(slot(node.left),node.right);
            else if (["+=","-=","*=","/=","%=","&=","|=","^=","<<=",">>="].includes(op)) {
                const name=slot(node.left);
                if (name) unsafe.add(name);
            }
        }
        if (["PrefixUnaryExpression","PostfixUnaryExpression"].includes(kind) && node.operand &&
            node.operator && ["++","--"].includes(text(node.operator))) unsafe.add(slot(node.operand));
    }
    if (unsafe.has(sentinel)) return "[]";
    const links=[...origins].filter(([dest,src])=>
        declared.has(dest) && !mixed.has(dest) && !unsafe.has(dest) && !unsafe.has(src) &&
        (src==="EventDialogControl" || (declared.has(src) && rank.get(src)>0 && !origins.has(src))));
    if(!auditPages) return JSON.stringify(links);
    return JSON.stringify(links.map(([dest,src])=>{
        const uses=[...(pageReads.get(dest)||[])].sort();
        return [dest,src,uses.some(fn=>fn==="?" || reserved.has(fn)) ? null : uses];
    }));
}

// Specialize a UI-only helper at a literal call site. Only direct statements
// from one block may consume the two LastCreated results.
function umsImageBuilders(source, withOwnership=false, hideControl=false) {
    const pairSites=new Map();
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" ? text(n.expression) : "";
    const assignment=n=>tag(n)==="BinaryExpression" && text(n.operatorToken)==="=";
    const expr=n=>tag(n)==="ExpressionStatement" ? n.expression : null;
    const functions=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body);
    const shadow=new Set(functions.map(f=>text(f.name)));
    const globals=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration").map(n=>text(n.name)));
    const image="libNtve_gf_CreateDialogItemImage";
    const actions=new Set(["DialogCreate","DialogSetVisible","DialogSetImageVisible",image]);
    const pure=new Set(["DialogLastCreated","PlayerGroupAll","StringToText","Color","ColorWithAlpha"]);
    if ([...actions,...pure,"DialogControlLastCreated"].some(name=>shadow.has(name))) return "{}";
    const recipes=new Map(), candidates=new Map(), used=new Map();
    function literal(n) {
        return ["NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))
            || (tag(n)==="PrefixUnaryExpression" && text(n.operator)==="-" && tag(n.operand)==="NumericLiteral");
    }
    function render(n,params,locals) {
        if (literal(n)) return text(n);
        if (tag(n)==="Identifier") {
            if (params.has(text(n))) return params.get(text(n));
            if (text(n).startsWith("c_") && !locals.has(text(n))) return text(n);
        }
        if (pure.has(call(n))) {
            const args=n.arguments.map(a=>render(a,params,locals));
            if (args.every(Boolean)) return call(n)+"("+args.join(", ")+")";
        }
        return null;
    }
    function project(fn,params) {
        const statements=fn.body.statements, locals=new Set(), lines=[];
        let created=false, child=false;
        for (const stmt of statements) {
            if (tag(stmt)==="VariableDeclaration" && text(stmt.type)==="int" && !stmt.initializer) {
                locals.add(text(stmt.name));
                continue;
            }
            if (tag(stmt)==="ReturnStatement" && stmt===statements.at(-1) &&
                    (!stmt.expression || locals.has(text(stmt.expression)))) continue;
            const n=expr(stmt);
            if (assignment(n) && locals.has(text(n.left)) && tag(n.right)==="Identifier" &&
                    text(n.right).startsWith("c_")) continue;
            const name=call(n);
            if (!actions.has(name)) return null;
            if (name==="DialogCreate") {
                if (created) return null;
                created=true;
            } else if (!created || call(n.arguments[0])!=="DialogLastCreated") return null;
            if (name===image) {
                if (child) return null;
                child=true;
            }
            const args=n.arguments.map(a=>render(a,params,locals));
            if (!args.every(Boolean)) return null;
            lines.push(name+"("+args.join(", ")+");");
        }
        return child ? lines : null;
    }
    for (const fn of functions) {
        if (!fn.body.statements.some(s=>call(expr(s))===image)) continue;
        if (!fn.parameters.every(p=>["int","fixed","string","bool"].includes(text(p.type)))) continue;
        const key=text(fn.name);
        recipes.set(key,recipes.has(key) ? null : fn);
    }
    if (!recipes.size) return "{}";
    function target(stmt,getter,locals) {
        const n=expr(stmt);
        if (!assignment(n) || call(n.right)!==getter || n.right.arguments.length) return null;
        let key=n.left, suffix="", index="";
        while (tag(key)==="PropertyAccessExpression" || tag(key)==="ElementAccessExpression") {
            if (tag(key)==="PropertyAccessExpression") suffix="."+text(key.name)+suffix;
            else {
                if (index || tag(key.argumentExpression)!=="Identifier") return null;
                index=text(key.argumentExpression);
                if (!locals.has(index)) return null;
                suffix="[i0]"+suffix;
            }
            key=key.expression;
        }
        if (tag(key)!=="Identifier" || !globals.has(text(key)) || locals.has(text(key))) return null;
        return [text(key)+suffix,index];
    }
    for (const fn of functions) {
        const locals=new Set(fn.parameters.map(p=>text(p.name))), blocks=[];
        const stack=[fn.body];
        while (stack.length) {
            const n=stack.pop();
            if (tag(n)==="VariableDeclaration") locals.add(text(n.name));
            if (tag(n)==="Block") blocks.push(n);
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        for (const block of blocks) {
            const list=block.statements;
            for (let i=1;i<list.length;i++) {
                const dialog=target(list[i],"DialogLastCreated",locals);
                if (!dialog) continue;
                const id=dialog[0];
                used.set(id,(used.get(id)||0)+1);
                const control=target(list[i+1],"DialogControlLastCreated",locals);
                const site=expr(list[i-1]), helper=recipes.get(call(site));
                if (!helper || !control || dialog[1]!==control[1] || id===control[0] ||
                    helper.parameters.length!==site.arguments.length || locals.has(call(site))) continue;
                if (!site.arguments.every(a=>literal(a) ||
                    (tag(a)==="Identifier" && text(a).startsWith("c_") && !locals.has(text(a))))) continue;
                const params=new Map(helper.parameters.map((p,j)=>[text(p.name),text(site.arguments[j])]));
                const lines=project(helper,params);
                if (!lines) continue;
                lines.push(id+"=DialogLastCreated();",control[0]+"=DialogControlLastCreated();");
                candidates.set(id,"\n    "+lines.join("\n    ")+"\n");
                if(withOwnership) {
                    const panelWrite=expr(list[i]).left, childWrite=expr(list[i+1]).left;
                    const imageCall=helper.body.statements.map(expr).find(x=>call(x)===image);
                    const incomplete=imageCall.arguments.length!==umsUIArities.get(image) ||
                        treeUsesImplicitAfter(fn, list[i+1].end);
                    pairSites.set(id,{child:control[0],panelWrite,childWrite,incomplete});
                }
            }
        }
    }
    function treeUsesImplicitAfter(fn, end) {
        const stack=[fn.body];
        while(stack.length) {
            const node=stack.pop();
            if(node.end<=end) continue;
            if(["DialogLastCreated","DialogControlLastCreated"].includes(call(node))) return true;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        return false;
    }
    const builders=Object.fromEntries([...candidates].filter(([key])=>used.get(key)===1));
    if(!withOwnership) return JSON.stringify(builders);
    const guards=functions.filter(fn=>text(fn.name)==="UMSL47_HideDialogControl");
    const hidden=guards.length===1 && text(guards[0])===hideControl;
    return JSON.stringify({builders,owned:umsOwnedImages(file,builders,pairSites,text,tag,call,shadow,hidden)});
}

// Retirements affect the handle inventory, not string literals or prototypes.
// Keep private runtime windows out of the author's ownership graph.
function umsDialogRetirements(source) {
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const names=new Set(["DialogDestroy","DialogControlDestroy","DialogDestroyAll","DialogControlDestroyAll"]);
    for (const fn of file.statements) {
        if (tag(fn)==="FunctionDeclaration" && fn.body) names.delete(text(fn.name));
    }
    const result={script:false,global:false,allControls:false};
    const stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (tag(node)!=="CallExpression" || tag(node.expression)!=="Identifier") continue;
        const name=text(node.expression);
        if (!names.has(name)) continue;
        let arg=node.arguments[0];
        while (tag(arg)==="ParenthesizedExpression") arg=arg.expression;
        if (tag(arg)==="Identifier" && node.arguments.length===1 &&
            (text(arg)==="uwFilmDialog" || text(arg).startsWith("libA55E0401_gv_ums_"))) continue;
        result.script=true;
        if (name==="DialogControlDestroyAll") result.allControls=true;
        if (!arg || name==="DialogDestroyAll" || name==="DialogControlDestroyAll") result.global=true;
        const pending=arg?[arg]:[];
        while (pending.length) {
            const part=pending.pop();
            if (tag(part)==="Identifier" && (text(part).startsWith("gv_") ||
                ["EventDialogControl","DialogLastCreated","DialogControlLastCreated"].includes(text(part)))) {
                result.global=true;
                break;
            }
            sdk_utils.forEachChild(part,c=>{pending.push(c);});
        }
    }
    return JSON.stringify(result);
}

// A shared family is a contiguous sequence of literal constructors, setup
// calls and certified PlayerGroupAll loops. Stop at any other operation.
// Pass explicit result IDs to every setter, including the child's parent.
function umsSharedFactories(loops,unsafe,shadowed,tag,spell,singles,captionGlobals,cursorRefs,attachedButtons=[]) {
    const groups=new Set(), result=[];
    for(const loop of loops.keys()) groups.add(loop.parent);
    const op=x=>tag(x)==="CallExpression" && tag(x.expression)==="Identifier" &&
        !shadowed.has(spell(x.expression)) ? spell(x.expression) : "";
    const is=(x,name,count)=>op(x)===name && x.arguments.length===count;
    const number=x=>tag(x)==="NumericLiteral" ||
        (tag(x)==="PrefixUnaryExpression" && spell(x).startsWith("-") && tag(x.operand)==="NumericLiteral");
    const flag=x=>["TrueKeyword","FalseKeyword"].includes(tag(x));
    const defined=(x,pat)=>tag(x)==="Identifier" && !shadowed.has(spell(x)) && pat.test(spell(x));
    const anchor=x=>defined(x,/^c_anchor(Top|Bottom|Left|Right|Center|TopLeft|TopRight|BottomLeft|BottomRight)$/);
    const text=x=>(is(x,"StringExternal",1)||is(x,"StringToText",1)) &&
        tag(x.arguments[0])==="StringLiteral";
    const tint=x=>(is(x,"ColorWithAlpha",4)||is(x,"Color",3)) && x.arguments.every(number);
    const all=x=>is(x,"PlayerGroupAll",0);
    const raw={
        libNtve_gf_CreateDialogItemImage:[number,number,anchor,number,number,text,x=>tag(x)==="StringLiteral",
            x=>defined(x,/^c_triggerImageTypeNormal$/),flag,tint,x=>defined(x,/^c_triggerBlendModeNormal$/)],
        DialogCreate:[number,number,anchor,number,number,flag],
        DialogControlCreate:[x=>defined(x,/^c_triggerControlType(Button|Label|CheckBox|EditBox|Image|Panel|Pulldown|ListBox)$/)],
        libNtve_gf_CreateDialogItemLabel:[number,number,anchor,number,number,text,tint,x=>tag(x)==="FalseKeyword",number],
        libNtve_gf_CreateDialogItemButton:[number,number,anchor,number,number,text,text,x=>tag(x)==="StringLiteral"]
    };
    const setup={
        DialogSetFullscreen:[flag],DialogSetImageVisible:[flag],DialogSetVisible:[all,flag],
        DialogControlSetPosition:[all,anchor,number,number],
        DialogControlSetSize:[all,number,number],libNtve_gf_SetDialogItemText:[text,all],
        libNtve_gf_SetDialogItemColor:[tint,all],libNtve_gf_SetDialogItemTooltip:[text,all],
        libNtve_gf_SetDialogItemStyle:[x=>tag(x)==="StringLiteral",all],
        DialogControlSetVisible:[all,flag],DialogControlSetEnabled:[all,flag],DialogControlSetFullDialog:[all,flag],
        DialogControlFadeTransparency:[all,x=>number(x) && Number(spell(x))===0,number],
        DialogControlAddItem:[all,text],DialogControlSelectItem:[all,number]
    };
    function args(x,rule,skip) {
        const a=x.arguments.slice(skip);
        return a.length===rule.length && a.every((v,i)=>rule[i](v));
    }
    // Returning does not reset LastCreated. A terminal family can be
    // retired only if every consumer first replaces its own cursor.
    const writes=new Map();
    function localCursor(ref) {
        if(!is(ref.parent,spell(ref),0) || ref.parent.expression!==ref) return false;
        const control=spell(ref)==="DialogControlLastCreated";
        for(let n=ref.parent;n && n.parent && tag(n.parent)!=="FunctionDeclaration";n=n.parent) {
            const block=n.parent;
            if(tag(block)!=="Block") continue;
            if(!writes.has(block)) {
                let window=false,child=false;
                const before=new Map();
                for(const stmt of block.statements) {
                    before.set(stmt,[window,child]);
                    if(tag(stmt)!=="ExpressionStatement") continue;
                    const x=stmt.expression, name=op(x);
                    if(!Object.hasOwn(raw,name) || x.arguments.length!==umsUIArities.get(name)) continue;
                    if(name==="DialogCreate") window=true;
                    else child=true;
                }
                writes.set(block,before);
            }
            if(writes.get(block).get(n)?.[control?1:0]) return true;
        }
        return false;
    }
    let selfContained;
    for(const block of groups) {
        umsAttachedButtons(block.statements,attachedButtons,{loops,unsafe,tag,spell,is,raw,args});
        let parent="", pending=null, bound=false, labels=[];
        let anonymous=null;
        function commitAnonymous() {
            if(anonymous && bound && anonymous.members.some(([id,info])=>!info.single)) {
                const key="#"+(anonymous.window.field || anonymous.members.find(([id,info])=>!info.single)[0]);
                result.push([key,anonymous.window]);
                for(const [id,info] of anonymous.members) {
                    info.parent=key;
                    result.push([id,info]);
                }
            }
            anonymous=null;
        }
        const list=block.statements;
        for(let i=0;i<list.length;i++) {
            const [id,kind,visible,captionStyle]=loops.get(list[i+2]) || [];
            if(id && pending && !bound && !unsafe.has(id) && kind===(pending.parent?"Control":"Dialog")) {
                if(captionStyle) {
                    if(pending.create!=="DialogControlCreate" || pending.arguments[0]!=="c_triggerControlTypeLabel" ||
                       ["PlayerGroupSingle","libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemStyle",
                        "StringExternal","StringToText","IntToText"].some(symbol=>shadowed.has(symbol))) {
                        anonymous=null; pending=null; parent=""; labels=[]; bound=false;
                        continue;
                    }
                    pending.captionStyle=captionStyle;
                }
                if(!pending.parent) {
                    parent=id;
                    // Every seat is visited once with a constant final value.
                    if(visible!==null) pending.setters.push(["DialogSetVisible",["PlayerGroupAll()",visible]]);
                }
                if(labels.length) pending.before=labels;
                labels=[];
                if(anonymous) anonymous.members.push([id,pending]);
                else result.push([id,pending]);
                bound=true;
                i+=2;
                continue;
            }
            if(i===list.length-1 && parent && parent!=="#" && bound && !anonymous &&
               tag(block.parent)==="FunctionDeclaration" && tag(list[i])==="ReturnStatement" &&
               tag(list[i].expression)==="TrueKeyword" && (selfContained ??= cursorRefs.every(localCursor))) {
                const host=result.find(([key])=>key===parent);
                if(host) host[1].closedCursor=spell(block.parent.name);
            }
            const x=tag(list[i])==="ExpressionStatement" && list[i].expression;
            const name=op(x);
            const child=name!=="DialogCreate";
            if(pending && !bound && !pending.parent && singles.has(list[i]) && is(x.right,"DialogLastCreated",0)) {
                pending.field=singles.get(list[i]);
                pending.single=true;
                anonymous={window:pending,members:[]};
                parent="#";
                bound=true;
                continue;
            }
            if(anonymous && pending && !bound && pending.parent && singles.has(list[i]) &&
               is(x.right,"DialogControlLastCreated",0)) {
                if(labels.length) pending.before=labels;
                labels=[];
                pending.single=true;
                anonymous.members.push([singles.get(list[i]),pending]);
                bound=true;
                continue;
            }
            if(pending && !bound && !pending.parent && child && Object.hasOwn(raw,name) &&
               is(x.arguments[0],"DialogLastCreated",0)) {
                anonymous={window:pending,members:[]};
                parent="#";
                bound=true;
            }
            // The journal holds the evaluated text per seat. Never evaluate
            // mutable globals again when rebuilding a saved caption.
            const caption=anonymous && name==="libNtve_gf_CreateDialogItemLabel" &&
                x.arguments.length===10 && tag(x.arguments[6])==="Identifier" && captionGlobals.has(spell(x.arguments[6])) && singles.has(list[i+1]) &&
                !shadowed.has("StringToText") &&
                args(x,raw[name].map((check,i)=>i===5?()=>true:check),1);
            if(Object.hasOwn(raw,name) && umsUIArities.get(name)===x.arguments.length && (!child || (parent && is(x.arguments[0],"DialogLastCreated",0))) &&
               (caption || args(x,raw[name],child?1:0))) {
                if(!child) {
                    // A second direct constructor ends the lifetime of the
                    // LastCreated cursor. Only uninterrupted projections
                    // with every control bound have a closed child roster.
                    if(parent && parent!=="#" && bound && !anonymous) {
                        const host=result.find(([key])=>key===parent);
                        if(host && tag(block.parent)==="FunctionDeclaration")
                            host[1].closedCursor=spell(block.parent.name);
                    }
                    // A fresh window ends both named and inferred projections.
                    // A final incomplete or unpublished child cannot be retired.
                    if(anonymous && bound && !labels.length &&
                       tag(block.parent)==="FunctionDeclaration")
                        anonymous.window.closedCursor=spell(block.parent.name);
                    commitAnonymous(); parent=""; labels=[];
                }
                else if(pending && !bound) {
                    // A standalone label belongs to the new window. It has no
                    // slot in the bank. Emit it once, before the next sibling.
                    if(pending.create!=="libNtve_gf_CreateDialogItemLabel" || pending.setters.length) {
                        anonymous=null; pending=null; parent=""; labels=[]; continue;
                    }
                    labels.push(pending.arguments);
                }
                bound=false;
                pending={parent:parent,create:name,arguments:x.arguments.slice(child?1:0).map(spell),setters:[]};
                if(caption) {
                    pending.arguments[5]='StringToText("")';
                    pending.caption=true;
                }
                continue;
            }
            if(pending && Object.hasOwn(setup,name) && umsUIArities.get(name)===x.arguments.length &&
               Boolean(pending.parent)===(name.startsWith("DialogControl") || name.startsWith("libNtve_")) &&
               is(x.arguments[0],pending.parent?"DialogControlLastCreated":"DialogLastCreated",0) &&
               (!["DialogControlAddItem","DialogControlSelectItem"].includes(name) ||
                    ["c_triggerControlTypePulldown","c_triggerControlTypeListBox"].includes(pending.arguments[0])) &&
               args(x,setup[name],1)) {
                pending.setters.push([name,x.arguments.slice(1).map(spell)]);
                continue;
            }
            anonymous=null;
            parent=""; labels=[]; bound=false;
            pending=null;
        }
        commitAnonymous();
    }
    return result;
}
