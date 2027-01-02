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
function umsWindowOrigins(text,styles) {
    const presentation=new Map(JSON.parse(styles));
    let file=umsAnalysisFile("windows.galaxy",text);
    if((file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) && !text.includes("{")) {
        // The compiler also checks isolated editor action lists.
        text="void umsWindowFragment() {\n"+text+"\n}";
        file=umsAnalysisFile("windows.galaxy",text);
    }
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const pending=[file], matches=[];
    const shadow=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body).map(n=>spell(n.name)));
    // A numeric update can occur between a clock start and a window.
    // It must neither suspend nor change the clock, its index or the event.
    function numericGap(stmt, writes) {
        if(tag(stmt)==="Block") return stmt.statements.every(child=>numericGap(child,writes));
        if(tag(stmt)==="IfStatement") {
            let test=stmt.expression;
            while(tag(test)==="ParenthesizedExpression") test=test.expression;
            return tag(test)==="BinaryExpression" && ["<",">","<=",">="].includes(spell(test.operatorToken)) &&
                numericCell(test.left) && tag(test.right)==="NumericLiteral" &&
                numericGap(stmt.thenStatement,writes) && (!stmt.elseStatement || numericGap(stmt.elseStatement,writes));
        }
        const update=stmt.expression;
        if(tag(stmt)!=="ExpressionStatement" || tag(update)!=="BinaryExpression" ||
           !["+=","-="].includes(spell(update.operatorToken)) || !numericCell(update.left) ||
           tag(update.right)!=="NumericLiteral") return false;
        writes.add(spell(update.left.expression));
        return true;
    }
    function numericCell(cell) {
        return tag(cell)==="ElementAccessExpression" && tag(cell.expression)==="Identifier" &&
            call(cell.argumentExpression)==="EventPlayer" && !cell.argumentExpression.arguments.length &&
            !shadow.has("EventPlayer");
    }
    const constant=n=>["NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n)) ||
        (tag(n)==="Identifier" && /^c_(?:timerWindowStyle|anchor)\w+$/.test(spell(n))) ||
        (tag(n)==="PrefixUnaryExpression" && /^-\d+$/.test(spell(n)));
    const style=n=>["TimerWindowSetStyle","TimerWindowSetAnchor","TimerWindowShowBorder"].includes(call(n)) &&
        presentation.get(call(n))===n.arguments.length && !shadow.has(call(n)) && call(n.arguments[0])==="TimerWindowLastCreated" &&
        n.arguments[0].arguments.length===0 && n.arguments.slice(1).every(constant);
    // Only collect sibling statements from the same basic block. In particular,
    // a style on a second window, a Wait or a branch must end this recipe.
    const globalPath=(ref,axes,bind)=>{
        const kind=tag(ref);
        if(kind==="Identifier") return /^gv_\w+$/.test(spell(ref)) ? spell(ref) : null;
        if(kind==="PropertyAccessExpression") {
            const parent=globalPath(ref.expression,axes,bind);
            return parent && parent+"."+spell(ref.name);
        }
        if(kind!=="ElementAccessExpression") return null;
        const parent=globalPath(ref.expression,axes,bind);
        // EventPlayer is stable across a straight-line constructor and its
        // immediately following assignment. Rebind both to the same loop
        // index so the load path never consults a new event context.
        if(!parent || (tag(ref.argumentExpression)!=="Identifier" && !numericCell(ref))) return null;
        const key=spell(ref.argumentExpression);
        if(bind) {
            if(axes.has(key)) return null;
            axes.set(key,axes.size);
        }
        return axes.has(key) ? parent+"[i"+axes.get(key)+"]" : null;
    };
    const literal=n=>{
        if(["TrueKeyword","FalseKeyword","NumericLiteral","StringLiteral"].includes(tag(n))) return true;
        if(tag(n)==="Identifier") return /^c_\w+$/.test(spell(n)) || spell(n)==="null";
        if(tag(n)==="PrefixUnaryExpression") return /^-\d+(?:\.\d+)?$/.test(spell(n));
        if(["StringExternal","StringToText"].includes(call(n)) && !shadow.has(call(n)))
            return n.arguments.length===1 && tag(n.arguments[0])==="StringLiteral";
        return call(n)==="Color" && !shadow.has("Color") && n.arguments.length===3 && n.arguments.every(literal);
    };
    // Visibility is captured independently for every viewer. It may sit
    // between setup calls, but never skip an expression with unknown effects.
    function visibility(item,axes) {
        const name=call(item);
        if(!["TimerWindowShow","DialogSetVisible","DialogControlSetVisible"].includes(name) ||
           shadow.has(name) || item.arguments.length!==3) return false;
        const [handle,group,flag]=item.arguments;
        if(!globalPath(handle,axes,false) && !(call(handle)==="TimerWindowLastCreated" &&
           !handle.arguments.length)) return false;
        if(!["TrueKeyword","FalseKeyword"].includes(tag(flag))) return false;
        if(globalPath(group,axes,false)) return true;
        if(shadow.has(call(group))) return false;
        if(call(group)==="PlayerGroupAll") return group.arguments.length===0;
        return call(group)==="PlayerGroupSingle" && group.arguments.length===1 &&
            ["Identifier","NumericLiteral"].includes(tag(group.arguments[0]));
    }
    function direct(node,list,i,clock=null,field=null) {
        while(umsWindowAudience(list[i+1],tag,call,shadow)) i++;
        const bind=list[i+1]?.expression;
        if(tag(list[i+1])!=="ExpressionStatement" || tag(bind)!=="BinaryExpression" ||
            spell(bind.operatorToken)!=="=" || call(bind.right)!=="TimerWindowLastCreated" || bind.right.arguments.length!==0 ||
            shadow.has("TimerWindowLastCreated") || shadow.has("TimerWindowCreate")) return;
        const axes=new Map();
        const target=field || globalPath(bind.left,axes,true);
        const owner=clock || globalPath(node.arguments[0],axes,false);
        if(!target || !owner || !node.arguments.slice(1).every(literal)) return;
        const pieces=["TimerWindowCreate("+[owner,...node.arguments.slice(1).map(spell)].join(", ")+");",
                      target+" = TimerWindowLastCreated();"];
        for(let j=i+2;j<list.length;j++){
            const item=list[j].expression, name=call(item);
            if(tag(list[j])==="ExpressionStatement" && visibility(item,axes)) continue;
            if(!/^TimerWindow(?:Set\w+|ShowBorder|ShowProgressBar)$/.test(name) ||
               tag(list[j])!=="ExpressionStatement" || !item.arguments.length) break;
            const arg=item.arguments[0];
            const last=call(arg)==="TimerWindowLastCreated" && !arg.arguments.length;
            if(!last && spell(arg)!==spell(bind.left)) break;
            if(presentation.get(name)!==item.arguments.length || shadow.has(name) ||
               !item.arguments.slice(1).every(literal)) return;
            // Substitute only the handle operand. An index name may occur
            // inside a localization key or a text formatting expression.
            const args=[last?"TimerWindowLastCreated()":target,...item.arguments.slice(1).map(spell)];
            pieces.push(name+"("+args.join(", ")+");");
        }
        matches.push([node.pos,target,pieces.join(" ")]);
    }
    while(pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
        if(call(node)!=="TimerWindowCreate" || node.arguments.length!==4) continue;
        const stmt=node.parent,list=stmt.parent?.statements;
        const i=list?.indexOf(stmt) ?? -1;
        if(i<0 || stmt.expression!==node || tag(stmt)!=="ExpressionStatement") continue;
        if(call(node.arguments[0])!=="TimerLastStarted"){
            direct(node,list,i);
            continue;
        }
        if(i<1 || node.arguments[0].arguments.length || shadow.has("TimerLastStarted") ||
           shadow.has("TimerStart") || shadow.has("TimerWindowCreate") ||
           shadow.has("TimerWindowLastCreated") || shadow.has("EventPlayer")) continue;
        let j=i+1;
        const setup=[];
        while(style(list[j]?.expression)) { setup.push(spell(list[j++].expression)+";"); }
        if(!setup.length) while(umsWindowAudience(list[j],tag,call,shadow)) j++;
        let before=i-1;
        const writes=new Set();
        while(before>0 && numericGap(list[before],writes)) before--;
        const start=list[before].expression, bind=list[j]?.expression;
        if(setup.length && (["TimerStart","TimerWindowCreate","TimerLastStarted","TimerWindowLastCreated",
            "StringExternal","EventPlayer"].some(name=>shadow.has(name)) ||
            tag(bind)!=="BinaryExpression" || spell(bind.operatorToken)!=="=" ||
            node.arguments[0].arguments.length || call(node.arguments[1])!=="StringExternal" ||
            node.arguments[1].arguments.length!==1 || tag(node.arguments[1].arguments[0])!=="StringLiteral" ||
            !node.arguments.slice(2).every(arg=>["TrueKeyword","FalseKeyword"].includes(tag(arg))))) continue;
        if(tag(list[before])!=="ExpressionStatement" || call(start)!=="TimerStart" || start.arguments.length!==4 ||
           tag(list[j])!=="ExpressionStatement" || !bind || call(bind.right)!=="TimerWindowLastCreated" ||
           bind.right.arguments.length || !bind.left) continue;
        if(before!==i-1 && (!setup.length || !numericCell(start.arguments[0]) || !numericCell(bind.left) ||
            writes.has(spell(start.arguments[0].expression)) || writes.has(spell(bind.left.expression)))) continue;
        const timer=spell(start.arguments[0]), field=spell(bind.left);
        function origin(owner,target) {
            if(!setup.length) { direct(node,list,i,owner,target); return; }
            const tail=setup.slice();
            let k=j+1;
            while(style(list[k]?.expression)) { tail.push(spell(list[k++].expression)+";"); }
            // Only literal presentation commands may run again. Never copy a
            // callback, event lookup or expression used to compute a delay.
            const args=[owner,...node.arguments.slice(1).map(spell)];
            matches.push([node.pos,target,"TimerWindowCreate("+args.join(", ")+"); "+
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
    return JSON.stringify(matches.sort((a,b)=>a[0]-b[0]).map(([,target,body])=>[target,body]));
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

// Only unwrap a generated claim inside a literal UI replay. The original
// assignment stays in the replay so the replacement also acquires its slot.
// Do not replay a dynamic coordinate or any user-supplied key expression.
function umsClaimedLastCreated(bind, control, tag, spell) {
    const getter=control ? "UMSL47_DialogControlLastCreated()" : "UMSL47_DialogLastCreated()";
    const rhs=bind.right;
    if (spell(rhs)===getter) return true;
    if (tag(rhs)!=="CallExpression" || spell(rhs.expression)!=="UMSL47_Claim" ||
        rhs.arguments.length!==3 || spell(rhs.arguments[1])!==String(control) ||
        spell(rhs.arguments[2])!==getter) return false;
    let key=rhs.arguments[0], left=bind.left;
    while (tag(left)==="ElementAccessExpression" || tag(left)==="PropertyAccessExpression") {
        if (tag(left)==="ElementAccessExpression") {
            if (tag(left.argumentExpression)!=="NumericLiteral" || !/^\d+$/.test(spell(left.argumentExpression)) ||
                tag(key)!=="BinaryExpression" || spell(key.operatorToken)!=="+" ||
                tag(key.right)!=="CallExpression" || spell(key.right.expression)!=="IntToString" ||
                key.right.arguments.length!==1 || spell(key.right.arguments[0])!==spell(left.argumentExpression) ||
                tag(key.left)!=="BinaryExpression" || spell(key.left.operatorToken)!=="+" ||
                spell(key.left.right)!=='"_"') return false;
            key=key.left.left;
        }
        left=left.expression;
    }
    return tag(key)==="StringLiteral" && /^"A[0-9a-f]{16}"$/.test(spell(key));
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
       (beforeInstrumentation ? spell(bind.right)!=="DialogLastCreated()" : !umsClaimedLastCreated(bind,false,tag,spell)) || !/^gv_\w+(?:\.\w+)*$/.test(spell(bind.left))) return null;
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
    const claim=spell(bind.right.expression)==="UMSL47_Claim" ? spell(bind.right.arguments[0]) : "";
    return phases[0][1].length?JSON.stringify([key,init,variants,phases,claim]):null;
}
