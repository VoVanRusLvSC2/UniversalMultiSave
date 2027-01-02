// The editor may publish visibility before assigning the handle. Only
// this closed native expression leaves both cursors and all indices intact.
// Visibility is restored per viewer and must never be replayed as setup.
function umsWindowAudience(stmt,tag,call,shadow) {
    if(tag(stmt)!=="ExpressionStatement") return false;
    const show=stmt.expression;
    if(call(show)!=="TimerWindowShow" || show.arguments.length!==3 ||
       ["TimerWindowShow","TimerWindowLastCreated","PlayerGroupAll"].some(name=>shadow.has(name))) return false;
    const [window,group,visible]=show.arguments;
    return call(window)==="TimerWindowLastCreated" && !window.arguments.length &&
        call(group)==="PlayerGroupAll" && !group.arguments.length &&
        ["TrueKeyword","FalseKeyword"].includes(tag(visible));
}

// A window may be retired only when no other handle observes it. This
// proof concerns ownership; the constructor and clock are checked separately.
function umsOwnedWindows(text, requested, external="[]") {
    const file=umsAnalysisFile("owned-windows.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? text.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const shadow=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body).map(n=>spell(n.name)));
    const candidates=new Map();
    for(const path of JSON.parse(requested)) {
        const name=path.replace(/\[\]$/,"");
        if(!/^[a-zA-Z_]\w*$/.test(name)) continue;
        candidates.set(name,{path,sites:0,declared:false,clear:0});
    }
    const last="TimerWindowLastCreated";
    const claimed=new Set();
    // Only an unreferenced void helper can be isolated. Neither an entry
    // point, a string callback nor a function passed by reference qualifies.
    const referenced=new Set(JSON.parse(external));
    let dynamic=false;
    const pending=[file];
    while(pending.length) {
        const n=pending.pop();
        sdk_utils.forEachChild(n,c=>{pending.push(c);});
        if(["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(n)) &&
           /^c_(anchor|timerWindowStyle|timerWindowNone$)/.test(spell(n.name))) shadow.add(spell(n.name));
        if(tag(n)==="Identifier" && !(tag(n.parent)==="FunctionDeclaration" && n.parent.name===n))
            referenced.add(spell(n));
        if(tag(n)==="StringLiteral") referenced.add(spell(n).slice(1,-1));
        if(call(n)==="TriggerCreate" && tag(n.arguments[0])!=="StringLiteral") dynamic=true;
    }
    function isolatedRelease(node) {
        if(dynamic || call(node.parent)!=="TimerWindowDestroy" ||
           node.parent.arguments.length!==1 || tag(node.parent.parent)!=="ExpressionStatement") return false;
        let fn=node;
        while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if(!fn || spell(fn.type)!=="void" || fn.parameters.length ||
           !spell(fn.name).startsWith("gf_") || referenced.has(spell(fn.name))) return false;
        // Never certify fields created in the helper itself.
        for(const [key] of candidates) {
            if(text.slice(fn.pos,fn.end).includes(key)) candidates.delete(key);
        }
        return true;
    }
    function layout(n) {
        const name=call(n);
        if(!["TimerWindowSetStyle","TimerWindowSetAnchor"].includes(name) || shadow.has(name) ||
           call(n.arguments[0])!==last || n.arguments[0].arguments.length) return false;
        const args=n.arguments;
        if(shadow.has(spell(args[1]))) return false;
        if(name==="TimerWindowSetStyle") return args.length===3 &&
            tag(args[1])==="Identifier" && /^c_timerWindowStyle\w+$/.test(spell(args[1])) &&
            ["TrueKeyword","FalseKeyword"].includes(tag(args[2]));
        return args.length===4 && tag(args[1])==="Identifier" && /^c_anchor\w+$/.test(spell(args[1])) &&
            args.slice(2).every(a=>/^-?\d+$/.test(spell(a)));
    }
    // Only the contiguous layout captured by the constructor template
    // may use the implicit ID. Later mutations require a separate journal.
    function pairedLayout(node) {
        if(!layout(node)) return false;
        const stmt=node.parent, list=stmt?.parent?.statements;
        if(!list || tag(stmt)!=="ExpressionStatement") return false;
        const index=list.indexOf(stmt)-(call(node)==="TimerWindowSetStyle" ? 1 : 3);
        if(index<0) return false;
        const make=list[index]?.expression, style=list[index+1]?.expression,
            bind=list[index+2]?.expression, anchor=list[index+3]?.expression;
        return call(make)==="TimerWindowCreate" && call(make.arguments[0])==="TimerLastStarted" &&
            call(style)==="TimerWindowSetStyle" && layout(style) &&
            tag(bind)==="BinaryExpression" && spell(bind.operatorToken)==="=" && call(bind.right)===last &&
            call(anchor)==="TimerWindowSetAnchor" && layout(anchor);
    }
    function ownedCursor(node) {
        let stmt=node.parent?.parent;
        if(tag(stmt)!=="ExpressionStatement") return false;
        // A visibility call may be the first statement of a conditional.
        // Ascend only across pure tests; never move an assignment across it.
        while(tag(node.parent)==="CallExpression" && stmt.parent?.statements?.[0]===stmt &&
              tag(stmt.parent.parent)==="IfStatement") {
            const branch=stmt.parent.parent;
            if(!umsEveryNode(branch.expression,n=>!["CallExpression","PostfixUnaryExpression",
                "PrefixUnaryExpression"].includes(tag(n)) && (tag(n)!=="BinaryExpression" ||
                ["==","!=","<",">","<=",">=","&&","||"].includes(spell(n.operatorToken))))) return false;
            stmt=branch;
        }
        const list=stmt.parent.statements;
        for(let i=(list?.indexOf(stmt)??0)-1;i>=0;i--) {
            const expr=list[i].expression,fn=call(expr);
            if(fn==="TimerWindowCreate") {
                if(tag(node.parent)==="BinaryExpression") {
                    if(claimed.has(expr)) return false;
                    claimed.add(expr);
                }
                return true;
            }
            if(pairedLayout(expr)) continue;
            if(fn==="TimerWindowShow" || fn==="TimerWindowShowBorder") {
                if(call(expr.arguments[0])!==last || expr.arguments.slice(1).some(arg=>!["TrueKeyword","FalseKeyword"].includes(tag(arg)) &&
                    !(call(arg)==="PlayerGroupAll" && !arg.arguments.length && !shadow.has("PlayerGroupAll")))) return false;
                continue;
            }
            if(tag(expr)==="BinaryExpression" && spell(expr.operatorToken)==="=" && call(expr.right)===last) continue;
            break;
        }
        return false;
    }
    // Only literal presentation flags and one stable startup timer may
    // use the checked path. Resolve LastStarted at its exact statement.
    function fixedClock(write) {
        const stmt=write.parent, list=stmt.parent.statements;
        let i=list?.indexOf(stmt)??-1;
        while(i>0 && umsWindowAudience(list[i-1],tag,call,shadow)) i--;
        if(i>1 && pairedLayout(list[i-1].expression) && call(list[i-1].expression)==="TimerWindowSetStyle") i--;
        if(i<1 || shadow.has("StringExternal")) return "";
        const create=list[i-1].expression;
        if(call(create)!=="TimerWindowCreate" || create.arguments.length!==4) return "";
        const [ref,title,...flags]=create.arguments;
        if(call(title)!=="StringExternal" || title.arguments.length!==1 ||
           tag(title.arguments[0])!=="StringLiteral" ||
           !flags.every(n=>["TrueKeyword","FalseKeyword"].includes(tag(n)))) return "";
        let clock=ref;
        if(call(ref)==="TimerLastStarted") {
            if(i<2 || ref.arguments.length || shadow.has("TimerLastStarted") || shadow.has("TimerStart")) return "";
            const start=list[i-2].expression;
            if(call(start)!=="TimerStart" || start.arguments.length!==4) return "";
            clock=start.arguments[0];
        }
        if(tag(write.left)==="Identifier") return tag(clock)==="Identifier"?spell(clock):"";
        if(tag(clock)!=="ElementAccessExpression" || tag(clock.expression)!=="Identifier" ||
           spell(clock.argumentExpression)!==spell(write.left.argumentExpression)) return "";
        return spell(clock.expression)+"[i0]";
    }
    // A round reset often clears many fields after releasing the windows.
    // The later sentinel is redundant only on a straight path that cannot
    // suspend, inspect this handle, call map code or publish a new window.
    function clearedAfterRelease(write,name) {
        const list=write.parent.parent?.statements;
        for(let i=(list?.indexOf(write.parent)??0)-1;i>=0;i--) {
            const stmt=list[i], e=stmt.expression;
            if(tag(stmt)!=="ExpressionStatement") return false;
            if(call(e)==="TimerWindowDestroy" && e.arguments.length===1 &&
               tag(e.arguments[0])==="Identifier") {
                if(spell(e.arguments[0])===name) return true;
                continue;
            }
            if(tag(e)!=="BinaryExpression" || spell(e.operatorToken)!=="=" ||
               tag(e.left)!=="Identifier" || spell(e.left)===name) return false;
            const rhs=e.right;
            if(["TrueKeyword","FalseKeyword","NumericLiteral","StringLiteral"].includes(tag(rhs))) continue;
            if(tag(rhs)==="Identifier" && ["c_timerWindowNone","c_boardNone"].includes(spell(rhs)) &&
               spell(rhs)!==name) continue;
            if(call(rhs)==="StringExternal" && !shadow.has("StringExternal") &&
               rhs.arguments.length===1 && tag(rhs.arguments[0])==="StringLiteral") continue;
            return false;
        }
        return false;
    }
    const stack=[file];
    while(stack.length && candidates.size) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="CallExpression") {
            const fn=call(n);
            if(fn==="TimerWindowDestroyAll" || fn.startsWith("TimerWindow") && shadow.has(fn)) return "[]";
            if(fn===last) {
                const p=n.parent;
                if(!n.arguments.length && isolatedRelease(n)) continue;
                if(!ownedCursor(n) || n.arguments.length) return "[]";
                if(pairedLayout(p)) continue;
                if(call(p)==="TimerWindowShow" || call(p)==="TimerWindowShowBorder") {
                    if(p.arguments[0]!==n) return "[]";
                } else if(tag(p)!=="BinaryExpression" || p.right!==n || spell(p.operatorToken)!=="=") return "[]";
            }
        }
        if(tag(n)!=="Identifier") continue;
        const name=spell(n), entry=candidates.get(name);
        if(!entry) continue;
        const indexed=entry.path!==name, ref=indexed?n.parent:n;
        if(tag(n.parent)==="VariableDeclaration" && n.parent.name===n && n.parent.parent===file &&
           !n.parent.initializer && !entry.declared && (indexed ? tag(n.parent.type)==="ArrayType" :
           spell(n.parent.type)==="int")) { entry.declared=true; continue; }
        if(indexed && (tag(ref)!=="ElementAccessExpression" || ref.expression!==n)) {
            candidates.delete(name); continue;
        }
        if(indexed) {
            const index=ref.argumentExpression;
            const event=call(index);
            if(!["Identifier","NumericLiteral"].includes(tag(index)) &&
               !(!shadow.has(event) && ((event==="EventPlayer" && !index.arguments.length) ||
                   (event==="EventPlayerEffectUsedUnitOwner" && index.arguments.length===1 &&
                    tag(index.arguments[0])==="Identifier")))) {
                candidates.delete(name); continue;
            }
        }
        const use=ref.parent;
        if(tag(use)==="BinaryExpression" && use.left===ref && spell(use.operatorToken)==="=" &&
           tag(use.parent)==="ExpressionStatement") {
            if(call(use.right)===last) { entry.sites++;entry.clock=fixedClock(use);continue; }
            if(spell(use.right)==="c_timerWindowNone") {
                if(!indexed && !shadow.has("c_timerWindowNone") && clearedAfterRelease(use,name)) continue;
                let fn=use.parent;
                while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
                if(spell(fn?.name)!==umsStartupSymbols(file,tag,spell).globals) entry.uncertain=true;
                entry.clear++;continue;
            }
        }
        if(call(use)==="TimerWindowShowBorder") entry.uncertain=true;
        if(call(use)==="TimerWindowDestroy" && indexed &&
           !["Identifier","NumericLiteral"].includes(tag(ref.argumentExpression))) {
            candidates.delete(name); continue;
        }
        if(["TimerWindowShow","TimerWindowShowBorder","TimerWindowDestroy","TimerWindowVisible"].includes(call(use))
           && use.arguments[0]===ref) continue;
        candidates.delete(name);
    }
    return JSON.stringify([...candidates.values()].filter(e=>e.declared && e.sites===1 && e.clear<=1).map(e=>[e.path,e.uncertain?"":e.clock]));
}
// Action rewriting does not visit every helper or resumed callback. Close
// direct releases on the final game script as well. Never re-evaluate a call
// or a mutable expression to compute the address of a slot.
function umsWindowRetirements(text,requested,destroy="TimerWindowDestroy") {
    const file=umsAnalysisFile("release-window.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const paths=new Set(JSON.parse(requested)), result=[], stack=[file];
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? text.slice(n.pos,n.end).trim() : "";
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)!=="CallExpression" || spell(node.expression)!==destroy) continue;
        const ref=node.arguments[0], address=umsWindowAddress(ref,tag,spell);
        if(!address || !paths.has(address.path)) continue;
        const stmt=node.parent;
        if(tag(stmt)!=="ExpressionStatement" || stmt.expression!==node ||
           node.arguments.length!==1 || !address.stable)
            return null;
        const list=stmt.parent.statements;
        const next=list?.[list.indexOf(stmt)+1]?.expression;
        if(tag(next)==="BinaryExpression" && spell(next.operatorToken)==="=" &&
           spell(next.left)===spell(ref) && spell(next.right)==="0") continue;
        result.push([node.expression.pos,stmt.end,spell(ref)]);
    }
    return JSON.stringify(result);
}

// Recover a complete member address without evaluating its subscript again.
// Only one-dimensional storage with a stable slot is eligible.
function umsWindowAddress(node,tag,spell) {
    let path="", index=null, multiple=false;
    while(node) {
        if(tag(node)==="PropertyAccessExpression") {
            path="."+spell(node.name)+path;
        } else if(tag(node)==="ElementAccessExpression") {
            if(index) multiple=true;
            index=node.argumentExpression;
            path="[]"+path;
        } else if(tag(node)==="Identifier") {
            return {path:spell(node)+path,index:index?spell(index):"",
                stable:!multiple && (!index || ["Identifier","NumericLiteral"].includes(tag(index)))};
        } else return null;
        node=node.expression;
    }
    return null;
}

// A member can outlive its handle through an alias of any enclosing record.
// Inspect uses of the entire chain, including whole-record copies.
function umsRecordWindows(text,requested,external) {
    const file=umsAnalysisFile("record-windows.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? text.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    // The trigger event is stable through this uninterrupted pair of
    // statements. The replay recipe always uses the saved array index.
    const eventSlot=n=>tag(n)==="ElementAccessExpression" && tag(n.expression)==="Identifier" &&
        call(n.argumentExpression)==="EventPlayer" && !n.argumentExpression.arguments.length;
    const address=n=>{
        const a=umsWindowAddress(n,tag,spell);
        if(a && eventSlot(n)) a.stable=true;
        return a;
    };
    const blocked=new Set(JSON.parse(external));
    const roots=new Map(), candidates=new Map(), cursors=new Set();
    for(const path of JSON.parse(requested)) {
        const root=path.split(/[.[]/)[0];
        if((!path.includes(".") && !/^[a-zA-Z_]\w*\[\]$/.test(path)) || blocked.has(root)) continue;
        if(!roots.has(root)) roots.set(root,[]);
        roots.get(root).push(path);
        candidates.set(path,{writes:[],uses:new Set(),clear:0});
    }
    const declared=new Set(), stack=[file], sizes=new Map(), shadows=new Set();
    while(stack.length) {
        const n=stack.pop(), p=n.parent;
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="FunctionDeclaration" && n.body) blocked.add(spell(n.name));
        if(["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(n))) {
            const name=spell(n.name);
            if(n.parent!==file || sizes.has(name)) shadows.add(name);
            else if(tag(n.type)==="ArrayType" && /^[1-9]\d*$/.test(spell(n.type.size)))
                sizes.set(name,[spell(n.type.elementType),spell(n.type.size)]);
        }
        if(["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(n)) &&
           spell(n.name).startsWith("c_")) blocked.add(spell(n.name));
        if(call(n)==="TimerWindowDestroyAll") return "[]";
        if(call(n)==="TimerWindowLastCreated") cursors.add(n);
        if(tag(n)!=="Identifier" || !roots.has(spell(n))) continue;
        const root=spell(n);
        if(tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
           !p.initializer && !declared.has(root)) { declared.add(root); continue; }
        let ref=n;
        while(["PropertyAccessExpression","ElementAccessExpression"].includes(tag(ref.parent)) &&
              ref.parent.expression===ref) ref=ref.parent;
        const a=address(ref), use=ref.parent;
        for(const path of roots.get(root)) {
            const entry=candidates.get(path);
            if(!entry) continue;
            if(!a || path.startsWith(a.path+".") || path.startsWith(a.path+"[")) {
                candidates.delete(path); continue;
            }
            if(a.path!==path) continue;
            if(!a.stable) { candidates.delete(path); continue; }
            if(tag(use)==="BinaryExpression" && use.left===ref && spell(use.operatorToken)==="=" &&
               tag(use.parent)==="ExpressionStatement") {
                if(call(use.right)==="TimerWindowLastCreated" && !use.right.arguments.length) {
                    entry.writes.push(use); continue;
                }
                let fn=use.parent;
                while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
                if(spell(use.right)==="c_timerWindowNone" && spell(fn?.name)===umsStartupSymbols(file,tag,spell).globals &&
                   ++entry.clear===1) continue;
            }
            if(tag(use)==="CallExpression" && use.arguments[0]===ref) {
                if(["TimerWindowShow","TimerWindowVisible"].includes(call(use))) continue;
                if(call(use)==="TimerWindowDestroy" && tag(use.parent)==="ExpressionStatement" &&
                   use.arguments.length===1) continue;
                entry.uses.add(use); continue;
            }
            candidates.delete(path);
        }
    }
    if([...blocked].some(n=>n.startsWith("TimerWindow") ||
        ["StringExternal","StringToText","Color","PlayerGroupAll","c_timerWindowNone"].includes(n))) return "[]";
    const numeric=n=>/^-?\d+(\.\d+)?$/.test(spell(n));
    const flag=n=>["TrueKeyword","FalseKeyword"].includes(tag(n));
    const literal=n=>tag(n)==="StringLiteral" && !/[;\r\n]/.test(spell(n));
    const constant=(n,prefix)=>tag(n)==="Identifier" && spell(n).startsWith(prefix) && !blocked.has(spell(n));
    function staticLayout(n) {
        const [,a,b,c]=n.arguments;
        const count=n.arguments.length;
        switch(call(n)) {
            case "TimerWindowSetStyle": return count===3 && constant(a,"c_timerWindowStyle") && flag(b);
            case "TimerWindowSetPosition": return count===3 && numeric(a) && numeric(b);
            case "TimerWindowSetAnchor": return count===4 && constant(a,"c_anchor") && numeric(b) && numeric(c);
            case "TimerWindowSetImageType": return count===3 && constant(a,"c_timerWindowImage") && constant(b,"c_triggerImageType");
            case "TimerWindowSetFormat": return count===2 && call(a)==="StringToText" && a.arguments.length===1 && literal(a.arguments[0]);
            case "TimerWindowShowBorder": return count===2 && flag(a);
            case "TimerWindowSetColor": return count===4 && constant(a,"c_timerWindowColor") &&
                call(b)==="Color" && b.arguments.length===3 && b.arguments.every(numeric) && numeric(c);
            default: return false;
        }
    }
    const results=[];
    for(const [path,e] of candidates) {
        if(!declared.has(path.split(/[.[]/)[0])) continue;
        const perPlayer=!path.includes(".");
        if(perPlayer && (blocked.has("EventPlayer") || blocked.has("PlayerGroupSingle"))) continue;
        // Every creator must agree on clock, flags and ordered layout.
        // The localized title comes from the live instance journal.
        const variants=[];
        for(const write of e.writes) {
            const list=write.parent.parent.statements, i=list?.indexOf(write.parent);
            if(!i || i<1) continue;
            const create=list[i-1].expression;
            if(call(create)!=="TimerWindowCreate" || create.arguments.length!==4 ||
               tag(list[i-1])!=="ExpressionStatement") continue;
            const [ref,title,...flags]=create.arguments, clock=address(ref), target=address(write.left);
            if(perPlayer) {
                if(!eventSlot(ref) || !eventSlot(write.left)) continue;
                const a=spell(write.left.expression), b=spell(ref.expression);
                const window=sizes.get(a), timer=sizes.get(b);
                if(!window || !timer || window[0]!=="int" || timer[0]!=="timer" ||
                   window[1]!==timer[1] || shadows.has(a) || shadows.has(b) ||
                   blocked.has(b)) continue;
            } else if(eventSlot(ref) || eventSlot(write.left)) continue;
            if(!clock?.stable || clock.index!==target.index || call(title)!=="StringExternal" ||
               title.arguments.length!==1 || !literal(title.arguments[0]) || !flags.every(flag)) continue;
            cursors.delete(write.right);
            const timer=clock.path.replace("[]","[i0]"), field=path.replace("[]","[i0]");
            const recipe=["TimerWindowCreate("+[timer,...create.arguments.slice(1).map(spell)].join(", ")+");",
                          field+" = TimerWindowLastCreated();"];
            for(const stmt of list.slice(i+1)) {
                const n=stmt.expression;
                if(tag(stmt)!=="ExpressionStatement" || tag(n)!=="CallExpression") break;
                const [arg,group,visible]=n.arguments;
                if(["DialogSetVisible","DialogControlSetVisible"].includes(call(n)) &&
                   !blocked.has(call(n)) && n.arguments.length===3 && address(arg)?.stable &&
                   call(group)==="PlayerGroupAll" && !group.arguments.length && flag(visible)) continue;
                const implicit=call(arg)==="TimerWindowLastCreated" && !arg.arguments.length;
                if(!implicit && spell(arg)!==spell(write.left)) break;
                if(perPlayer && implicit && call(n)==="TimerWindowShow" && n.arguments.length===3 &&
                   call(group)==="PlayerGroupSingle" && group.arguments.length===1 &&
                   call(group.arguments[0])==="EventPlayer" && !group.arguments[0].arguments.length &&
                   flag(visible)) {
                    // Visibility is captured for each real viewer by WindowState.
                    // Do not replay an event response outside its handler.
                    cursors.delete(arg);
                    continue;
                }
                if(call(n)==="TimerWindowShow" && !implicit && flag(visible) &&
                   (address(group)?.stable || call(group)==="PlayerGroupAll" && !group.arguments.length)) continue;
                if(!staticLayout(n)) break;
                if(implicit) cursors.delete(arg);
                e.uses.delete(n);
                // Border is journaled separately. Replaying a forced border
                // would override the implicit default of another creator.
                if(e.writes.length>1 && call(n)==="TimerWindowShowBorder") continue;
                recipe.push(call(n)+"("+[field,...n.arguments.slice(1).map(spell)].join(", ")+");");
            }
            variants.push({timer, recipe:recipe.join(" "),
                signature:JSON.stringify([timer,flags.map(spell),recipe.slice(1)])});
        }
        if(!e.uses.size && variants.length && variants.length===e.writes.length &&
           variants.every(v=>v.signature===variants[0].signature)) {
            results.push([path,variants[0].timer,variants[0].recipe]);
        }
    }
    return JSON.stringify(cursors.size?[]:results);
}

// Prove a zero-initialized timer-window slot is never published. The editor
// can leave a disconnected action in the executable script. Treat a reference
// anywhere outside its declaration (including a string callback) as live.
function umsUnusedTimerWindows(text, requested, external) {
    const file=umsAnalysisFile("timer-window-owners.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? text.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const blocked=new Set(JSON.parse(external));
    const roots=new Map(), actions=new Map();
    for(const key of JSON.parse(requested)) {
        const name=key.replace(/\[\]$/,"");
        if(/^[A-Za-z_]\w*$/.test(name) && !blocked.has(name))
            roots.set(name,{key,declared:false,owner:null});
    }
    for(const fn of file.statements) {
        if(tag(fn)!=="FunctionDeclaration") continue;
        const name=spell(fn.name);
        if(!name.startsWith("gf_")) continue; // editor actions, never InitMap
        if(spell(fn.type)!=="void" || fn.parameters.length) blocked.add(name);
        if(fn.body) {
            if(actions.has(name)) blocked.add(name);
            actions.set(name,fn);
        }
    }
    if(!actions.size || !roots.size) return "[]";
    const todo=[file];
    while(todo.length && roots.size) {
        const n=todo.pop(), p=n.parent;
        sdk_utils.forEachChild(n,child=>{todo.push(child);});
        if(call(n)==="TriggerCreate" && (n.arguments.length!==1 ||
           tag(n.arguments[0])!=="StringLiteral")) return "[]";
        if(tag(n)==="StringLiteral") {
            const value=spell(n).slice(1,-1);
            if(actions.has(value)) blocked.add(value);
            continue;
        }
        if(tag(n)!=="Identifier") continue;
        const id=spell(n);
        if(actions.has(id) && !(tag(p)==="FunctionDeclaration" && p.name===n))
            blocked.add(id);
        const entry=roots.get(id);
        if(!entry) continue;
        const indexed=entry.key!==id;
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
           !p.initializer && !entry.declared && !p.modifiers?.length &&
           (indexed ? tag(p.type)==="ArrayType" && spell(p.type.elementType)==="int" &&
                      /^[1-9]\d*$/.test(spell(p.type.size)) : spell(p.type)==="int")) {
            entry.declared=true;
            entry.size=indexed ? spell(p.type.size) : "-";
            continue;
        }
        const target=indexed?p:n;
        const assign=target.parent;
        if((indexed && (tag(p)!=="ElementAccessExpression" || p.expression!==n)) ||
           tag(assign)!=="BinaryExpression" || assign.left!==target ||
           spell(assign.operatorToken)!=="=" || tag(assign.parent)!=="ExpressionStatement" ||
           call(assign.right)!=="TimerWindowLastCreated" || assign.right.arguments.length) {
            roots.delete(id);
            continue;
        }
        let fn=assign;
        while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        const name=spell(fn?.name);
        if(!fn || actions.get(name)!==fn || (entry.owner && entry.owner!==name))
            roots.delete(id);
        else entry.owner=name;
    }
    return JSON.stringify([...roots.values()].filter(e=>e.declared && e.owner && !blocked.has(e.owner))
        .map(e=>[e.key,e.owner,e.size]));
}
