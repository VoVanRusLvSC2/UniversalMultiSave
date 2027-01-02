// Shared by top-level and conditional include projections.
function umsWindowStatements(original,expr,call,tag,text,locals,shadow) {
        // A zero tick belongs to the running handler. It must remain in the
        // worker. A constructor for already-bound handles cannot yield during
        // Prepare or advance the restored handler a second time.
        return original.filter(n=>{
            const e=expr(n);
            return !(call(e)==="Wait" && !shadow.has("Wait") && !locals.has("Wait") &&
                e.arguments.length===2 && tag(e.arguments[0])==="NumericLiteral" &&
                Number(text(e.arguments[0]))===0 && text(e.arguments[1])==="c_timeGame");
        });
}

// Rebuild only a family already stamped by the original handler. The
// condition belongs to the running game and must never be evaluated again.
function umsConditionalWindows(fn,visit,ctx,onlyList=false) {
    const {tag,text,call,binary,expr,shadow,collisions,bindable,writes,create,windows,controls}=ctx;
    const available=name=>!shadow.has(name) && !collisions.has(name);
    const sdk=node=>available(call(node)) && umsUIArities.get(call(node))===node.arguments.length;
    const arity=new Map([["PlayerGroupAll",0],["Color",3],["ColorWithAlpha",4],
        ["StringExternal",1],["StringToText",1]]);
    const literal=n=>{
        switch(tag(n)) {
        case "NumericLiteral":case "StringLiteral":case "TrueKeyword":case "FalseKeyword":return true;
        case "Identifier":return text(n).startsWith("c_") && available(text(n));
        case "PrefixUnaryExpression":return text(n.operator)==="-" && literal(n.operand);
        case "ParenthesizedExpression":return literal(n.expression);
        case "CallExpression":{
            return arity.get(call(n))===n.arguments.length && available(call(n)) && n.arguments.every(literal);
        }
        default:return false;
        }
    };
    function project(branch) {
        const statements=branch.statements;
        const first=expr(statements[0]);
        if (call(first)!=="DialogCreate" || !sdk(first) || !first.arguments.every(literal)) return;
        let pending="DialogLastCreated", owner="", fresh=false, list=false;
        const journalRows=new Set();
        const assigned=new Set();
        const cells=new Set();
        for (let i=1;i<statements.length;i++) {
            const node=expr(statements[i]);
            if (binary(node)==="=") {
                const key=text(node.left);
                const group=onlyList && owner && !list && tag(node.left)==="ElementAccessExpression" &&
                    ctx.listSiblings?.get(text(node.left.expression)+"[]");
                const sibling=group && group.includes(key);
                if (!pending || call(node.right)!==pending || !sdk(node.right) ||
                    (!sibling && (!bindable(key) || writes.get(key)!==1)) ||
                    !available(key.split(/[.\[]/)[0]) || assigned.has(key)) return;
                if(sibling) for(const cell of group) cells.add(cell);
                if (!owner) {
                    if (key.includes("[")) return;
                    owner=key;
                }
                assigned.add(key);
                pending="";
                continue;
            }
            const name=call(node);
            if (!name || !sdk(node)) return;
            const [target,...args]=node.arguments;
            if (!args.every(literal)) return;
            if (windows.has(name) || create.has(name)) {
                if (!(owner && text(target)===owner) &&
                    !(call(target)==="DialogLastCreated" && sdk(target))) return;
                if (create.has(name)) {
                    if (pending || !owner) return;
                    pending="DialogControlLastCreated";
                    fresh=true;
                    list=name==="DialogControlCreate" &&
                        ["c_triggerControlTypePulldown","c_triggerControlTypeListBox"].includes(text(args[0]));
                }
            } else {
                if (!fresh || call(target)!=="DialogControlLastCreated" || !sdk(target)) return;
                // The live row journal supplies labels and selection, including
                // later player-specific edits. Never append constructor rows.
                if (list && !pending && ["DialogControlAddItem","DialogControlSelectItem"].includes(name)) {
                    journalRows.add(node);
                    continue;
                }
                if (!controls.has(name)) return;
            }
        }
        // A terminal list may follow named fixed slots. The array roster
        // belongs to this branch in full, including its sparse indices.
        if (onlyList && (!list || assigned.size!==2+cells.size || !journalRows.size ||
            [...cells].some(key=>!assigned.has(key)))) return;
        // Removing the journal operations must not discard subsequent
        // controls or their geometry in the same branch.
        if (!pending && assigned.size>=2) visit(fn,statements.filter(s=>!journalRows.has(expr(s))));
    }
    umsWindowBranches(fn,tag,project);
}

// A branch may publish a control after the initial window has been built.
// Recreate only the primitive constructor and static geometry. Presence and
// active transitions come from the checkpoint, never the branch condition.
function umsLateImages(fn,ctx) {
    const {tag,text,expr,call,binary,available,stable,collisions,membersAllowed,writes,
           recipes,children,retiredHere}=ctx;
    const valid=id=>membersAllowed.has(id) && writes.get(id)===1 &&
        !collisions.has(id.split(".")[0]) && !id.includes("[");
    const sdk=(node,name)=>call(node)===name && available(name) &&
        umsUIArities.get(name)===node.arguments.length;
    const method="libNtve_gf_CreateDialogItemImage";
    function inspect(list) {
        for (let i=1;i+1<list.length;i++) {
            const wait=expr(list[i-1]), make=expr(list[i]), bind=expr(list[i+1]);
            if (call(wait)!=="Wait" || !available("Wait") || wait.arguments.length!==2 ||
                !sdk(make,method) || !make.arguments.slice(1).every(stable) ||
                binary(bind)!=="=" || !sdk(bind.right,"DialogControlLastCreated")) continue;
            const parent=text(make.arguments[0]), id=text(bind.left);
            if (!valid(parent) || !valid(id) || !recipes.has(parent) || retiredHere.has(parent) ||
                children.has(id) || id===parent) continue;
            const lines=[text(make)+";",text(bind)+";"];
            for (let j=i+2;j<list.length;j++) {
                const op=expr(list[j]);
                if (!sdk(op,"DialogControlSetFullDialog") || text(op.arguments[0])!==id ||
                    call(op.arguments[1])!=="PlayerGroupAll" || !available("PlayerGroupAll") ||
                    op.arguments[1].arguments.length || !["TrueKeyword","FalseKeyword"].includes(tag(op.arguments[2]))) break;
                lines.push(text(op)+";");
            }
            children.set(id,[parent,lines.join(" ")]);
        }
    }
    umsWindowBranches(fn,tag,branch=>inspect(branch.statements));
}

function umsWindowBranches(fn,tag,inspect) {
    for (const stmt of fn.body.statements) {
        let n=stmt;
        while (tag(n)==="IfStatement") {
            if (tag(n.thenStatement)==="Block") inspect(n.thenStatement);
            n=n.elseStatement;
            if (tag(n)==="Block") inspect(n);
        }
    }
}

function umsStableArgument({tag,text,locals,scalar,reads,call,available,pure}) {
    const stable=x=>{
        if (tag(x)==="Identifier") return !locals.has(text(x)) && !scalar.has(text(x)) && text(x).startsWith("c_");
        if (tag(x)==="CallExpression") return reads.has(call(x)) && available(call(x)) &&
            !["DialogGetHeight","DialogGetWidth"].includes(call(x)) && x.arguments.every(stable);
        if (tag(x)==="BinaryExpression") return pure(x) && stable(x.left) && stable(x.right);
        if (tag(x)==="PrefixUnaryExpression") return pure(x) && stable(x.operand);
        if (tag(x)==="ParenthesizedExpression") return stable(x.expression);
        return ["NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(x));
    };
    return stable;
}

// A dialog may publish its handle only after static artwork. Rebuild that
// uninterrupted prefix in order. Visibility belongs to the saved seat mask.
function umsDecoratedPrefix(list,start,ctx) {
    const {tag,text,expr,call,binary,available,stable,collisions,bindable,writes,lastEscapes}=ctx;
    const native=(node,name)=>call(node)===name && available(name) &&
        !collisions.has(name) && umsUIArities.get(name)===node.arguments.length;
    const make=expr(list[start]);
    if(!native(make,"DialogCreate") || !make.arguments.every(stable)) return;
    const lines=[text(make)+";"];
    let images=0;
    for(let i=start+1;i<list.length;i++) {
        const op=expr(list[i]);
        if(binary(op)==="=") {
            const field=text(op.left);
            if(!images || !native(op.right,"DialogLastCreated") || !bindable(field) ||
                writes.get(field)!==1 || field.includes("[") || collisions.has(field.split(".")[0]) ||
                lastEscapes(list[i].end)) return;
            lines.push(text(op)+";");
            return [field,"\n    "+lines.join("\n    "),op];
        }
        const name=call(op);
        if(!name || !native(op,name) || !native(op.arguments[0],"DialogLastCreated")) return;
        if(name==="DialogSetVisible") {
            if(!["Identifier","PropertyAccessExpression"].includes(tag(op.arguments[1])) ||
               !["TrueKeyword","FalseKeyword"].includes(tag(op.arguments[2]))) return;
            continue;
        }
        if(name==="libNtve_gf_CreateDialogItemImage") images++;
        else if(!["DialogSetImageVisible","DialogSetTransparency"].includes(name)) return;
        if(!op.arguments.slice(1).every(stable)) return;
        lines.push(text(op)+";");
    }
}

// A window can be published before its anonymous artwork. The repair
// publishes only after all allocations succeed. The intervening calls
// must read neither the published field nor any mutable argument.
function umsPublishedArtwork(list,start,ctx) {
    const {tag,text,expr,call,binary,available,stable,collisions,bindable,writes,locals,external}=ctx;
    const native=(node,name)=>call(node)===name && available(name) &&
        !external.has(name) && !collisions.has(name) && umsUIArities.get(name)===node.arguments.length;
    // A pure query can still change across loads (e.g. active player count).
    const immutable=x=>stable(x) && umsEveryNode(x,n=>{
        if(tag(n)==="Identifier") return !external.has(text(n)) && !collisions.has(text(n));
        return tag(n)!=="CallExpression" ||
            ["IntToText","StringToText","StringExternal","Color","ColorWithAlpha"].includes(call(n));
    });
    const make=expr(list[start]), bind=expr(list[start+1]);
    if(!native(make,"DialogCreate") || !make.arguments.every(immutable) ||
       binary(bind)!=="=" || !native(bind.right,"DialogLastCreated")) return;
    const field=text(bind.left), root=field.split(".")[0];
    if(!bindable(field) || writes.get(field)!==1 || field.includes("[") ||
       external.has(root) || locals.has(root) || collisions.has(root)) return;
    const image="libNtve_gf_CreateDialogItemImage", label="libNtve_gf_CreateDialogItemLabel";
    const style="libNtve_gf_SetDialogItemStyle", owners=new Set();
    const calls=[text(make)+";"];
    let i=start+2, decorations=0, last="";
    for(;i<list.length;i++) {
        const op=expr(list[i]), name=call(op);
        if(name===style) {
            if(last!==label || !native(op,style) || !native(op.arguments[0],"DialogControlLastCreated") ||
               tag(op.arguments[1])!=="StringLiteral" || !stable(op.arguments[2]) ||
               call(op.arguments[2])!=="PlayerGroupAll" || op.arguments[2].arguments.length ||
               external.has("PlayerGroupAll") || collisions.has("PlayerGroupAll")) return;
            calls.push(text(op)+";");
            last="";
            continue;
        }
        if(![image,label,"DialogSetImageVisible","DialogSetTransparency","DialogSetVisible"].includes(name)) break;
        if(!native(op,name)) return;
        const [owner,...args]=op.arguments;
        if(text(owner)===field) owners.add(op);
        else if(!native(owner,"DialogLastCreated")) return;
        if(name==="DialogSetVisible") {
            // Visibility is restored by the seat codec after reconstruction.
            if(external.has("PlayerGroupAll") || collisions.has("PlayerGroupAll") ||
               call(args[0])!=="PlayerGroupAll" || args[0].arguments.length ||
               !stable(args[0]) || !["TrueKeyword","FalseKeyword"].includes(tag(args[1]))) return;
            continue;
        }
        if(!args.every(immutable)) return;
        if(name===image || name===label) {
            decorations++;
            last=name;
        }
        // Keep the new window private until every anonymous allocation succeeds.
        calls.push(name+"(DialogLastCreated(),"+args.map(text).join(",")+");");
    }
    if(!decorations) return;
    // A following loop can execute zero times. Its body must replace
    // both cursors before any observation and nothing may borrow them
    // on the loop's fall-through path.
    // Both paths must start a fresh window AND a fresh control. A dialog
    // assignment on its own leaves the last control of this artwork live.
    function replacesCursors(block,at) {
        const next=expr(block[at]), assign=expr(block[at+1]), art=expr(block[at+2]);
        return native(next,"DialogCreate") && next.arguments.every(stable) &&
            binary(assign)==="=" && native(assign.right,"DialogLastCreated") &&
            umsEveryNode(assign.left,n=>tag(n)!=="CallExpression") &&
            native(art,image) && native(art.arguments[0],"DialogLastCreated") &&
            art.arguments.slice(1).every(x=>umsEveryNode(x,n=>tag(n)!=="CallExpression" ||
                (["Color","StringToText"].includes(call(n)) && stable(n))));
    }
    const setup=expr(list[i]);
    if(binary(setup)==="=" && tag(setup.left)==="Identifier" && locals.has(text(setup.left)) &&
       tag(setup.right)==="NumericLiteral" && tag(list[i+1])==="ForStatement") {
        const loop=list[i+1], body=loop.statement?.statements;
        if(!body || ![loop.initializer,loop.condition,loop.expression,loop.incrementor].every(n=>
            !n || umsEveryNode(n,x=>tag(x)!=="CallExpression"))) return;
        if(!replacesCursors(body,0)) return;
        i+=2;
    }
    if(i<list.length && !replacesCursors(list,i) &&
       !(i+1===list.length && tag(list[i])==="ReturnStatement" &&
       (!list[i].expression || ["TrueKeyword","FalseKeyword"].includes(tag(list[i].expression))))) return;
    calls.push(text(bind)+";");
    return [field,"\n    "+calls.join("\n    "),bind,owners];
}

// A published decoration can be retired only when no other handle needs
// rebinding. Inspect uses of the entire record as well as the leaf itself.
function umsDecoratedLifetimes(file,sites,ctx) {
    const {tag,text,binary,call,init,recipes,shadow,collisions,publishedArt}=ctx;
    const result={};
    for(const [key,bind] of sites) {
        const parts=key.split("."), root=parts[0];
        if(!recipes.has(key) || parts.length>2 || collisions.has(root)) continue;
        let declarations=0, clears=0, claims=0, safe=true;
        const stack=[file];
        while(stack.length && safe) {
            const node=stack.pop(), p=node.parent;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
            if(["DialogDestroyAll","DialogControlDestroyAll","DialogControlGetDialog"].includes(call(node))) {
                safe=false;
                break;
            }
            if(tag(node)!=="Identifier" || text(node)!==root) continue;
            if(tag(p)==="VariableDeclaration" && p.name===node && p.parent===file &&
               !p.initializer && (parts.length===2 || text(p.type)==="int")) {
                declarations++;
                continue;
            }
            let ref=node;
            if(parts.length===2) {
                if(tag(p)!=="PropertyAccessExpression" || p.expression!==node) {safe=false;break;}
                if(text(p.name)!==parts[1]) continue;
                ref=p;
            }
            const use=ref.parent;
            if(use===bind && use.left===ref) {claims++;continue;}
            if(publishedArt.get(key)?.[3].has(use) && use.arguments[0]===ref) continue;
            if(binary(use)==="=" && use.left===ref && text(use.right)==="c_invalidDialogId" &&
               use.parent?.parent===init.body) {clears++;continue;}
            const name=call(use);
            if(["DialogSetTransparency","DialogSetVisible","DialogSetImageVisible"].includes(name) &&
               use.arguments[0]===ref && !shadow.has(name) && !collisions.has(name) &&
               umsUIArities.get(name)===use.arguments.length) continue;
            safe=false;
        }
        if(safe && declarations===1 && clears===1 && claims===1) result[key]=[];
    }
    return result;
}

// A repair may run long after DialogLastCreated has changed. Fold a
// constructor dimension only inside a single uninterrupted, size-stable
// registered family. Never read an ambient cursor from a repair helper.
function umsOwnerDimensions(ctor,segment,{tag,text,call,binary,last,available,locals,constants}) {
    const reject=()=>null;
    if(!ctor || ctor.arguments.length!==6 || !segment.every(stmt=>umsEveryNode(stmt,n=>{
        if(tag(n)!=="CallExpression") return true;
        const method=call(n);
        return !["DialogSetSize","DialogSetFullscreen","DialogDestroy","DialogDestroyAll","Wait"].includes(method);
    }))) return reject;
    function evaluate(node,dim,depth=0) {
        if(depth>24) return null;
        const sub=n=>evaluate(n,dim,depth+1);
        switch(tag(node)) {
        case "NumericLiteral":
            return /^[0-9]{1,9}$/.test(text(node)) ? Number(text(node)):null;
        case "Identifier":
            return locals.has(text(node)) ? null : constants.get(text(node)) ?? null;
        case "ParenthesizedExpression":
            return sub(node.expression);
        case "CallExpression": {
            const method=call(node);
            if(!dim || !["DialogGetWidth","DialogGetHeight"].includes(method) ||
               !available(method) || node.arguments.length!==1 ||
               !last(node.arguments[0],"DialogLastCreated")) return null;
            dim.seen=true;
            const size=evaluate(ctor.arguments[method==="DialogGetWidth"?0:1],null,depth+1);
            return Number.isInteger(size) && size>0 && size<=32767 ? size:null;
        }
        case "BinaryExpression": {
            const a=sub(node.left), b=sub(node.right), op=binary(node);
            if(!Number.isInteger(a) || !Number.isInteger(b)) return null;
            const value=op==="+"?a+b:op==="-"?a-b:op==="*"?a*b:null;
            return Number.isInteger(value) && Math.abs(value)<=2147483647 ? value:null;
        }
        default: return null;
        }
    }
    return arg=>{
        const dim={seen:false}, value=evaluate(arg,dim);
        return dim.seen && Number.isInteger(value) ? String(value):null;
    };
}

// A child immediately after a bounded constructor loop can still use its
// iterator in a coordinate. Preserve Galaxy arithmetic and substitute only
// the proven exit value and unshadowed integer constants.
function umsLoopCoordinate(arg,loop,footprint,statements,locals,constants,{tag,text,binary},slot=null) {
    if(!footprint || tag(loop?.incrementor?.left)!=="Identifier") return null;
    const key=text(loop.incrementor.left);
    const decl=statements.filter(s=>tag(s)==="VariableDeclaration" && text(s.name)===key);
    if(decl.length!==1 || text(decl[0].type)!=="int") return null;
    let used=false, budget=96;
    function project(n) {
        if(--budget<0) return null;
        switch(tag(n)) {
        case "Identifier":
            if(text(n)===key) { used=true; return slot ?? String(footprint[2]); }
            if(!locals.has(text(n)) && constants.has(text(n))) return String(constants.get(text(n)));
            return null;
        case "NumericLiteral":
            return /^[0-9]{1,9}$/.test(text(n)) ? text(n) : null;
        case "ParenthesizedExpression":
            return project(n.expression);
        case "PrefixUnaryExpression": {
            const value=project(n.operand);
            return text(n.operator)==="-" && value!==null ? "(-"+value+")" : null;
        }
        case "BinaryExpression": {
            const op=binary(n);
            if(!["+","-","*","/"].includes(op)) return null;
            const a=project(n.left), b=project(n.right);
            if(a===null || b===null || (op==="/" && !/^[1-9][0-9]*$/.test(b))) return null;
            return "("+a+" "+op+" "+b+")";
        }
        default: return null;
        }
    }
    const result=project(arg);
    return used ? result : null;
}

// Extract a single control, never the loop body or its siblings. The
// footprint pass already requires one immediate publication per creation.
function umsLoopChildren(loop,footprint,owner,ctx) {
    const {tag,text,binary,expr,call,last,stable,create,original,locals,constants}=ctx;
    const rows=[];
    let ctor=null, setters=[];
    for(const stmt of loop.statement.statements) {
        const e=expr(stmt);
        if(create.has(call(e))) {
            ctor=e;
            setters=[];
        } else if(binary(e)==="=" && last(e.right,"DialogControlLastCreated")) {
            if(!ctor || !["Button","Image","Label","CheckBox"].some(
                type=>call(ctor)==="libNtve_gf_CreateDialogItem"+type)) continue;
            const target=text(e.left.expression);
            const args=ctor.arguments.slice(1).map(a=>stable(a)?text(a):
                ctx.dimension(a) ?? umsLoopCoordinate(a,loop,footprint,original,locals,constants,ctx,"i0"));
            if(args.every(a=>a!==null) && footprint[0].includes(target)) {
                const code=call(ctor)+"("+[owner,...args].join(", ")+"); "+
                    setters.join(" ")+target+"[i0]=DialogControlLastCreated();";
                rows.push([target+"[]",owner,footprint[1],footprint[2],code]);
            }
            ctor=null;
        } else if(ctor) {
            // No timed action may restart when just one cell is missing.
            if(call(e)!=="libNtve_gf_SetDialogItemAcceptMouse" ||
               !last(e.arguments[0],"DialogControlLastCreated") ||
               !e.arguments.slice(1).every(stable)) ctor=null;
            else setters.push(text(e)+"; ");
        }
    }
    return rows;
}

// A detached row is populated later than its parent. Prove the loop bound,
// slot and affine Y coordinate from adjacent assignments. Only the constructor
// is replayed, never the loop or the surrounding event handler.
function umsDetachedRows(stmts,{tag,text,expr,call,binary,last,stable,locals,available,collisions}) {
    const rows=[], ints=new Map();
    const id=n=>tag(n)==="Identifier" ? text(n) : "";
    const literal=n=>/^-?[0-9]{1,6}$/.test(text(n)) ? Number(text(n)) : NaN;
    const unwrap=n=>tag(n)==="ParenthesizedExpression" ? n.expression : n;
    for(const stmt of stmts) {
        if(tag(stmt)==="VariableDeclaration" && text(stmt.type)==="int") {
            const name=text(stmt.name);
            ints.set(name,ints.has(name)?null:stmt);
        }
    }
    for(let i=3;i<stmts.length;i++) {
        const loop=stmts[i];
        if(tag(loop)!=="ForStatement" || loop.statement?.statements?.length!==4) continue;
        const init=loop.initializer, test=loop.condition, step=loop.incrementor;
        if(binary(init)!=="=" || binary(test)!=="<=" || binary(step)!=="+=") continue;
        const iterator=id(init.left), bound=ints.get(id(test.right));
        if(!bound?.modifiers?.some(t=>tag(t)==="ConstKeyword") || bound.end>loop.pos ||
           id(test.left)!==iterator || id(step.left)!==iterator || literal(step.right)!==1) continue;
        const [x,y,index]=stmts.slice(i-3,i).map(expr);
        if(![x,y,index].every(n=>binary(n)==="=")) continue;
        const names=[id(x.left),id(y.left),id(index.left),iterator];
        if(new Set(names).size!==4 || !names.every(k=>ints.get(k)?.end<=stmts[i-3].pos)) continue;
        const [cx,cy,slot]=names;
        const low=literal(index.right), high=literal(bound.initializer)+1;
        if(!(0<=low && low<high && high<=512) || literal(init.right)!==low) continue;
        const [make,bind,move,next]=loop.statement.statements.map(expr);
        const maker=call(make);
        if(!["libNtve_gf_CreateDialogItemImage","libNtve_gf_CreateDialogItemLabel"].includes(maker) ||
           !available(maker) || collisions.has(maker) || umsUIArities.get(maker)!==make.arguments.length ||
           binary(bind)!=="=" || tag(bind.left)!=="ElementAccessExpression" ||
           id(bind.left.argumentExpression)!==slot || !last(bind.right,"DialogControlLastCreated")) continue;
        const args=make.arguments, host=id(args[0]), field=id(bind.left.expression);
        if(!host || !field || locals.has(host) || locals.has(field) || id(args[4])!==cx || id(args[5])!==cy ||
           !args.every((a,k)=>k===0 || k===4 || k===5 || stable(a))) continue;
        function delta(n,key) {
            if(binary(n)!=="=" || id(n.left)!==key) return NaN;
            const rhs=unwrap(n.right);
            return binary(rhs)==="+" && id(rhs.left)===key ? literal(rhs.right) : NaN;
        }
        const startX=literal(x.right), startY=literal(y.right), stride=delta(move,cy);
        if(![startX,startY,stride].every(Number.isInteger) || delta(next,slot)!==1) continue;
        const values=args.map(text);
        values[5]="("+startY+" + (i0 - "+low+") * ("+stride+"))";
        values[4]=String(startX);
        rows.push([field+"[]",host,low,high,maker+"("+values.join(", ")+"); "+field+"[i0]=DialogControlLastCreated();"]);
    }
    return rows;
}

// A retained window can be created again after a round reset. This proof
// permits releasing the current family when the saved family was absent.
// It cannot prove a single historical generation or certify delivery order.
function umsRetainedWindows(sites,ctx) {
    const {tag,text,call,binary,expr,refs,bindings,init,recipes,activations,scalar,collisions,
           shadow,graphWrite,children,implicit,create,eventReads}=ctx;
    const windows={};
    if(!sites.size) return windows;
    const borrowed=umsRetainedBorrows(eventReads,ctx);
    if(!borrowed) return windows;
    for(const [key,[fn,members,body,stable,bars,seated]] of sites) {
        if(!recipes.has(key) || activations.get(text(fn.name))!==1 ||
           members.some(id=>(children.get(id) ?? ctx.pendingLabels.get(id))?.[0]!==key)) continue;
        const end=body.at(-1), outer=fn.body.statements;
        if(!outer.includes(end)) continue;
        // An implicit reference after publication can leak either handle.
        // An unrelated subsequent dialog does not replace the control cursor.
        const tail=outer.slice(outer.indexOf(end)+1);
        if(!seated && [...implicit].some(n=>n.pos>=end.end && n.end<=fn.body.end) &&
           !umsFamilyExit(tail,stable,ctx)) continue;
        // The published window and its implicit cursor coincide inside
        // this contiguous, non-yielding sequence. Never accept a peer ID.
        const claim=body.find(s=>binary(expr(s))==="=" && text(expr(s).left)===key);
        const parent=e=>call(e)==="DialogLastCreated" || (claim && e.pos>=claim.end && text(e)===key);
        if(body.some((s,index)=>{
            if(seated && (seated.has(s) || seated.has(body[index+1]))) return false;
            if(bars && bars.settings.has(s)) return false;
            if(ctx.labelSetup.has(expr(s))) return false;
            const e=expr(s);
            if(bindings.has(e)) {
                if(binary(e)==="=") return ![key,...members].includes(text(e.left)) ||
                    call(e.right)!==(text(e.left)===key?"DialogLastCreated":"DialogControlLastCreated");
                return !["libNtve_gf_CreateDialogItemButton","libNtve_gf_CreateDialogItemLabel","libNtve_gf_CreateDialogItemCheckBox"].includes(call(e)) ||
                    !parent(e.arguments[0]) || !e.arguments.slice(1).every(arg=>stable(arg) || ctx.journalCaptions.has(arg)) ||
                    (call(e)==="libNtve_gf_CreateDialogItemLabel" && text(e.arguments[8])!=="false");
            }
            if(create.has(call(e))) {
                // Anonymous artwork is immutable and replayed by the parent.
                return call(e)!=="libNtve_gf_CreateDialogItemLabel" ||
                    !parent(e.arguments[0]) || text(e.arguments[8])!=="false" ||
                    !e.arguments.slice(1).every(stable);
            }
            if(call(e)==="DialogCreate") return e.arguments.length!==6 || !e.arguments.every(stable);
            return !graphWrite(e) || !parent(e.arguments[0]) ||
                !e.arguments.slice(1).every(stable);
        })) continue;
        let hides=0, presenceTests=0;
        function owned(id) {
            if(!scalar.has(id) || collisions.has(id) || !refs.has(id)) return false;
            const sentinel=id===key?"c_invalidDialogId":"c_invalidDialogControlId";
            let clears=0, claims=0, declarations=0;
            for(const n of refs.get(id)) {
                const p=n.parent;
                if(tag(p)==="VariableDeclaration" && p.name===n && tag(p.parent)==="SourceFile" &&
                   !p.initializer && text(p.type)==="int") {declarations++;continue;}
                if(binary(p)==="=" && p.left===n) {
                    if(bindings.has(p) && body.includes(p.parent)) {claims++;continue;}
                    if(p.parent.parent===init.body && text(p.right)===sentinel) {clears++;continue;}
                    return false;
                }
                if(id!==key) {
                    if(borrowed.has(p)) continue;
                    if(bars && bars.meters.has(id) && p.arguments?.[0]===n &&
                       ["libNtve_gf_SetDialogItemCurrentValue","libNtve_gf_SetDialogItemTooltip"].includes(call(p)) &&
                       p.arguments.length===3 && !shadow.has(call(p)) && !collisions.has(call(p))) continue;
                    // Non-handle arguments are validated by the per-child
                    // property journal before a family can be selected.
                    if(["DialogControlSetEnabled","libNtve_gf_SetDialogItemText"].includes(call(p)) &&
                       p.arguments[0]===n && p.arguments.length===3 &&
                       !shadow.has(call(p)) && !collisions.has(call(p))) continue;
                    if(["==","!="].includes(binary(p)) && !shadow.has("EventDialogControl") &&
                       call(p.left===n?p.right:p.left)==="EventDialogControl") continue;
                    return false;
                }
                // Comparing the handle with its own invalid value observes
                // presence only. Comparisons with peers can expose identity.
                if(["==","!="].includes(binary(p)) && !shadow.has(sentinel) &&
                   !collisions.has(sentinel) && text(p.left===n?p.right:p.left)===sentinel) {
                    presenceTests++;
                    continue;
                }
                if(!call(p) || p.arguments[0]!==n) return false;
                if(create.has(call(p)) && body.includes(p.parent) && p.parent.expression===p) continue;
                if(call(p)==="UMSL47_HideDialog" && p.arguments.length===1) {hides++;continue;}
                if(graphWrite(p) || (call(p)==="DialogIsVisible" && p.arguments.length===2 &&
                   !shadow.has(call(p)))) continue;
                return false;
            }
            return declarations===1 && clears===1 && claims===1;
        }
        if(![key,...members].every(owned)) continue;
        if(hides) windows[key]=[text(fn.name),hides,members];
        else if(presenceTests) windows[key]=[text(fn.name),presenceTests,members,"presence"];
        if(seated && Object.hasOwn(windows,key)) {
            windows[key].push(umsSeatCursorTail(tail,ctx));
        }
    }
    return windows;
}

// Project call order up to the next top-level child allocation. A loop or
// branch may execute zero times. Rust must prove both independent cursors
// are replaced, without relying on an allocation inside an optional path.
function umsSeatCursorTail(tail,{tag,text,call,expr,functions,shadow,collisions,create}) {
    let remaining=512;
    function calls(node,out,direct=null,predicate=false) {
        if(!node || remaining<0) return;
        if(--remaining<0) {out.push(null);return;}
        if(tag(node)!=="CallExpression") {
            sdk_utils.forEachChild(node,n=>{calls(n,out,null,predicate);});
            return;
        }
        const id=call(node), size=node.arguments.length;
        if(!id || tag(node.expression)!=="Identifier" || collisions.has(id)) {out.push(null);return;}
        for(const arg of node.arguments) calls(arg,out,null,predicate);
        if(shadow.has(id)) {
            const targets=functions.filter(f=>text(f.name)===id);
            if(predicate || targets.length!==1 || targets[0].parameters.length!==size ||
               text(targets[0].type)!=="bool") {out.push(null);return;}
            const body=[];
            calls(targets[0].body,body,null,true);
            out.push(["predicate",id,body]);
            return;
        }
        const maker=node===direct && umsUIArities.get(id)===size &&
            (id==="DialogCreate" || create.has(id));
        out.push([maker?"allocate":"call",id,size]);
    }
    function block(statements,depth) {
        if(depth>8) return [null];
        const out=[];
        for(const s of statements) {
            if(remaining<0) return [null];
            if(tag(s)==="ExpressionStatement") {
                calls(expr(s),out,expr(s));
                if(create.has(call(expr(s)))) break;
            } else if(tag(s)==="ForStatement" && tag(s.statement)==="Block") {
                for(const n of [s.initializer,s.condition,s.incrementor]) calls(n,out);
                out.push(["branch","",block(s.statement.statements,depth+1)]);
            } else if(tag(s)==="IfStatement" && tag(s.thenStatement)==="Block" && !s.elseStatement) {
                calls(s.expression,out);
                out.push(["branch","",block(s.thenStatement.statements,depth+1)]);
            } else {out.push(null);break;}
        }
        return out;
    }
    return block(tail,0);
}

// A transient dialog local cannot be an alias of a retained map window
// when its only reaching definition is an immediately published allocation.
function umsLocalDestroy(drop,{tag,text,call,binary,expr,shadow,collisions}) {
    const valid=(n,name,k)=>call(n)===name && n.arguments.length===k &&
        !shadow.has(name) && !collisions.has(name);
    if(!valid(drop,"DialogDestroy",1) || tag(drop.arguments[0])!=="Identifier" ||
       expr(drop.parent)!==drop || tag(drop.parent.parent)!=="Block") return false;
    const block=drop.parent.parent.statements, id=text(drop.arguments[0]);
    let fn=drop;
    while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
    if(!fn || fn.parameters.some(p=>text(p.name)===id)) return false;
    const decl=fn.body.statements.filter(s=>tag(s)==="VariableDeclaration" && text(s.name)===id);
    if(decl.length!==1 || text(decl[0].type)!=="int" || decl[0].initializer) return false;
    const at=block.findIndex(stmt=>{
        const set=expr(stmt);
        return binary(set)==="=" && text(set.left)===id && valid(set.right,"DialogLastCreated",0);
    });
    if(at<1 || block[at].pos<=decl[0].pos || block[at].end>drop.pos ||
       !valid(expr(block[at-1]),"DialogCreate",6)) return false;
    return umsEveryNode(fn.body,n=>{
        if(tag(n)!=="Identifier" || text(n)!==id || n===decl[0].name ||
           n===drop.arguments[0] || n===expr(block[at]).left) return true;
        const p=n.parent;
        if(binary(p)==="=" && p.left===n && text(p.right)==="c_invalidDialogId" &&
           p.parent.parent===fn.body && p.end<block[at].pos) return true;
        if(n.pos<block[at].end || n.pos>drop.pos || !call(p) || p.arguments[0]!==n) return false;
        return ["DialogSetVisible","DialogSetImageVisible","libNtve_gf_CreateDialogItemLabel",
                "libNtve_gf_CreateDialogItemImage"].includes(call(p)) &&
               valid(p,call(p),umsUIArities.get(call(p)));
    });
}

// DialogLastCreated and DialogControlLastCreated are independent. Require
// the next window AND the first unconditional allocation inside it.
function umsNextFamily(list,start,stable,{tag,text,expr,call,binary,create,shadow,collisions,graphWrite}) {
    const make=expr(list[start]);
    if(call(make)!=="DialogCreate" || shadow.has("DialogCreate") || collisions.has("DialogCreate") ||
       make.arguments.length!==6 || !make.arguments.every(stable)) return false;
    let published="";
    for(const stmt of list.slice(start+1)) {
        const node=expr(stmt);
        if(!node) return false;
        const assigned=binary(node)==="=";
        if(assigned && tag(node.left)!=="Identifier" &&
           !(tag(node.left)==="ElementAccessExpression" && tag(node.left.expression)==="Identifier" &&
             tag(node.left.argumentExpression)==="Identifier")) return false;
        const e=assigned?node.right:node;
        const name=call(e);
        if(!name || shadow.has(name) || collisions.has(name) ||
           umsUIArities.get(name)!==e.arguments.length) return false;
        if(assigned && name==="DialogLastCreated") {
            published=tag(node.left)==="Identifier"?text(node.left):"";
            continue;
        }
        if(!e.arguments.length || !((published && text(e.arguments[0])===published) ||
           (call(e.arguments[0])==="DialogLastCreated" && !e.arguments[0].arguments.length)) ||
           shadow.has("DialogLastCreated") || collisions.has("DialogLastCreated") ||
           !e.arguments.slice(1).every(stable)) return false;
        if(create.has(name)) return true;
        if(assigned || !graphWrite(e)) return false;
    }
    return false;
}

// A generated player loop can be empty. Closing a cursor inside its body
// proves only that iteration. The outer fallthrough still needs checking.
function umsFamilyExit(list,stable,ctx,depth=0) {
    if(depth>32) return false;
    const {tag,call,expr,shadow,collisions}=ctx;
    const primitive=new Map([["PlayerGroupActive",0],["PlayerGroupNextPlayer",2],
        ["PlayerGroupCount",1]]);
    const independent=root=>umsEveryNode(root,n=>tag(n)!=="CallExpression" ||
        (primitive.get(call(n))===n.arguments.length && !shadow.has(call(n)) && !collisions.has(call(n))));
    for(let i=0;i<list.length;i++) {
        const node=list[i];
        if(call(expr(node))==="DialogCreate") return umsNextFamily(list,i,stable,ctx);
        if(tag(node)==="WhileStatement") {
            if(tag(node.statement)!=="Block" || !independent(node.expression) ||
               !umsFamilyExit(node.statement.statements,stable,ctx,depth+1)) return false;
            continue;
        }
        if(!independent(node)) return false;
    }
    return true;
}

// An asynchronously dispatched animation can sit between two constructors.
// Follow its unique registration and prove the callback cannot read, replace
// or export either LastCreated cursor. It remains in the original handler;
// replaying the dialog must never dispatch the animation a second time.
function umsIndependentDispatch(invoke,members,ctx) {
    const {tag,text,call,binary,functions,references,activations,shadow,collisions,imports}=ctx;
    const available=name=>!shadow.has(name) && !collisions.has(name) && !imports.has(name);
    if(!references || call(invoke)!=="TriggerExecute" || invoke.arguments.length!==3 ||
       !available("TriggerExecute") || !available("TriggerCreate")) return false;
    const [handle,conditions,wait]=invoke.arguments;
    if(tag(handle)!=="Identifier" || tag(wait)!=="FalseKeyword" ||
       !["TrueKeyword","FalseKeyword"].includes(tag(conditions)) || !available(text(handle))) return false;
    const refs=references.get(text(handle));
    if(!refs || refs.length!==3 || !refs.includes(handle)) return false;
    const declaration=refs.find(n=>tag(n.parent)==="VariableDeclaration" &&
        n.parent.name===n && text(n.parent.type)==="trigger" && !n.parent.initializer);
    const target=refs.find(n=>binary(n.parent)==="=" && n.parent.left===n &&
        tag(n.parent.parent)==="ExpressionStatement");
    const make=target?.parent.right;
    if(!declaration || call(make)!=="TriggerCreate" || make.arguments.length!==1 ||
       tag(make.arguments[0])!=="StringLiteral") return false;
    const callback=text(make.arguments[0]).slice(1,-1);
    const bodies=functions.filter(fn=>text(fn.name)===callback);
    if(bodies.length!==1 || activations.get(callback)!==1 || imports.has(callback) ||
       !references.get(callback)?.every(n=>tag(n.parent)==="FunctionDeclaration")) return false;
    const fn=bodies[0];
    if(text(fn.type)!=="bool" || fn.parameters.length!==2 ||
       !fn.parameters.every(p=>text(p.type)==="bool")) return false;
    const locals=new Set(fn.body.statements.filter(s=>tag(s)==="VariableDeclaration" &&
        ["fixed","int","bool"].includes(text(s.type))).map(s=>text(s.name)));
    const paint=new Set(["libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemImage2",
        "DialogControlSetVisible","DialogControlSetEnabled","DialogControlFadeTransparency"]);
    let consumed=false;
    const safe=umsEveryNode(fn.body,n=>{
        if(binary(n)==="=") return tag(n.left)==="Identifier" && locals.has(text(n.left));
        if(tag(n)!=="CallExpression") return true;
        const id=call(n);
        if(!available(id)) return false;
        if(id==="Wait") return n.arguments.length===2;
        if(id==="PlayerGroupAll") return !n.arguments.length;
        if(!paint.has(id) || n.arguments.length!==umsUIArities.get(id) ||
           !members.includes(text(n.arguments[0]))) return false;
        consumed=true;
        return true;
    });
    return safe && consumed;
}

// A map-init callback may construct several complete groups before a later
// Wait. Inspect a contiguous group, then prove that neither implicit cursor
// can escape before the next allocation. An empty loop is not a boundary.
// A fresh dialog takes only the window cursor. A grid or branch inside
// that dialog can still see the previous button. Reuse the control CFG,
// including the loop's zero-iteration edge, after verifying the new owner.
// Don't traverse helpers or dispatches here: their reference tables have
// not been populated by the separate control-ownership pass.
function umsStartupHandoff(list,next,stable,ctx) {
    const {tag,text,expr,call,shadow,collisions,imports,file}=ctx;
    if(!file || typeof umsCursorFlow!=="function" || typeof umsCursorFactories==="undefined") return false;
    const ctor=expr(list[next]);
    const hidden=new Set([...imports,...shadow,...collisions,"Wait","TriggerExecute"]);
    const sdkUI=e=>!hidden.has(call(e)) && umsUIArities.get(call(e))===e.arguments.length;
    if(call(ctor)!=="DialogCreate" || !sdkUI(ctor) || !ctor.arguments.every(stable)) return false;
    const flow=umsCursorFlow(file,{
        tag,spell:text,call,hiddenCalls:hidden,shadowedConstants:hidden,
        localNames:collisions,defs:new Map(),linked:new Map(),controlParent:()=>null,
        sdkUI,stockType:e=>call(e)==="libNtve_gf_CreateDialogItemButton" && sdkUI(e)
    });
    const dependencies=flow.proof(list,next+1);
    return !!dependencies && dependencies.every(name=>!hidden.has(name));
}

function umsSegmentBody(fn, block, start, stop, members, stable, ctx) {
    const {tag,text,expr,call,binary,create,shadow,collisions,graphWrite}=ctx;
    const native=e=>call(e) && !shadow.has(call(e)) && !collisions.has(call(e)) &&
        umsUIArities.get(call(e))===e.arguments.length;
    const getter=(e,id)=>call(e)===id && native(e);
    const windowOp=e=>graphWrite(e) || call(e)==="DialogSetFullscreen";
    const original=fn.body.statements;
    const begin=original.indexOf(block[start]);
    if(begin<0 || !members.length || new Set(members).size!==members.length) return false;
    let pending="DialogLastCreated", published=0;
    for(let i=start;i<stop;i++) {
        const statement=block[i];
        if(statement!==original[begin+i-start]) return false;
        // A validated per-seat visibility loop creates no control. The
        // seed and loop must still be adjacent in the unfiltered handler.
        if(!pending && !published && i+1<stop && ctx.seatVisibility?.has(block[i+1]) &&
           block[i+1]===original[begin+i-start+1]) {
            i++;
            continue;
        }
        const e=expr(statement);
        if(i===start) {
            if(!getter(e,"DialogCreate") || !e.arguments.every(stable)) return false;
        } else if(binary(e)==="=") {
            if(!pending || !getter(e.right,pending) || tag(e.left)!=="Identifier") return false;
            if(pending==="DialogControlLastCreated" && text(e.left)!==members[published++]) return false;
            pending="";
        } else if(!native(e) || !e.arguments.slice(1).every(stable)) return false;
        else if(windowOp(e)) {
            if(!getter(e.arguments[0],"DialogLastCreated")) return false;
        } else if(create.has(call(e))) {
            if(pending || !getter(e.arguments[0],"DialogLastCreated")) return false;
            pending="DialogControlLastCreated";
        } else if(pending==="DialogControlLastCreated" && ctx.artSetters?.has(call(e))) {
            // Only replay immutable all-seat artwork before publication.
            if(!getter(e.arguments[0],"DialogControlLastCreated") ||
               call(e.arguments[2])!=="PlayerGroupAll" || e.arguments[2].arguments.length ||
               [call(e),"PlayerGroupAll"].some(id=>shadow.has(id) || collisions.has(id) ||
                    ctx.imports.has(id))) return false;
        } else if(!(published || pending==="DialogControlLastCreated") ||
                  !getter(e.arguments[0],"DialogControlLastCreated") ||
                  !["DialogControlFadeTransparency","DialogControlSetFullDialog",
                    "DialogControlSetVisible","DialogControlSetEnabled"].includes(call(e))) return false;
    }
    return !pending && published===members.length;
}

function umsStartupSegment(fn, block, start, stop, members, stable, ctx) {
    if(!umsSegmentBody(fn,block,start,stop,members,stable,ctx)) return false;
    const {expr,graphWrite,call}=ctx;
    const original=fn.body.statements, begin=original.indexOf(block[start]);
    const windowOp=e=>graphWrite(e) || call(e)==="DialogSetFullscreen";
    let next=begin+stop-start;
    while (next<original.length && umsIndependentDispatch(expr(original[next]),members,ctx)) next++;
    return umsNextFamily(original,next,stable,{...ctx,graphWrite:windowOp}) ||
        umsStartupHandoff(original,next,stable,ctx);
}

// The list analysis has checked purity and the enclosing cursor lifetime.
// Match the same adjacent statements again in the independent factory tree.
// A similar operation on an earlier control or another branch stays intact.
function umsOmitListRows(statements, claims, {tag,text,call,binary,expr}) {
    const omit=new Set();
    function matches(stmt,value) {
        const action=expr(stmt);
        if(tag(stmt)!=="ExpressionStatement" || action?.arguments?.length!==3) return false;
        const [id,group,arg]=action.arguments;
        if(call(id)!=="DialogControlLastCreated" || id.arguments.length ||
           call(group)!=="PlayerGroupAll" || group.arguments.length) return false;
        if(call(action)==="DialogControlSelectItem")
            return tag(arg)==="NumericLiteral" && text(arg)===value;
        return call(action)==="DialogControlAddItem" && call(arg)==="StringExternal" &&
            arg.arguments.length===1 && tag(arg.arguments[0])==="StringLiteral" && text(arg.arguments[0])===value;
    }
    for(let i=1;i<statements.length;i++) {
        const claim=expr(statements[i]);
        if(binary(claim)!=="=" || call(claim.right)!=="DialogControlLastCreated" ||
           claim.right.arguments.length) continue;
        const rows=claims.get(text(claim.left));
        if(!rows || i<rows.length || !rows.every((v,j)=>matches(statements[i-rows.length+j],v))) continue;
        for(let j=i-rows.length;j<i;j++) omit.add(statements[j]);
    }
    return statements.filter(stmt=>!omit.has(stmt));
}

// A scrolling label is published in a straight-line block proven by
// scroll_targets.js. Establish lifetime independently of the position loop.
// Only a single blocking call from a startup callback can own this family.
function umsStartupScroll(proofs,ctx) {
    const {tag,text,call,binary,expr,refs,init,recipes,activations,scalar,collisions,
           shadow,children,implicit,functions,ownerNames,references,destroys}=ctx;
    const plans={};
    const direct=(n,name,k)=>call(n)===name && n.arguments.length===k &&
        !shadow.has(name) && !collisions.has(name);
    const decl=(n,type)=>tag(n.parent)==="VariableDeclaration" && n.parent.name===n &&
        tag(n.parent.parent)==="SourceFile" && text(n.parent.type)===type;
    function trigger(fn,start) {
        if(activations.get(fn)!==1 || functions.filter(f=>text(f.name)===fn).length!==1 ||
           (references.get(fn)||[]).some(n=>tag(n.parent)!=="FunctionDeclaration")) return;
        for(const name of ownerNames) {
            if(collisions.has(name)) continue;
            const uses=references.get(name)||[];
            if(uses.length!==3 || uses.filter(n=>decl(n,"trigger")&&!n.parent.initializer).length!==1) continue;
            const publication=uses.find(n=>binary(n.parent)==="=" && n.parent.left===n &&
                direct(n.parent.right,"TriggerCreate",1) && text(n.parent.right.arguments[0])==='"'+fn+'"');
            if(!publication) continue;
            const site=uses.find(n=>direct(n.parent,start?"TriggerAddEventMapInit":"TriggerExecute",start?1:3)
                && n.parent.arguments[0]===n)?.parent;
            if(!site || expr(site.parent)!==site || tag(site.parent.parent.parent)!=="FunctionDeclaration") continue;
            if(start || site.arguments.slice(1).every(n=>tag(n)==="TrueKeyword"))
                return [name,text(site.parent.parent.parent.name)];
        }
    }
    for(const [child,[parent,callback,local]] of Object.entries(proofs)) {
        const fn=functions.find(f=>text(f.name)===callback);
        if(!fn || !recipes.has(parent) || children.get(child)?.[0]!==parent ||
           !scalar.has(child) || !scalar.has(parent) || collisions.has(parent) || collisions.has(child)) continue;
        const worker=trigger(callback,false);
        const root=worker && trigger(worker[1],true);
        if(!root) continue;
        const uses=refs.get(child)||[];
        const assigned=(n,getter)=>binary(n.parent)==="=" && n.parent.left===n &&
            n.parent.parent.parent===fn.body && direct(n.parent.right,getter,0);
        const capture=uses.find(n=>assigned(n,"DialogControlLastCreated"));
        const alias=uses.find(n=>binary(n.parent)==="=" && n.parent.right===n &&
            text(n.parent.left)===local && n.parent.parent.parent===fn.body);
        if(!capture || !alias || uses.length!==3 || alias.pos<capture.end ||
           !uses.some(n=>decl(n,"int") && text(n.parent.initializer)==="c_invalidDialogControlId")) continue;
        if([...implicit].some(n=>n.pos>=alias.pos && n.end<=fn.body.end)) continue;
        // A direct destroy or untracked use of this handle would invalidate
        // the pair. Other callbacks may still release their own local windows.
        if(destroys.some(n=>{
            if(!direct(n,"DialogDestroy",1)) return true;
            let block=n.parent;
            while(block && tag(block)!=="FunctionDeclaration") block=block.parent;
            let root=n.arguments[0];
            while(["ElementAccessExpression","PropertyAccessExpression"].includes(tag(root))) root=root.expression;
            return !block || block===fn || tag(root)!=="Identifier" ||
                !block.body.statements.some(x=>tag(x)==="VariableDeclaration" && text(x.name)===text(root));
        })) continue;
        let declarations=0,clears=0,claims=0,hides=0;
        const closed=(refs.get(parent)||[]).every(n=>{
            const p=n.parent;
            if(decl(n,"int") && !p.initializer) return ++declarations===1;
            if(assigned(n,"DialogLastCreated")) return ++claims===1 && n.pos<capture.pos;
            if(binary(p)==="=" && p.left===n && text(p.right)==="c_invalidDialogId" &&
               p.parent.parent===init.body) return ++clears===1;
            if(p.arguments?.[0]!==n) return false;
            if(call(p)==="UMSL47_HideDialog" && p.arguments.length===1) {hides++;return true;}
            return direct(p,"DialogSetVisible",3);
        });
        if(closed && declarations && clears && claims && hides)
            plans[parent]=[worker[1],root[0],[child],worker[0],callback];
    }
    return plans;
}

// A helper's stack has gone away at restore time. Bind integer parameters
// only if every reference is a direct call with the same literal arguments.
// This proof supplies inputs to the normal constructor projection. It never
// runs the caller or any surrounding gameplay actions.
function umsWindowInputs(fn,ctx) {
    const {tag,text,expr,call,binary,references,external,collisions,shadow,activations}=ctx;
    const name=text(fn.name), params=fn.parameters;
    if(!params.length || text(fn.type)!=="void" || external.has(name) ||
       collisions.has(name) || activations.has(name)) return;
    const statements=fn.body.statements;
    if(call(expr(statements[0]))!=="DialogCreate" || statements.length<2 ||
       statements.slice(1).some(s=>!expr(s) || call(expr(s))==="DialogCreate")) return;
    const names=params.map(p=>text(p.name));
    if(new Set(names).size!==names.length || params.some(p=>text(p.type)!=="int")) return;
    // A write or reference escape invalidates even a constant call site.
    const uses=new Set(names);
    let used=false;
    for(const stmt of statements) {
        const op=expr(stmt);
        if(binary(op)==="=" && tag(op.left)==="Identifier" && uses.has(text(op.left))) return;
        const stack=[stmt];
        while(stack.length) {
            const n=stack.pop();
            if(tag(n)==="Identifier" && uses.has(text(n))) {
                used=true;
                let p=n.parent;
                while(tag(p)==="ParenthesizedExpression" ||
                      (tag(p)==="BinaryExpression" && ["+","-","*"].includes(binary(p)))) p=p.parent;
                if(!["DialogCreate","DialogControlSetSize","DialogControlSetPosition"].includes(call(p)) ||
                   shadow.has(call(p)) || external.has(call(p))) return;
            }
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
    }
    if(!used) return;
    let values, definitions=0;
    for(const ref of references.get(name)||[]) {
        const p=ref.parent;
        if(tag(p)==="FunctionDeclaration" && p.name===ref) {
            if(p.body) definitions++;
            if(text(p.type)!=="void" || p.parameters.length!==params.length ||
               p.parameters.some(a=>text(a.type)!=="int")) return;
            continue;
        }
        if(call(p)!==name || p.expression!==ref || p.arguments.length!==params.length ||
           expr(p.parent)!==p) return;
        // Replaying the helper alone would strand relative anchors created
        // in its caller. Preserve the existing live owner path in that case.
        if(ctx.cursorEnds.get(ctx.enclosingFunction(p))>p.end) return;
        const args=p.arguments.map(text);
        if(args.some(v=>!(/^-?(?:0|[1-9][0-9]{0,5})$/.test(v) ||
            (/^c_anchor[A-Za-z]+$/.test(v) && !shadow.has(v) && !external.has(v) &&
             !collisions.has(v) && !ctx.globals.has(v))))) return;
        if(values && args.some((v,i)=>v!==values[i])) return;
        values=args;
    }
    if(values && definitions===1) return names.map((id,i)=>[id,values[i]]);
}
