// GUI exports signed loops even for an immutable positive increment.
// Prove the entire constructor burst before splitting it by window. Dynamic
// image and text operands are data from the saved journal, never replayed code.
function umsJournalRows(stmts,ctx) {
    const {tag,text,expr,call,binary,last,stable,locals,available,collisions,constants}=ctx;
    const id=n=>tag(n)==="Identifier"?text(n):"";
    const unwrap=n=>tag(n)==="ParenthesizedExpression"?unwrap(n.expression):n;
    const literal=n=>tag(n)==="NumericLiteral" && /^[0-9]{1,3}$/.test(text(n))?Number(text(n)):NaN;
    const native=(n,key)=>call(n)===key && available(key) && !collisions.has(key) &&
        umsUIArities.get(key)===n.arguments.length;
    const ints=new Map(), result=[];
    function value(n) {
        const name=id(n);
        if(!name) return literal(n);
        if(!locals.has(name)) return constants.get(name);
        const decl=ints.get(name);
        if(!decl?.modifiers?.some(t=>tag(t)==="ConstKeyword")) return NaN;
        const ref=id(decl.initializer);
        return ref && !locals.has(ref)?constants.get(ref):literal(decl.initializer);
    }
    function range(loop,init) {
        if(loop.initializer || binary(init)!=="=" || binary(loop.incrementor)!=="+=") return;
        const axis=id(init.left), step=id(loop.incrementor.right);
        if(!ints.get(axis) || id(loop.incrementor.left)!==axis || !step || value(loop.incrementor.right)!==1) return;
        const test=unwrap(loop.condition);
        if(binary(test)!=="||") return;
        function branch(term,sign,op) {
            term=unwrap(term);
            if(binary(term)!=="&&") return;
            const a=unwrap(term.left), b=unwrap(term.right);
            if(binary(a)!==sign || id(a.left)!==step || literal(a.right)!==0 ||
               binary(b)!==op || id(b.left)!==axis) return;
            return value(b.right);
        }
        const low=literal(init.right), end=branch(test.left,">=","<=");
        if(0<=low && low<=end && end<512 && branch(test.right,"<",">=")===end)
            return [axis,low,end+1];
    }
    function project(loop,axis,owner) {
        const rows=[], body=loop.statement.statements;
        let target="";
        const cell=n=>tag(n)==="ElementAccessExpression" && id(n.argumentExpression)===axis &&
            !locals.has(id(n.expression)) && id(n.expression);
        for(let i=0;i<body.length;i++) {
            const e=expr(body[i]), method=call(e);
            if(!method || !native(e,method)) return;
            const a=e.arguments;
            if(["DialogControlFadeTransparency","libNtve_gf_SetDialogItemStyle"].includes(method)) {
                if(!target || cell(a[0])!==target || !a.slice(1).every(stable)) return;
                continue;
            }
            const image=method==="libNtve_gf_CreateDialogItemImage";
            if(!image && method!=="libNtve_gf_CreateDialogItemLabel") return;
            if(i+1===body.length) return;
            const bind=expr(body[++i]);
            if(binary(bind)!=="=" || !last(bind.right,"DialogControlLastCreated") ||
               !(target=cell(bind.left))) return;
            // Another panel owns this cell. Never rebuild it with our dialog.
            const sibling=cell(a[0]);
            if((!sibling && id(a[0])!==owner) || rows.some(r=>r[0]===target)) return;
            const payload=image?7:6;
            if(!a.every((arg,j)=>!j || j===payload || stable(arg))) return;
            const data=call(a[payload])==="StringToText" && available("StringToText") && !collisions.has("StringToText") && a[payload].arguments.length===1 ?
                a[payload].arguments[0]:a[payload];
            if(tag(data)!=="PropertyAccessExpression" || !cell(data.expression)) return;
            if(sibling) continue;
            if(a.some(arg=>text(arg).includes("@"))) return;
            const args=a.map(text);
            args[payload]=image?"@artwork":"@caption";
            rows.push([target,method+"("+args.join(", ")+");"]);
        }
        return rows;
    }
    for(let i=0;i<stmts.length;i++) {
        const loop=stmts[i];
        if(tag(loop)==="VariableDeclaration" && text(loop.type)==="int") {
            const key=text(loop.name);
            ints.set(key,ints.has(key)?null:loop);
        }
        if(i<5 || tag(loop)!=="ForStatement" || tag(loop.statement)!=="Block") continue;
        const [make,bind,background,show,init]=stmts.slice(i-5,i).map(expr);
        if(ctx.layerRows) {
            let span=range(loop,init);
            const test=unwrap(loop.condition), step=loop.incrementor;
            if(!span && !loop.initializer && binary(init)==="=" && ints.get(id(init.left)) &&
               binary(test)==="<=" && id(test.left)===id(init.left) && binary(step)==="+=" &&
               id(step.left)===id(init.left) && literal(step.right)===1) {
                const low=literal(init.right), end=value(test.right);
                if(0<=low && low<=end && end<512) span=[id(init.left),low,end+1];
            }
            if(span) {
                const row=umsLayerRow(stmts,i,ctx,ints,native,span);
                if(row) ctx.layerRows.push(row);
            }
        }
        if(!native(make,"DialogCreate") || !make.arguments.every(stable) ||
           binary(bind)!=="=" || !last(bind.right,"DialogLastCreated")) continue;
        const owner=id(bind.left);
        if(!owner || locals.has(owner) || !native(background,"DialogSetImageVisible") ||
           id(background.arguments[0])!==owner || !stable(background.arguments[1]) ||
           !native(show,"DialogSetVisible") || !last(show.arguments[0],"DialogLastCreated") ||
           !show.arguments.slice(1).every(stable)) continue;
        const bounds=range(loop,init);
        if(!bounds) continue;
        const rows=project(loop,bounds[0],owner);
        if(rows?.length) result.push([owner,stmts.slice(i-5,i-1).map(text).join(" "),bounds[1],bounds[2],rows]);
    }
    return result;
}
