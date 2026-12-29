// A managed row owns the whole template subtree. Rebuilding the subtree
// restores inherited defaults that the engine cannot read back. A surviving
// parent alone cannot justify retiring or reordering arbitrary controls.
function umsPanelRows(file,create,assignment,ctx) {
    const {tag,spell,call,path,defs,hiddenCalls,sdkUI,shadowedConstants,accepted,localNames}=ctx;
    const body=create.parent.parent, loop=body.parent, statements=body.statements;
    if(tag(loop)!=="WhileStatement" || tag(loop.parent)!=="Block" ||
       tag(loop.parent.parent)!=="FunctionDeclaration" || tag(loop.expression)!=="TrueKeyword") return;
    const handler=loop.parent.parent, outer=loop.parent.statements, at=outer.indexOf(loop);
    const axis=spell(assignment.left.argumentExpression), panel=path(assignment.left);
    const native=(node,id)=>call(node)===id && !defs.has(id) && !hiddenCalls.has(id) &&
        (umsControlArguments.get(id)===node.arguments.length || umsFlowCalls.get(id)===node.arguments.length);
    const expr=stmt=>tag(stmt)==="ExpressionStatement" ? stmt.expression : null;
    const set=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=";
    const group=expr(outer[at-2]), first=expr(outer[at-1]), step=expr(statements[0]), stop=statements[1];
    if(!set(group) || tag(group.left)!=="Identifier" || !native(group.right,"PlayerGroupActive") ||
       !set(first) || spell(first.left)!==axis || spell(first.right)!=="-1" ||
       !set(step) || spell(step.left)!==axis || !native(step.right,"PlayerGroupNextPlayer") ||
       spell(step.right.arguments[0])!==spell(group.left) || spell(step.right.arguments[1])!==axis ||
       tag(stop)!=="IfStatement" || stop.elseStatement || stop.thenStatement.statements?.length!==1 ||
       tag(stop.thenStatement.statements[0])!=="BreakStatement" || statements[2]!==create.parent) return;
    let test=stop.expression;
    while(tag(test)==="ParenthesizedExpression") test=test.expression;
    if(tag(test)!=="BinaryExpression" || spell(test.operatorToken)!=="<" ||
       spell(test.left)!==axis || spell(test.right)!=="0") return;
    const locals=new Map(handler.body.statements.filter(s=>tag(s)==="VariableDeclaration").map(d=>[spell(d.name),spell(d.type)]));
    if(locals.get(axis)!=="int" || locals.get(spell(group.left))!=="playergroup") return;

    // A group subtraction helper must act on a copy. Accept its implementation,
    // never its map-specific name, and reject any additional effect.
    function subset(node) {
        const name=call(node), f=defs.get(name), list=f?.body?.statements;
        if(!list || hiddenCalls.has(name) || list.length!==4 || f.parameters.length!==2 ||
           node.arguments.length!==2 || !native(node.arguments[0],"PlayerGroupAll") ||
           spell(node.arguments[1])!==axis || spell(f.type)!=="playergroup") return false;
        const [copy,player]=f.parameters;
        const d=list[0], init=expr(list[1]), remove=expr(list[2]);
        return tag(d)==="VariableDeclaration" && !d.initializer && spell(d.type)==="playergroup" &&
            spell(copy.type)==="playergroup" && spell(player.type)==="int" &&
            set(init) && spell(init.left)===spell(d.name) && native(init.right,"PlayerGroupCopy") &&
            spell(init.right.arguments[0])===spell(copy.name) && native(remove,"PlayerGroupRemove") &&
            spell(remove.arguments[0])===spell(d.name) && spell(remove.arguments[1])===spell(player.name) &&
            tag(list[3])==="ReturnStatement" && spell(list[3].expression)===spell(d.name);
    }
    const last=n=>call(n)==="DialogControlLastCreated" && sdkUI(n);
    const value=n=>umsEveryNode(n,x=>{
        switch(tag(x)) {
            case "CallExpression": return native(x,call(x)) && umsControlArguments.has(call(x)) || subset(x);
            case "Identifier": return !shadowedConstants.has(spell(x));
            case "BinaryExpression": return ["+","-","*"].includes(spell(x.operatorToken));
            case "PrefixUnaryExpression": return tag(x.operand)==="NumericLiteral" && /^[-+]\d/.test(spell(x));
            case "PostfixUnaryExpression": return false;
            default: return true;
        }
    });
    const cells=new Map(), types=new Map(), uses=new Set(), rows=[];
    let current=null, kind="", anchor="", closed=false;
    const parent=spell(assignment.left);
    for(const stmt of statements.slice(2)) {
        const e=expr(stmt);
        if(!e) return;
        // Raw and XML children share the row proof. Their constructors are
        // still recorded separately by panelSite and replayed without substitution.
        const raw=call(e)==="DialogControlCreateInPanel";
        const allocate=e===create || raw || call(e)==="DialogControlCreateInPanelFromTemplate";
        if(!current && !allocate) {
            if(tag(e)!=="BinaryExpression" || !["+=","="].includes(spell(e.operatorToken)) || !value(e.right) ||
               !value(e.left) || [axis,spell(group.left)].includes(spell(e.left))) return;
            closed=true;
            continue;
        }
        if(allocate) {
            if(closed || current || !sdkUI(e)) return;
            const [owner,type,template]=e.arguments;
            kind=spell(type).replace("c_triggerControlType","");
            if(e!==create) {
                if(spell(owner)!==parent && !(rows.length===1 && last(owner))) return;
                if(!["Label","Image"].includes(kind) || spell(type)!=="c_triggerControlType"+kind ||
                   shadowedConstants.has(spell(type)) ||
                   (!raw && spell(template)!=='"TriggerDialogFrame/TriggerControl'+kind+'Template"')) return;
                uses.add(owner);
            }
            anchor="";
            current=new Set();
            continue;
        }
        if(set(e) && last(e.right)) {
            const field=path(e.left), address=spell(e.left);
            let name=e.left, column=-1;
            if(tag(name)!=="ElementAccessExpression") return;
            if(tag(name.expression)==="ElementAccessExpression") {
                if(!/^(0|[1-9]\d{0,3})$/.test(spell(name.argumentExpression))) return;
                column=Number(spell(name.argumentExpression)); name=name.expression;
            }
            if(tag(name.expression)!=="Identifier" || localNames.has(spell(name.expression)) ||
               spell(name.argumentExpression)!==axis || cells.has(address) ||
               (types.has(field) && types.get(field)!==kind) || (kind==="Panel" && e!==assignment) ||
               !current.has("DialogControlSetSize") || !current.has(anchor?"DialogControlSetPositionRelative":"DialogControlSetPosition") ||
               (kind==="Label" && !current.has("libNtve_gf_SetDialogItemText")) ||
               (kind==="Image" && !current.has("libNtve_gf_SetDialogItemImage"))) return;
            cells.set(address,rows.length);
            types.set(field,kind);
            uses.add(e.left);
            rows.push([field,column,kind,anchor?cells.get(anchor):-1,[...current].sort()]);
            current=null;
            continue;
        }
        const id=call(e);
        if(!sdkUI(e) || !last(e.arguments[0]) || !e.arguments.slice(1).every(value)) return;
        if(id==="DialogControlSetPositionRelative") {
            const other=e.arguments[3];
            if(kind==="Panel" || !cells.has(spell(other)) || cells.get(spell(other))===0 ||
               current.has("DialogControlSetPosition")) return;
            uses.add(other); anchor=spell(other);
        } else if(!["DialogControlSetPosition","DialogControlSetSize","DialogControlSetVisible",
                  "DialogControlSetEnabled","DialogControlFadeTransparency"].includes(id) &&
                !(kind==="Label" && ["libNtve_gf_SetDialogItemStyle","libNtve_gf_SetDialogItemText"].includes(id)) &&
                !(kind==="Image" && ["libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemImageType",
                  "libNtve_gf_SetDialogItemColor"].includes(id))) return;
        if((current.has(id) && id!=="DialogControlFadeTransparency") ||
           (id==="DialogControlSetPosition" && anchor)) return;
        if(!["DialogControlSetVisible","DialogControlSetEnabled","DialogControlFadeTransparency"].includes(id) &&
           !native(e.arguments[id.startsWith("lib")?2:1],"PlayerGroupAll")) return;
        current.add(id);
    }
    if(current || rows.length<2 || rows[0][0]!==panel) return;
    // Do not infer independence from the absence of an event on one cell.
    // Reject copies, indirect writes and unknown uses anywhere in this source.
    const fields=new Set([...types.keys()].map(s=>s.split("[")[0]));
    const all=umsEveryNode(file,n=>{
        if(tag(n)!=="Identifier" || !fields.has(spell(n))) return true;
        let target=n, p=n.parent;
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file && !p.initializer) return true;
        while(tag(p)==="ElementAccessExpression" && p.expression===target) {
            target=p; p=p.parent;
        }
        const field=path(target), kind=types.get(field);
        if(!kind) return false;
        if(uses.has(target)) return true;
        if(set(p) && p.left===target && tag(p.right)==="Identifier" && spell(p.right)==="c_invalidDialogControlId") {
            let f=p;
            while(f && tag(f)!=="FunctionDeclaration") f=f.parent;
            return f===defs.get(umsStartupSymbols(file,tag,spell).globals);
        }
        if(accepted.has(target)) return true;
        if(tag(p)!=="CallExpression" || p.arguments[0]!==target) return false;
        const id=call(p);
        if(id==="libNtve_gf_DialogItemImage" && kind==="Image" && p.arguments.length===2 &&
           !hiddenCalls.has(id) && !defs.has(id) && umsUIReads.has(id)) return true;
        if(!sdkUI(p)) return false;
        return ["DialogControlSetVisible","DialogControlSetEnabled"].includes(id) ||
            (kind==="Panel" && id==="DialogControlSetPosition") ||
            (kind==="Label" && id==="libNtve_gf_SetDialogItemText") ||
            (kind==="Image" && ["libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemTooltip"].includes(id));
    });
    if(all) return rows;
}
