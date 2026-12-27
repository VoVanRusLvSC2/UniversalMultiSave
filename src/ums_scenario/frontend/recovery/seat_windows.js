// A complete player loop iteration publishes one window and its children.
// Never infer occupancy from the current roster. A bank from another session
// can have a different set of occupied cells.
function umsSeatWindow(loop,seat,chain,output,{tag,spell,call,sdkUI,defs,hiddenCalls,stockType,localNames,preset},elapsed=false) {
    const body=(loop.statement || loop.body).statements.slice(2);
    // Each new window replaces the implicit dialog cursor. The final
    // family can be independent of earlier, more complex page controls.
    // Reject any unproven prefix that could re-enter or split the loop.
    let start=0;
    for(let i=1;i<body.length;i++) if(preset.api(body[i].expression,"DialogCreate")) start=i;
    const statements=body.slice(start);
    const make=statements[0]?.expression;
    if(!preset.api(make,"DialogCreate") || !make.arguments.every(preset.literal)) return;
    const next=loop.parent.statements[loop.parent.statements.indexOf(loop)+1];
    if(next && !(tag(next)==="ReturnStatement" && tag(next.expression)==="TrueKeyword") &&
       !(tag(next)==="ExpressionStatement" && preset.api(next.expression,"DialogCreate") &&
         next.expression.arguments.every(preset.literal))) return;
    const arg=n=>umsEveryNode(n,x=>{
        if(tag(x)!=="CallExpression") return true;
        const id=call(x);
        return (umsControlArguments.get(id)===x.arguments.length ||
                (id==="PlayerGroupSingle" && x.arguments.length===1 && spell(x.arguments[0])===seat) ||
                (id==="PlayerGroupAll" && !x.arguments.length)) && !defs.has(id) && !hiddenCalls.has(id);
    });
    // A second dialog resets only the window cursor. Require a fresh
    // control constructor before any subsequent consumer of the child cursor.
    if(next && tag(next)==="ExpressionStatement") {
        const tail=loop.parent.statements.slice(loop.parent.statements.indexOf(next)+1);
        let fresh=false;
        for(const stmt of tail) {
            const e=stmt.expression;
            if(tag(stmt)!=="ExpressionStatement" || !sdkUI(e) ||
               !preset.api(e.arguments[0],"DialogLastCreated") || !e.arguments.slice(1).every(arg)) return;
            if(stockType(e)) { fresh=true; break; }
            if(!["DialogSetVisible","DialogSetImageVisible","DialogSetFullscreen"].includes(call(e))) return;
        }
        if(!fresh) return;
    }
    if(start) {
        for(const stmt of body.slice(0,start)) {
            if(tag(stmt)!=="ExpressionStatement") return;
            const e=stmt.expression;
            if(tag(e)==="BinaryExpression" && spell(e.operatorToken)==="=") {
                if(!preset.api(e.right,"DialogLastCreated") && !preset.api(e.right,"DialogControlLastCreated")) return;
                if(!arg(e.left)) return;
            } else if(!sdkUI(e) || !(stockType(e) || preset.api(e,"DialogCreate") ||
                    ["DialogSetTitle","DialogSetVisible","DialogControlSetEnabled","DialogSetImageVisible"].includes(call(e))) ||
                    !e.arguments.every(arg)) return;
        }
    }
    let parent, published, pending=false;
    const owns=n=>preset.api(n,"DialogLastCreated") ||
        (published && tag(n)==="ElementAccessExpression" && spell(n)===published);
    const children=[], sites=[];
    for(const stmt of statements.slice(1)) {
        if(tag(stmt)!=="ExpressionStatement") return;
        const e=stmt.expression;
        if(tag(e)==="BinaryExpression") {
            if(spell(e.operatorToken)!=="=" || tag(e.left)!=="ElementAccessExpression" ||
               tag(e.left.expression)!=="Identifier" || spell(e.left.argumentExpression)!==seat ||
               localNames.has(spell(e.left.expression))) return;
            const name=spell(e.left.expression)+"[i0]";
            if(!parent && preset.api(e.right,"DialogLastCreated")) {parent=name;published=spell(e.left);}
            else if(pending && preset.api(e.right,"DialogControlLastCreated")) {
                children.push(name);
                pending=false;
            } else return;
            continue;
        }
        if(!sdkUI(e) || !e.arguments.slice(1).every(arg)) return;
        if(stockType(e) || (call(e)==="DialogControlCreate" && spell(e.arguments[1])==="c_triggerControlTypeProgressBar")) {
            if(!parent || pending || !owns(e.arguments[0])) return;
            sites.push(e.expression.pos);
            pending=true;
        } else if(["DialogSetVisible","DialogSetImageVisible","DialogSetFullscreen"].includes(call(e))) {
            if(!owns(e.arguments[0])) return;
        } else if(!(pending || children.length) || !preset.api(e.arguments[0],"DialogControlLastCreated") ||
                  !(/^(DialogControlSet|libNtve_gf_SetDialogItem)/.test(call(e)))) return;
    }
    if(!pending && parent && children.length && new Set(children).size===children.length)
        output.push(elapsed ? [parent,chain,children,sites,"elapsed"] : [parent,chain,children,sites]);
}
