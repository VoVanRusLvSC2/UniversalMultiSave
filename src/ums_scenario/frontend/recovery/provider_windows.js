// An installed provider is immutable. Prove an isolated publication and the
// exact map call after which it is safe to observe the new window's identity.
function umsProviderWindows(source, requested, map) {
    if(!source.startsWith(map+"\n")) return "[]";
    const file=umsAnalysisFile("providers.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const kind=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>kind(n)==="CallExpression" ? text(n.expression) : "";
    const owner=n=>{while(n && kind(n)!=="FunctionDeclaration") n=n.parent; return n;};
    const direct=n=>kind(n?.parent)==="ExpressionStatement" && n.parent.expression===n;
    const ids=new Map(), defs=new Map(), duplicates=new Set(), calls=[], literals=new Set();
    function visit(node) {
        if(kind(node)==="Identifier") {
            const id=text(node);
            if(!ids.has(id)) ids.set(id,[]);
            ids.get(id).push(node);
        }
        if(kind(node)==="StringLiteral") literals.add(text(node).slice(1,-1));
        if(kind(node)==="FunctionDeclaration" && node.body) {
            const name=text(node.name);
            if(defs.has(name)) duplicates.add(name);
            defs.set(name,node);
        }
        if(kind(node)==="CallExpression") calls.push(node);
        sdk_utils.forEachChild(node,visit);
    }
    visit(file);
    const reset=calls.filter(n=>call(n)==="DialogDestroyAll");
    if(reset.length!==1 || reset[0].end>map.length || !direct(reset[0])) return "[]";
    const frame=owner(reset[0]);
    if(!frame || reset[0].parent.parent!==frame.body) return "[]";
    // Recreating a dialog changes the engine's "last created" slot. A
    // consumer must establish its own value before observing that slot.
    for (const use of calls) {
        if(call(use)!=="DialogLastCreated") continue;
        const fn=owner(use);
        if(!fn || !fn.body.statements.some(s=>s.end<=use.pos && call(s.expression)==="DialogCreate")) return "[]";
    }
    for(const n of ["DialogCreate","DialogLastCreated","DialogSetImage","DialogSetVisible","DialogDestroyAll"])
        if(defs.has(n)) return "[]";
    function oneCaller(fn) {
        const name=text(fn.name);
        if(duplicates.has(name) || literals.has(name)) return null;
        let found=null;
        for(const ref of ids.get(name)||[]) {
            const p=ref.parent;
            if(kind(p)==="FunctionDeclaration" && p.name===ref) continue;
            if(call(p)!==name || p.expression!==ref || !direct(p) || p.arguments.length!==0 || found) return null;
            found=p;
        }
        return found;
    }
    function chain(fn) {
        const seen=new Set();
        while(fn && !seen.has(fn)) {
            seen.add(fn);
            const c=oneCaller(fn);
            if(!c) return null;
            if(c.end<=map.length) {
                if(owner(c)!==frame || c.parent.parent!==frame.body || c.pos<=reset[0].pos) return null;
                return call(c);
            }
            fn=owner(c);
            // Reject conditional dispatch and premature returns.
            if(!fn || c.parent.parent!==fn.body || fn.body.statements.slice(0,fn.body.statements.indexOf(c.parent))
                .some(s=>kind(s)!=="VariableDeclaration")) return null;
        }
        return null;
    }
    // Windows in one publication share their birth order until DestroyAll.
    // Equal priorities alone cannot prove that order after a cold restore.
    // Classify every constructor, including anonymous dialogs and helpers in
    // other providers. A different callback or dynamic target keeps Partial.
    function order(entry) {
        const publish=oneCaller(defs.get(entry));
        const groups=[0,0,0]; // same invocation, earlier, uncertain
        if(!publish) return [[0,0,1],[]];
        const guards=[];
        function position(n) {
            const seen=new Set();
            let fn=owner(n);
            while(fn && !seen.has(fn)) {
                if(!direct(n) || n.parent.parent!==fn.body) return 2;
                if(text(fn.name)===entry) return 0;
                if(fn===frame) return n.pos>reset[0].end && n.end<publish.pos ? 1 : 2;
                seen.add(fn);
                n=oneCaller(fn);
                if(!n) return 2;
                fn=owner(n);
            }
            return 2;
        }
        for(const ref of ids.get("DialogCreate")||[]) {
            const n=ref.parent;
            if(call(n)!=="DialogCreate" || n.expression!==ref) groups[2]++;
            else {
                const rank=position(n);
                groups[rank]++;
                if(rank===2) {
                    // A direct call in another event can mark the epoch
                    // ambiguous without probing an already-destroyed peer.
                    const fn=owner(n);
                    if(!fn || fn.pos<=map.length) continue;
                    const c=oneCaller(fn);
                    if(c && c.end<=map.length && call(c)!==entry) guards.push(call(c));
                }
            }
        }
        for(const [name,refs] of ids) {
            if(/^DialogCreate/.test(name) && name!=="DialogCreate" ||
               /^Dialog(SetRenderPriority|SetChannel|SetRelative|SetPositionRelative|SetOffscreen)/.test(name)) {
                groups[2]+=refs.length;
            }
        }
        return [groups,groups[2]===guards.length ? [...new Set(guards)].sort() : []];
    }

    // A provider can publish a control without exporting its parent dialog.
    // Accept only an isolated, single-label panel from this exact publisher.
    function caption(field, fn) {
        const [root, member]=field.split(".");
        if(!member || field.split(".").length!==2) return null;
        let init=false, published=null, writes=0;
        const anchors=new Set();
        for(const ref of ids.get(root)||[]) {
            const a=ref.parent;
            if(kind(a)==="VariableDeclaration" && a.name===ref && a.parent===file && !a.initializer) continue;
            if(kind(a)!=="PropertyAccessExpression" || a.expression!==ref) return null;
            if(text(a.name)!==member) continue;
            const u=a.parent, op=call(u);
            if(op && u.arguments[0]===a) {
                if(op==="DialogControlGetDialog" && u.arguments.length===1 &&
                    call(u.parent)==="DialogSetVisible" && u.parent.arguments[0]===u && direct(u.parent)) continue;
                if(!direct(u)) return null;
                if(op==="DialogControlSetVisible" && u.arguments.length===3) continue;
                if(op==="DialogControlSetPosition" && u.arguments.length===5 &&
                    /^c_anchor[A-Za-z]+$/.test(text(u.arguments[2]))) { anchors.add(text(u.arguments[2])); continue; }
                if(op==="libNtve_gf_SetDialogItemText" && u.arguments.length===3) {writes++;continue;}
                return null;
            }
            if(kind(u)!=="BinaryExpression" || u.left!==a || text(u.operatorToken)!=="=" ||
                !direct(u) || u.pos<map.length) return null;
            if(text(u.right)==="c_invalidDialogControlId" && !init &&
                text(owner(u)?.name).endsWith("_InitVariables")) {init=true;continue;}
            if(call(u.right)!=="DialogControlLastCreated" || u.right.arguments.length!==0 ||
                published || u.parent.parent!==fn.body) return null;
            published=u.parent;
        }
        if(!init || !published || !writes) return null;
        const steps=fn.body.statements, i=steps.indexOf(published);
        if(i<4 || steps.slice(0,i).some(s=>!["ExpressionStatement","VariableDeclaration"].includes(kind(s)))) return null;
        const [panel,bg,label,style]=steps.slice(i-4,i).map(s=>s.expression);
        const first=(n,name,k,handle)=>call(n)===name && n.arguments.length===k &&
            call(n.arguments[0])===handle && n.arguments[0].arguments.length===0;
        if(call(panel)!=="DialogCreate" || panel.arguments.length!==6 ||
            !first(bg,"DialogSetImageVisible",2,"DialogLastCreated") || text(bg.arguments[1])!=="false" ||
            !first(label,"libNtve_gf_CreateDialogItemLabel",10,"DialogLastCreated") ||
            !first(style,"libNtve_gf_SetDialogItemStyle",3,"DialogControlLastCreated") ||
            call(style.arguments[2])!=="PlayerGroupAll" || style.arguments[2].arguments.length ||
            !/^"[A-Za-z0-9_ -]+"$/.test(text(style.arguments[1]))) return null;
        // Don't capture a sibling through an implicit last-created cursor.
        const next=steps[i+1]?.expression;
        if(call(next)!=="DialogCreate" || next.arguments.some(a=>call(a))) return null;
        const later=calls.filter(c=>owner(c)===fn && c.pos>=next.pos);
        const overwrite=later.find(c=>call(c).startsWith("libNtve_gf_CreateDialogItem") && direct(c));
        if(!overwrite || overwrite.parent.parent!==fn.body) return null;
        // Creating another dialog does not consume the control cursor. A
        // trailing constant border still applies to the preceding label.
        let border="";
        for(const c of later) {
            if(c.pos>=overwrite.end || call(c)!=="DialogControlLastCreated") continue;
            const op=c.parent;
            if(border || !first(op,"libNtve_gf_SetDialogItemBorderImage",3,"DialogControlLastCreated") ||
                !direct(op) || op.parent.parent!==fn.body || call(op.arguments[2])!=="PlayerGroupAll" ||
                op.arguments[2].arguments.length || !/^"[A-Za-z0-9_./\\ -]+"$/.test(text(op.arguments[1]))) return null;
            border=text(op.arguments[1]);
        }
        const geometry=a=>a.slice(0,2).every(v=>/^[1-9]\d*$/.test(v)) && /^c_anchor[A-Za-z]+$/.test(a[2]) &&
            a.slice(3,5).every(v=>/^-?\d+$/.test(v));
        const args=panel.arguments.map(text), child=label.arguments.slice(1).map(text);
        if([...anchors].some(anchor=>anchor!==child[2]) || !geometry(args) || !geometry(child) || !["false","true"].includes(args[5]) ||
            !/^StringExternal\("[A-Za-z0-9_/.-]+"\)$/.test(child[5]) ||
            !/^ColorWithAlpha\(\s*0\s*,\s*0\s*,\s*0\s*,\s*0\s*\)$/.test(child[6]) ||
            child[7]!=="false" || !/^\d+(\.\d+)?$/.test(child[8])) return null;
        return [field,args,child,text(style.arguments[1]),writes,border];
    }
    const requestedFields=JSON.parse(requested);
    function inspect(field) {
        const path=field.split(".");
        if(path.length!==2 || !path.every(s=>/^[A-Za-z_]\w*$/.test(s))) return null;
        let declared=false, init=false, published=null, writes=0;
        for(const ref of ids.get(path[0])||[]) {
            const access=ref.parent;
            if(kind(access)==="VariableDeclaration" && access.name===ref && !access.initializer &&
                access.parent===file && !declared) {declared=true;continue;}
            if(kind(access)!=="PropertyAccessExpression" || access.expression!==ref) return null;
            if(text(access.name)!==path[1]) continue;
            const use=access.parent;
            if(call(use)==="DialogSetVisible" && use.arguments[0]===access && use.arguments.length===3 &&
                direct(use) && ["true","false"].includes(text(use.arguments[2]))) {writes++;continue;}
            if(kind(use)!=="BinaryExpression" || use.left!==access || text(use.operatorToken)!=="=" ||
                !direct(use) || use.pos<map.length) return null;
            if(text(use.right)==="c_invalidDialogId" && !init &&
                text(owner(use)?.name).endsWith("_InitVariables")) {init=true;continue;}
            if(call(use.right)!=="DialogLastCreated" || published || use.right.arguments.length!==0) return null;
            published=use.parent;
        }
        if(!declared || !init || !published || !writes) return null;
        const fn=owner(published);
        if(!fn || published.parent!==fn.body) return null;
        const steps=fn.body.statements, i=steps.indexOf(published);
        if(i<2 || steps.slice(0,i).some(s=>!["ExpressionStatement","VariableDeclaration"].includes(kind(s)))) return null;
        if(calls.some(c=>owner(c)===fn && c.pos<published.pos &&
            (defs.has(call(c)) || ["Wait","TriggerExecute","TriggerExecuteWait"].includes(call(c))))) return null;
        const create=steps[i-2].expression, image=steps[i-1].expression, next=steps[i+1]?.expression;
        if(call(create)!=="DialogCreate" || create.arguments.length!==6 ||
            call(image)!=="DialogSetImage" || image.arguments.length!==2 ||
            call(image.arguments[0])!=="DialogLastCreated" || kind(image.arguments[1])!=="StringLiteral" ||
            (i+1!==steps.length && (call(next)!=="DialogCreate" ||
                next.arguments.some(a=>call(a) || text(a).includes("DialogLastCreated"))))) return null;
        // A terminal publication has no following constructor to consume the
        // implicit last-created slot. Reject any later use without a local
        // create already checked above, including the caller of this helper.
        if(i+1===steps.length && calls.some(n=>call(n)==="DialogLastCreated" &&
            n.pos!==image.arguments[0].pos && n.pos!==published.expression.right.pos)) return null;
        const args=create.arguments.map(text);
        if(!args.slice(0,2).every(v=>/^[1-9]\d*$/.test(v)) || !/^c_anchor[A-Za-z]+$/.test(args[2]) ||
            !args.slice(3,5).every(v=>/^-?\d+$/.test(v)) || !["false","true"].includes(args[5])) return null;
        const entry=chain(fn), texture=text(image.arguments[1]);
        if(!entry || !/^"[A-Za-z0-9_./\\ -]+"$/.test(texture)) return null;
        const labels=requestedFields.map(f=>caption(f,fn)).filter(Boolean);
        return [field,entry,args,texture,...order(entry),labels];
    }
    return JSON.stringify(requestedFields.map(inspect).filter(Boolean));
}
