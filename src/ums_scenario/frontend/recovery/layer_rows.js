// A row is atomic only if every image is published, in source order,
// before the first suspension. The projection never runs the map callback.
function umsLayerRow(stmts,i,ctx,ints,native,bounds) {
    const {tag,text,expr,call,binary,last,stable,locals,available,collisions}=ctx;
    const loop=stmts[i], [axis,low,high]=bounds;
    const ident=n=>tag(n)==="Identifier"?text(n):"";
    function field(n) {
        if(tag(n)==="Identifier") return !locals.has(text(n))?text(n):"";
        if(tag(n)!=="PropertyAccessExpression") return "";
        const base=field(n.expression);
        return base?base+"."+text(n.name):"";
    }
    const literal=n=>tag(n)==="NumericLiteral" && /^(0|[1-9][0-9]{0,5})$/.test(text(n))?Number(text(n)):null;
    const cursor=n=>last(n,"DialogControlLastCreated") && !collisions.has("DialogControlLastCreated");
    const parent=n=>last(n,"DialogLastCreated") && !collisions.has("DialogLastCreated");
    // A literal table between publication and the loop is constructor
    // input. Freeze the complete table here, never read it from a later game.
    const tables=new Map();
    let end=i-1;
    while(end>=5) {
        const a=expr(stmts[end-1]);
        if(binary(a)!=="=" || tag(a.left)!=="ElementAccessExpression" ||
           tag(a.right)!=="StringLiteral") break;
        const key=field(a.left.expression), index=literal(a.left.argumentExpression);
        if(!key || index===null || index<low || index>=high) return;
        if(!tables.has(key)) tables.set(key,new Map());
        if(tables.get(key).has(index)) return;
        tables.get(key).set(index,text(a.right));
        end--;
    }
    const [create,bind,background,show]=stmts.slice(end-4,end).map(expr);
    const host=a=>parent(a) || field(a)===field(bind?.left) && !!field(a);
    if(!native(create,"DialogCreate") || !create.arguments.every(stable) ||
       binary(bind)!=="=" || !parent(bind.right) || !field(bind.left) ||
       !native(background,"DialogSetImageVisible") || !host(background.arguments[0]) ||
       !stable(background.arguments[1]) || !native(show,"DialogSetVisible") ||
       !host(show.arguments[0]) || !show.arguments.slice(1).every(stable)) return;
    const owner=field(bind.left);
    const rows=[], steps=new Map(), offsets=new Set();
    let pending=null;
    for(const stmt of loop.statement.statements) {
        const node=expr(stmt);
        if(binary(node)==="+=") {
            const key=ident(node.left), delta=literal(node.right);
            if(!offsets.has(key) || steps.has(key) || delta===null) return;
            steps.set(key,delta);
            continue;
        }
        if(steps.size) return;
        const kind=["Image","Button","Label"].find(k=>native(node,"libNtve_gf_CreateDialogItem"+k));
        if(kind) {
            if((pending && !pending.name) || !host(node.arguments[0])) return;
            const args=[];
            for(const [j,arg] of node.arguments.entries()) {
                if(j===0) continue;
                if(stable(arg)) args.push(text(arg));
                else {
                    if(j===7 && kind==="Image" && tag(arg)==="ElementAccessExpression" &&
                       ident(arg.argumentExpression)===axis) {
                        const table=tables.get(field(arg.expression));
                        if(!table || table.size!==high-low) return;
                        args.push({values:Array.from({length:high-low},(_,i)=>table.get(i+low))});
                        continue;
                    }
                    const coord=umsLoopCoordinate(arg,loop,bounds,stmts,locals,ctx.constants,ctx,"i0");
                    if((j===4 || j===5) && coord!==null) {
                        args.push(coord);
                        continue;
                    }
                    const name=ident(arg);
                    if((j!==4 && j!==5) || !name || name===axis || !ints.get(name)) return;
                    args.push({offset:name});
                    offsets.add(name);
                }
            }
            pending={args,kind};
            rows.push(pending);
            continue;
        }
        if(!pending) return;
        if(binary(node)==="=" && cursor(node.right)) {
            let at=node.left;
            if(pending.name || tag(at)!=="ElementAccessExpression") return;
            let col=null;
            if(tag(at.expression)==="ElementAccessExpression") {
                col=literal(at.argumentExpression);
                if(col===null || col>=512) return;
                at=at.expression;
            }
            if(ident(at.argumentExpression)!==axis || !field(at.expression)) return;
            pending.name=field(at.expression);
            pending.column=col;
            continue;
        }
        const op=call(node);
        if(!["DialogControlFadeTransparency","libNtve_gf_SetDialogItemDesaturated",
            "libNtve_gf_SetDialogItemDesaturationColor","libNtve_gf_SetDialogItemImage",
            "libNtve_gf_SetDialogItemImageType"].includes(op) || !native(node,op) ||
            !node.arguments.slice(1).every(stable)) return;
        const ref=node.arguments[0];
        if(!cursor(ref) && !(pending.name && pending.column===null && tag(ref)==="ElementAccessExpression" &&
           field(ref.expression)===pending.name && ident(ref.argumentExpression)===axis)) return;
    }
    if(!rows.length || !pending.name || steps.size!==offsets.size || rows.length*(high-low)>512) return;
    // The accumulator's only earlier use must be its dominating literal
    // assignment. In particular a helper taking a reference invalidates it.
    const start=new Map();
    for(const stmt of stmts.slice(0,end-4)) {
        const a=expr(stmt);
        if(binary(a)==="=" && offsets.has(ident(a.left))) {
            const key=ident(a.left), value=literal(a.right);
            if(value===null || start.has(key)) return;
            start.set(key,value);
            continue;
        }
        let unsafe=false;
        function visit(n) {
            if(offsets.has(ident(n)) && n.parent!==ints.get(ident(n))) unsafe=true;
            sdk_utils.forEachChild(n,c=>{visit(c);});
        }
        visit(stmt);
        if(unsafe) return;
    }
    if(start.size!==steps.size) return;
    for(const row of rows)
        row.args=row.args.map(v=>typeof v==="string" || v.values?v:
            "("+start.get(v.offset)+" + (i0 - "+low+") * "+steps.get(v.offset)+")");
    // All visibility, colour and fade setters come from the snapshot.
    return [owner,text(stmts[end-4])+" "+text(stmts[end-3]),low,high,rows];
}
