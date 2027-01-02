// Repeated sites can share a repair function, never a runtime generation.
// Consume only complete, contiguous, previously validated registered bodies.
function umsRepeatedWindows({text,tag,expr,call,binary,create,windows,controls,writes,scalar}) {
    const groups=new Map();
    function collect(owner,outputs,block,stable) {
        const count=writes.get(owner);
        if (!(count>1) || !outputs.length || new Set(outputs).size!==outputs.length ||
            ![owner,...outputs].every(id=>scalar.has(id) && writes.get(id)===count)) return;
        const lines=[], members=[];
        let pending="DialogLastCreated", first=0, target=owner;
        for (const stmt of block) {
            const node=expr(stmt);
            if (!node) return;
            if (binary(node)==="=") {
                if (!pending || text(node.left)!==target || call(node.right)!==pending ||
                    node.right.arguments.length) return;
                lines.push(text(node)+";");
                if (target!==owner) members.push([target,lines.slice(first).join("\n")]);
                pending="";
                continue;
            }
            const method=call(node);
            if (!method || umsUIArities.get(method)!==node.arguments.length) return;
            if (lines.length===0) {
                if (method!=="DialogCreate" || !node.arguments.every(stable)) return;
            } else {
                if (pending) return;
                const [id,...args]=node.arguments;
                if (!args.every(stable)) return;
                if (create.has(method)) {
                    if (text(id)!==owner || members.length>=outputs.length) return;
                    target=outputs[members.length];
                    first=lines.length;
                    pending="DialogControlLastCreated";
                } else if (windows.has(method)) {
                    if (text(id)!==owner) return;
                } else if (!controls.has(method) || !outputs.slice(0,members.length).includes(text(id))) return;
            }
            // Never project a player roster that can differ in a new game.
            const stack=[node];
            while (stack.length) {
                const child=stack.pop();
                if (tag(child)==="CallExpression" && child!==node &&
                    !["Color","ColorWithAlpha","StringExternal","StringToText","PlayerGroupAll"].includes(call(child))) return;
                sdk_utils.forEachChild(child,c=>{stack.push(c);});
            }
            lines.push(text(node)+";");
        }
        if (pending || members.length!==outputs.length) return;
        if (!groups.has(owner)) groups.set(owner,new Map());
        groups.get(owner).set(block[0].pos,JSON.stringify([lines.join("\n"),members]));
    }
    function result() {
        const accepted=[];
        for (const [owner,sites] of groups) {
            const values=new Set(sites.values());
            if (sites.size===writes.get(owner) && values.size===1)
                accepted.push([owner,sites.size,...JSON.parse(values.values().next().value)]);
        }
        return accepted;
    }
    // On the main map a trigger can have a different continuation after
    // publishing the same controls. Compare just the contiguous creation
    // sequence. Later setters belong to the per-player state journal.
    function images(block,start,{available,stable,collisions,locals,external}) {
        const action=i=>block[i] && expr(block[i]);
        const binding=(i,getter)=>{
            const a=action(i);
            if (binary(a)!=="=" || tag(a.left)!=="Identifier" || call(a.right)!==getter ||
                a.right.arguments.length || !available(getter)) return;
            const id=text(a.left);
            if (writes.get(id)===2 && scalar.has(id) && !locals.has(id) &&
                !collisions.has(id) && !external.has(id)) return id;
        };
        const owner=binding(start+1,"DialogLastCreated");
        if (!owner) return;
        let i=start+2;
        if (call(action(i))==="DialogSetImageVisible" && available("DialogSetImageVisible")) i++;
        const outputs=[];
        while (call(action(i))==="libNtve_gf_CreateDialogItemImage") {
            const child=binding(i+1,"DialogControlLastCreated");
            if (!child || !available(call(action(i)))) return;
            outputs.push(child);
            i+=2;
        }
        if (outputs.length) collect(owner,outputs,block.slice(start,i),stable);
    }
    function installImages(copies,{ambiguous,refs,recipes,children,shadow,imports}) {
        const getter=(node,name)=>call(node)===name && !node.arguments.length;
        for (const [owner,count,body,members] of copies) {
            if (count!==2 || !ambiguous.has(owner) || members.some(([id])=>children.has(id))) continue;
            const ids=[owner,...members.map(([id])=>id)];
            if (ids.some(id=>!refs.get(id)?.every(n=>{
                const p=n.parent;
                if (tag(p)==="VariableDeclaration") return p.name===n && text(p.type)==="int";
                if (binary(p)==="=" && p.left===n)
                    return id===owner ? getter(p.right,"DialogLastCreated") || text(p.right)==="c_invalidDialogId" :
                        getter(p.right,"DialogControlLastCreated") || text(p.right)==="c_invalidDialogControlId";
                if (p.arguments?.[0]!==n) return false;
                const method=call(p);
                if (imports.has(method) || (shadow.has(method) && method!=="UMSL47_HideDialog")) return false;
                return id===owner ?
                    ["DialogSetImageVisible","DialogSetVisible","UMSL47_HideDialog","libNtve_gf_CreateDialogItemImage"].includes(method) :
                    ["DialogControlFadeTransparency","libNtve_gf_SetDialogItemRotation"].includes(method);
            }))) continue;
            if (refs.get(owner).filter(n=>call(n.parent)==="libNtve_gf_CreateDialogItemImage").length!==count*members.length) continue;
            recipes.set(owner,body);
            for (const [id,code] of members) children.set(id,[owner,code]);
        }
    }
    return {collect,result,images,installImages};
}

// A handler may build several independent panels and destroy one after a
// wait. Require the next raw constructor and binding to cut off LastCreated,
// and prove the retiring panel has no other consumers in this handler.
// This proof is only for repeated.collect, which still checks every site.
function umsRetiredWindowBoundary(owner,fn,block,stop,ctx) {
    const {expr,call,text,tag,binary,available,stable,scalar,refs,position,transient}=ctx;
    if (owner===transient || !scalar.has(owner) || stop+1>=block.length) return false;
    const ctor=expr(block[stop]), bind=expr(block[stop+1]);
    if (position.get(block[stop-1])+2!==position.get(block[stop+1]) ||
        call(ctor)!=="DialogCreate" || ctor.arguments.length!==6 || !ctor.arguments.every(stable) ||
        binary(bind)!=="=" || tag(bind.left)!=="Identifier" || !scalar.has(text(bind.left)) ||
        text(bind.left)===owner || call(bind.right)!=="DialogLastCreated" ||
        bind.right.arguments.length || !available("DialogLastCreated")) return false;
    const next=text(bind.left);
    if (ctx.locals.has(next) || ctx.outputs.includes(next)) return false;
    // Creating a dialog replaces DialogLastCreated only. Its child getter
    // can still refer to the retiring panel until a new control is built.
    let cutoff=fn.body.end;
    for (const statement of block.slice(stop+2)) {
        const action=expr(statement);
        if (ctx.create.has(call(action)) && available(call(action)) &&
            action.arguments.length===umsUIArities.get(call(action)) &&
            text(action.arguments[0])===next && action.arguments.slice(1).every(stable)) {
            cutoff=statement.end;
            break;
        }
    }
    for (const node of ctx.implicit)
        if (node.pos>=block[stop].pos && node.end<=cutoff && call(node)==="DialogControlLastCreated") return false;
    let destroyed=false;
    for (const use of refs.get(owner)||[]) {
        if (use.pos<block[stop].pos || use.end>fn.body.end) continue;
        const parent=use.parent;
        if (call(parent)!=="DialogDestroy" || !available("DialogDestroy") ||
            parent.arguments.length!==1 || parent.arguments[0]!==use || destroyed) return false;
        destroyed=true;
    }
    return destroyed;
}
