// A named sibling after a suspension identifies the intended panel. A yield
// alone is never evidence. Stop at branches, unknown effects and owner writes.
function umsDelayedParents(file,{tag,spell,call,sdkUI,keepsDialog,hiddenCalls,defs,children,explicitChildren,sparseButtons,suspendedPanels,captionChildren,localNames,joinCaption,reusedImages}) {
    const result=[];
    if (hiddenCalls.has("Wait") || defs.has("Wait")) return result;
    const direct=n=>tag(n)==="ExpressionStatement" ? n.expression : null;
    const assigns=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=";
    const creates=new Set(["libNtve_gf_CreateDialogItemImage","libNtve_gf_CreateDialogItemLabel",
                           "libNtve_gf_CreateDialogItemButton","libNtve_gf_CreateDialogItemCheckBox"]);
    // A resumed child must be independently constructible. Do not copy
    // mutable arguments, calls to author code or earlier setup actions.
    const pure=new Map([["StringToText",1],["StringExternal",1],["Color",3],["ColorWithAlpha",4]]);
    function constant(n) {
        if (["StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))) return true;
        if (tag(n)==="Identifier") return /^c_(anchor|triggerImageType|triggerBlendMode)[A-Za-z]+$/.test(spell(n))
            && !hiddenCalls.has(spell(n)) && !defs.has(spell(n));
        if (tag(n)==="PrefixUnaryExpression") return /^-\d+(?:\.\d+)?$/.test(spell(n));
        if (tag(n)==="ParenthesizedExpression") return constant(n.expression);
        const name=call(n);
        return pure.has(name) && !hiddenCalls.has(name) && !defs.has(name) &&
            n.arguments.length===pure.get(name) && n.arguments.every(constant);
    }
    // Explicit, global owner references survive intervening calls. Record
    // adjacent claims separately from the implicit LastCreated proof.
    const globals=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        spell(n.type)==="int").map(n=>spell(n.name)));
    const global=n=>tag(n)==="Identifier" && globals.has(spell(n)) && !localNames.has(spell(n));
    // A later handler may publish a label containing a local countdown.
    // Never call that handler or re-evaluate its caption during recovery.
    // Rust admits the placeholder only with a typed per-seat text journal.
    function caption(list,i,make,alternative=false) {
        const args=make.arguments, bind=direct(list[i+1]), style=direct(list[i+2]);
        const builtin=name=>!defs.has(name) && !hiddenCalls.has(name);
        if(!sdkUI(make) || args.length!==10 || !global(args[0]) ||
           spell(args[8])!=="false" || (!alternative && constant(args[6])) ||
           !args.every((a,k)=>k===0 || k===6 || constant(a)) ||
           !assigns(bind) || !global(bind.left) || spell(bind.left)===spell(args[0]) ||
           call(bind.right)!=="DialogControlLastCreated" || !sdkUI(bind.right) ||
           !builtin("StringToText")) return;
        const child=spell(bind.left);
        const locals=new Set(list.slice(0,i).filter(n=>tag(n)==="VariableDeclaration" &&
            spell(n.type)==="int").map(n=>spell(n.name)));
        function text(n) {
            if(tag(n)==="ParenthesizedExpression") return text(n.expression);
            if(tag(n)==="BinaryExpression" && spell(n.operatorToken)==="+")
                return text(n.left) && text(n.right);
            const name=call(n);
            if(!name || !builtin(name) || n.arguments.length!==1) return false;
            const arg=n.arguments[0];
            if(name==="IntToText") return tag(arg)==="Identifier" && locals.has(spell(arg));
            return (name==="StringExternal" || name==="StringToText") && tag(arg)==="StringLiteral";
        }
        if(!text(args[6])) return;
        let init="";
        if(call(style)==="libNtve_gf_SetDialogItemStyle") {
            const [target,value,seats]=style.arguments;
            if(!sdkUI(style) || spell(target)!==child || tag(value)!=="StringLiteral" ||
               call(seats)!=="PlayerGroupAll" || seats.arguments.length || !builtin("PlayerGroupAll")) return;
            init=" "+spell(style)+";";
        }
        const values=args.map(spell);
        values[6]='StringToText("")';
        const row=[spell(args[0]),child,bind.right.expression.pos,
            call(make)+"("+values.join(", ")+"); "+child+"=DialogControlLastCreated();"+init,!!init];
        if(alternative) return row;
        captionChildren.push(row);
    }
    // Galaxy GUI emits nested if/else chains with no terminal else, even
    // for a finite selection. The engine cursor is stale on an uncovered
    // path. Prove the complete selector domain, including the default 0.
    let declarations, references;
    function indexGlobals() {
        if(!declarations) {
            declarations=new Map();
            for(const decl of file.statements) if(tag(decl)==="VariableDeclaration") {
                const id=spell(decl.name);
                declarations.set(id,declarations.has(id) ? null : decl);
            }
            references=new Map();
            umsEveryNode(file,n=>{
                if(tag(n)==="Identifier" && declarations.has(spell(n))) {
                    const id=spell(n);
                    if(!references.has(id)) references.set(id,[]);
                    references.get(id).push(n);
                }
                return true;
            });
        }
    }
    // A single GUI variable can be published by several unrelated panels.
    // Keep the first panel's concrete child alive even after the public slot
    // changes. Only direct, non-yielding setters may observe that slot.
    function reused(list,start,owner) {
        if(!reusedImages || !globals.has(owner) || localNames.has(owner)) return;
        const image="libNtve_gf_CreateDialogItemImage";
        const cursor=n=>call(n)==="DialogControlLastCreated" && sdkUI(n);
        const shared=new Map(), members=new Set();
        let end;
        for(let j=start+2;j<list.length;j++) {
            const op=direct(list[j]), name=call(op);
            if(!name || !sdkUI(op)) return;
            const [target,...args]=op.arguments;
            if(name==="DialogSetVisible" && spell(target)===owner) {
                end=list[j].pos;
                break;
            }
            if(name==="DialogSetImageVisible" && (spell(target)===owner ||
               (call(target)==="DialogLastCreated" && sdkUI(target))) && args.every(constant)) continue;
            if(name===image && spell(target)===owner && args.every(constant)) {
                const bind=direct(list[++j]);
                if(!assigns(bind) || !global(bind.left) || !cursor(bind.right)) return;
                const id=spell(bind.left);
                if(members.has(id) || id===owner) return;
                members.add(id);
                shared.set(id,bind.left);
                continue;
            }
            if(!members.has(spell(target)) ||
                !["DialogControlFadeTransparency","libNtve_gf_SetDialogItemDesaturated",
                  "libNtve_gf_SetDialogItemDesaturationColor"].includes(name) ||
                !args.every(a=>constant(a) || (call(a)==="PlayerGroupAll" && !a.arguments.length))) return;
        }
        if(!end || members.size<2 || defs.has("PlayerGroupAll") || hiddenCalls.has("PlayerGroupAll")) return;
        indexGlobals();
        const startup=umsStartupSymbols(file,tag,spell).globals, slots=[];
        for(const [id,primary] of shared) {
            const decl=declarations.get(id);
            if(!decl || decl.initializer || decl.modifiers?.length) return;
            const writes=[],reads=[],resets=[];
            for(const use of references.get(id)||[]) {
                if(use===decl.name || use===primary) continue;
                const op=use.parent,statement=op.parent;
                if(direct(statement)!==op || tag(statement.parent)!=="Block") return;
                if(assigns(op) && op.left===use) {
                    if(spell(op.right)==="c_invalidDialogControlId" && startup &&
                       tag(statement.parent.parent)==="FunctionDeclaration" &&
                       spell(statement.parent.parent.name)===startup &&
                       !declarations.has("c_invalidDialogControlId")) {
                        resets.push(statement.end);
                        continue;
                    }
                    const block=statement.parent.statements;
                    const make=direct(block[block.indexOf(statement)-1]);
                    if(!cursor(op.right) || call(make)!==image || !sdkUI(make) ||
                        spell(make.arguments[0])===owner) { writes.push(null); continue; }
                    writes.push(statement.end);
                } else {
                    if(!["DialogControlFadeTransparency","DialogControlSetPosition"].includes(call(op)) ||
                       !sdkUI(op) || op.arguments[0]!==use || call(op.arguments[1])!=="PlayerGroupAll" ||
                       op.arguments[1].arguments.length || !op.arguments.slice(2).every(a=>constant(a) || tag(a)==="Identifier") ||
                       (statement.pos>=list[start].pos && statement.pos<end)) { reads.push(null); continue; }
                    reads.push([statement.pos,statement.end,use.pos,use.end]);
                }
            }
            if(!writes.length) continue;
            if(writes.includes(null) || reads.includes(null)) return;
            slots.push([id,decl.end,primary.pos,primary.end,writes.concat(resets),reads]);
        }
        if(slots.length && slots.length<members.size) reusedImages.push([owner,end,[...members],slots]);
    }
    function alternatives(list,i) {
        const bind=direct(list[i+1]);
        if(!joinCaption || !assigns(bind) || !global(bind.left) ||
           call(bind.right)!=="DialogControlLastCreated" || !sdkUI(bind.right) ||
           call(direct(list[i].thenStatement?.statements?.[0]))!=="libNtve_gf_CreateDialogItemLabel") return;
        indexGlobals();
        const deps=new Set(), domain=new Set(), ends=[];
        function literal(n) {
            if(global(n)) {
                const name=spell(n), decl=declarations.get(name);
                if(!decl?.modifiers?.some(t=>spell(t)==="const")) return;
                deps.add(name);
                n=decl.initializer;
            }
            if(tag(n)==="NumericLiteral" && /^(?:0|[1-9][0-9]*)$/.test(spell(n)))
                return spell(n);
        }
        let branch=list[i], selector, recipe, first;
        function arm(statement) {
            const make=direct(statement);
            if(call(make)!=="libNtve_gf_CreateDialogItemLabel") return false;
            const row=caption(list,i,make,true);
            if(!row || recipe && row[3]!==recipe[3]) return false;
            if(!recipe) { recipe=row; first=make; }
            ends.push(statement.end);
            umsEveryNode(make,n=>{
                if(call(n)) deps.add(call(n));
                return true;
            });
            return true;
        }
        while(tag(branch)==="IfStatement") {
            let test=branch.expression;
            while(tag(test)==="ParenthesizedExpression") test=test.expression;
            const body=branch.thenStatement?.statements;
            if(tag(test)!=="BinaryExpression" || spell(test.operatorToken)!=="==" ||
               !global(test.left) || body?.length!==1) return;
            const value=literal(test.right);
            if(value===undefined || domain.has(value) || !arm(body[0])) return;
            if(!selector) selector=spell(test.left);
            if(selector!==spell(test.left)) return;
            domain.add(value);
            branch=branch.elseStatement;
            if(tag(branch)==="Block" && branch.statements.length===1)
                branch=branch.statements[0];
        }
        if(branch && !arm(branch)) return;
        if(!recipe || ends.length<2 || selector===recipe[0] || selector===recipe[1]) return;
        const decl=declarations.get(selector);
        if(!decl || !branch && (!domain.has("0") || decl.initializer && !domain.has(literal(decl.initializer)))) return;
        deps.add(selector);
        if(!branch) for(const ref of references.get(selector)||[]) {
            if(ref===decl.name) continue;
            const use=ref.parent;
            if(tag(use)!=="BinaryExpression") return;
            if(["==","!="].includes(spell(use.operatorToken))) continue;
            if(!assigns(use) || use.left!==ref || !domain.has(literal(use.right))) return;
        }
        for(const id of [recipe[0],recipe[1]]) {
            if(!declarations.get(id)) return;
            deps.add(id);
        }
        // A post-publication clear would orphan a live label. Only the
        // editor's initial sentinel is independent of the selected arm.
        for(const ref of references.get(recipe[1])||[]) {
            const use=ref.parent;
            if(use===bind || !assigns(use) || use.left!==ref) continue;
            if(spell(use.right)!=="c_invalidDialogControlId" || declarations.has(spell(use.right))) return;
            let fn=use;
            while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
            if(!fn || spell(fn.name)!==umsStartupSymbols(file,tag,spell).globals) return;
        }
        deps.add("StringToText");
        deps.add("DialogControlLastCreated");
        if(recipe[4]) deps.add("libNtve_gf_SetDialogItemStyle");
        joinCaption(list,i,first,recipe,ends,deps);
    }
    // Sparse arrays are replayed from the saved membership bits, never by
    // reevaluating map predicates or replaying the cursor arithmetic.
    function sparse(loop,owner,list) {
        const body=loop.statement?.statements;
        if(!globals.has(owner) || localNames.has(owner) || body?.length!==2 ||
           tag(body[0])!=="IfStatement" || body[0].elseStatement) return;
        const rows=body[0].thenStatement?.statements;
        const make=direct(rows?.[0]), bind=direct(rows?.[1]), step=direct(body[1]);
        const id=n=>tag(n)==="Identifier"?spell(n):"";
        const op=n=>tag(n)==="BinaryExpression"?spell(n.operatorToken):"";
        const ints=new Set(list.filter(n=>tag(n)==="VariableDeclaration" && spell(n.type)==="int" &&
            n.end<=loop.pos).map(n=>spell(n.name)));
        if(call(make)!=="libNtve_gf_CreateDialogItemButton" || !sdkUI(make) ||
           !assigns(bind) || tag(bind.left)!=="ElementAccessExpression" ||
           call(bind.right)!=="DialogControlLastCreated" || !sdkUI(bind.right)) return;
        const field=id(bind.left.expression), index=id(bind.left.argumentExpression);
        if(!field || localNames.has(field) || !ints.has(index) || op(step)!=="+=" ||
           id(step.left)!==index || spell(step.right)!=="1") return;
        const args=make.arguments, caption=args[7];
        if(!(global(args[0]) && spell(args[0])===owner ||
             call(args[0])==="DialogLastCreated" && sdkUI(args[0])) ||
           ![1,2,3,6,8].every(i=>constant(args[i])) ||
           ![4,5].every(i=>ints.has(id(args[i])) || constant(args[i])) ||
           !(constant(caption) || tag(caption)==="ElementAccessExpression" &&
             id(caption.expression) && id(caption.argumentExpression)===index) ||
           defs.has("StringToText") || hiddenCalls.has("StringToText")) return;
        function pure(n) {
            if(id(n) || constant(n)) return true;
            if(tag(n)==="ParenthesizedExpression") return pure(n.expression);
            if(tag(n)==="ElementAccessExpression") return id(n.expression) && pure(n.argumentExpression);
            return ["==","!=","<=",">=","<",">","&&","||"].includes(op(n)) && pure(n.left) && pure(n.right);
        }
        function local(stmt) {
            if(tag(stmt)==="IfStatement") return pure(stmt.expression) &&
                stmt.thenStatement?.statements?.every(local) &&
                (!stmt.elseStatement || stmt.elseStatement.statements?.every(local));
            const e=direct(stmt);
            return ["=","+=","-="].includes(op(e)) && ints.has(id(e.left)) &&
                id(e.left)!==index && constant(e.right);
        }
        if(!pure(loop.expression) || !pure(body[0].expression)) return;
        const setters=new Set(["libNtve_gf_SetDialogItemImageType","libNtve_gf_SetDialogItemImage",
                               "libNtve_gf_SetDialogItemStyle"]);
        const replay=[];
        for(const row of rows.slice(2)) {
            if(local(row)) continue;
            const e=direct(row);
            if(!setters.has(call(e)) || !sdkUI(e)) return;
            const [cursor,value,seats]=e.arguments;
            if(call(cursor)!=="DialogControlLastCreated" || !sdkUI(cursor) || !constant(value) ||
               call(seats)!=="PlayerGroupAll" || seats.arguments.length ||
               defs.has("PlayerGroupAll") || hiddenCalls.has("PlayerGroupAll")) return;
            replay.push(spell(e)+";");
        }
        // The per-seat snapshot restores offsets and captions before input
        // resumes. Rust requires a typed property proof for this recipe.
        const values=args.map(spell);
        values[0]=owner;
        values[4]=values[5]="0";
        values[7]='StringToText("")';
        sparseButtons.push([field+"[]",owner,call(make)+"("+values.join(", ")+"); "+
            field+"[i0]=DialogControlLastCreated(); "+replay.join(" ")]);
    }
    // Keep literal subscripts in delayed bindings. Rust resolves array types,
    // sizes and the complete set of writer positions against the same tree.
    const declared=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration").map(n=>spell(n.name)));
    function cell(n) {
        if (tag(n)!=="ElementAccessExpression" || tag(n.expression)!=="Identifier" ||
            tag(n.argumentExpression)!=="NumericLiteral") return "";
        const base=spell(n.expression), index=spell(n.argumentExpression);
        if (!declared.has(base) || localNames.has(base) || !/^(?:0|[1-9][0-9]*)$/.test(index)) return "";
        return base+"["+index+"]";
    }
    // A zero-duration fade cannot yield or replace LastCreated. Replay
    // this initializer only when every argument is independent of the map.
    function childBinding(list,index) {
        const fade=direct(list[index]);
        if (call(fade)!=="DialogControlFadeTransparency") return [fade,""];
        const [control,group,duration,value]=fade.arguments;
        if (fade.arguments.length!==4 || !sdkUI(fade) ||
            call(control)!=="DialogControlLastCreated" || !sdkUI(control) ||
            call(group)!=="PlayerGroupAll" || group.arguments.length ||
            hiddenCalls.has("PlayerGroupAll") || defs.has("PlayerGroupAll") ||
            tag(duration)!=="NumericLiteral" || Number(spell(duration))!==0 ||
            tag(value)!=="NumericLiteral") return [null,""];
        return [direct(list[index+1]),spell(fade)+"; "];
    }
    // A window can be destroyed by the very handler that is waiting. Its
    // constructor must stop before dispatch, timers, sounds and animation.
    // The epoch registry, not the current value of the map variable, owns
    // the old handle. Child claims remain separate per literal array slot.
    function suspended(fn,list,start,owner) {
        const get=i=>direct(list[i]);
        let last=list.length-1;
        if(tag(list[last])==="ReturnStatement") last--;
        const destroy=get(last);
        if(call(destroy)!=="DialogDestroy" || destroy.arguments.length!==1 ||
           spell(destroy.arguments[0])!==owner || !global(destroy.arguments[0]) ||
           hiddenCalls.has("DialogDestroy") || defs.has("DialogDestroy") ||
           !get(start).arguments.every(constant)) return;
        const seats=n=>call(n)==="PlayerGroupAll" && !n.arguments.length &&
            !defs.has("PlayerGroupAll") && !hiddenCalls.has("PlayerGroupAll");
        const targets=[], prefix=[spell(get(start)),spell(get(start+1))];
        let i=start+2, base="";
        while(i<last) {
            const e=get(i),name=call(e);
            if(name!=="DialogSetImageVisible" && name!=="DialogSetVisible") break;
            if(!sdkUI(e) || spell(e.arguments[0])!==owner || !constant(e.arguments.at(-1))) return;
            if(name==="DialogSetImageVisible") prefix.push(spell(e));
            // The authored group may be local. Actual per-seat visibility
            // is restored from the saved surface, never recomputed here.
            else if(!seats(e.arguments[1]) && tag(e.arguments[1])!=="Identifier") return;
            i++;
        }
        while(i<last && call(get(i))==="libNtve_gf_CreateDialogItemImage") {
            const make=get(i), bind=get(i+1);
            if(!sdkUI(make) || call(make.arguments[0])!=="DialogLastCreated" ||
               !sdkUI(make.arguments[0]) || !make.arguments.slice(1).every(constant) ||
               !assigns(bind) || !cell(bind.left) || call(bind.right)!=="DialogControlLastCreated" ||
               !sdkUI(bind.right)) return;
            if(!base) base=spell(bind.left.expression);
            if(base!==spell(bind.left.expression)) return;
            const code=[call(make)+"("+[owner,...make.arguments.slice(1).map(spell)].join(", ")+")",spell(bind)];
            const writes=[];
            i+=2;
            while(i<last) {
                const e=get(i), op=call(e);
                if(!["DialogControlFadeTransparency","libNtve_gf_SetDialogItemDesaturated",
                     "libNtve_gf_SetDialogItemDesaturationColor"].includes(op)) break;
                const args=e.arguments;
                if(!sdkUI(e) || call(args[0])!=="DialogControlLastCreated" ||
                   !sdkUI(args[0])) return;
                if(op==="DialogControlFadeTransparency") {
                    if(!seats(args[1]) || !args.slice(2).every(constant)) return;
                } else {
                    if(!seats(args[2]) || !constant(args[1])) return;
                    code.push(spell(e));
                    writes.push(op);
                }
                i++;
            }
            targets.push([cell(bind.left),bind.right.expression.pos,code.join("; ")+";",writes]);
            prefix.push(...code);
        }
        if(!targets.length || !list.slice(i,last).some(s=>call(direct(s))==="Wait")) return;
        // Per-cell defaults are valid only when named references cannot
        // change those properties later or export a handle to another owner.
        if(!umsEveryNode(file,n=>{
            if(tag(n)!=="Identifier" || spell(n)!==base) return true;
            const p=n.parent;
            if(tag(p)==="VariableDeclaration" && p.name===n && !p.initializer) return true;
            if(tag(p)!=="ElementAccessExpression" || p.expression!==n) return false;
            const use=p.parent;
            if(assigns(use) && use.left===p && spell(use.right)==="c_invalidDialogControlId") {
                let f=use;
                while(f && tag(f)!=="FunctionDeclaration") f=f.parent;
                return f && spell(f.name)===umsStartupSymbols(file,tag,spell).globals &&
                    !declared.has("c_invalidDialogControlId");
            }
            return (assigns(use) && use.left===p && call(use.right)==="DialogControlLastCreated" &&
                targets.some(t=>t[1]===use.right.expression.pos)) ||
                (call(use)==="DialogControlFadeTransparency" && sdkUI(use) && use.arguments[0]===p);
        })) return;
        suspendedPanels.push([owner,spell(fn.name),prefix.join("; ")+";",targets]);
    }
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        const list=fn.body.statements;
        let key="", bind, waited=false, sibling=false;
        for (let i=0;i<list.length;i++) {
            const expr=direct(list[i]), name=call(expr);
            if(tag(list[i])==="IfStatement") alternatives(list,i);
            if(name==="libNtve_gf_CreateDialogItemLabel") caption(list,i,expr);
            if (creates.has(name) && sdkUI(expr) &&
                expr.arguments.slice(1).every(constant)) {
                const [child,initializer]=childBinding(list,i+1);
                if (assigns(child) && call(child.right)==="DialogControlLastCreated" &&
                    sdkUI(child.right)) {
                    const owner=cell(expr.arguments[0]);
                    const id=global(child.left)?spell(child.left):cell(child.left);
                    if (id && (owner || (global(expr.arguments[0]) && global(child.left)))) {
                        const recipe=[owner||spell(expr.arguments[0]),id,child.right.expression.pos,
                            spell(expr)+"; "+initializer+id+"=DialogControlLastCreated();"];
                        if (!owner) explicitChildren.push(recipe);
                        // Never copy intervening scenario actions into a factory.
                        // Rust validates literal siblings as a single group.
                        if (owner || initializer) children.push(recipe);
                    }
                }
            }
            if (name==="DialogCreate") {
                key="";
                const next=direct(list[i+1]);
                if (!sdkUI(expr) || !assigns(next) || tag(next.left)!=="Identifier" ||
                    call(next.right)!=="DialogLastCreated" ||
                    !sdkUI(next.right)) continue;
                key=spell(next.left);
                reused(list,i,key);
                suspended(fn,list,i,key);
                bind=next.right.pos;
                waited=false;
                sibling=false;
                i++;
                continue;
            }
            if (!key) continue;
            if (!waited && tag(list[i])==="WhileStatement" &&
                (i+1===list.length || i+2===list.length && tag(list[i+1])==="ReturnStatement" &&
                 (!list[i+1].expression || constant(list[i+1].expression)))) sparse(list[i],key,list);
            if (name==="Wait" && expr.arguments.length===2 &&
                tag(expr.arguments[0])==="NumericLiteral" &&
                ["c_timeReal","c_timeGame"].includes(spell(expr.arguments[1]))) {
                waited=true;
                continue;
            }
            if (!expr || (assigns(expr) && spell(expr.left)===key) || !keepsDialog(expr)) {
                key="";
                continue;
            }
            if (!waited || !creates.has(name) || !sdkUI(expr)) continue;
            const target=expr.arguments[0];
            const implicit=call(target)==="DialogLastCreated" && sdkUI(target);
            if (spell(target)===key || (implicit && sibling)) {
                const bindChild=direct(list[i+1]);
                if (assigns(bindChild) && call(bindChild.right)==="DialogControlLastCreated" &&
                    sdkUI(bindChild.right) && expr.arguments.slice(1).every(constant)) {
                    const id=spell(bindChild.left);
                    const args=[key,...expr.arguments.slice(1).map(spell)];
                    children.push([key,id,bindChild.right.pos,name+"("+args.join(", ")+"); "+
                        id+"=DialogControlLastCreated();"]);
                }
            }
            if (spell(target)===key) {
                sibling=true;
            } else if (call(target)==="DialogLastCreated" && sdkUI(target)) {
                if (sibling) result.push([key,bind,target.pos,target.end,spell(fn.name)]);
            } else {
                // A different explicit parent makes the family ambiguous.
                key="";
            }
        }
    }
    return result;
}
