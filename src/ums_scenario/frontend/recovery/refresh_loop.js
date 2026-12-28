// A final seat loop may derive captions and meter values from gameplay data.
// Only the preceding construction belongs in a replay recipe. Inspect both
// branches of the helper and all nested arguments without executing it.
function umsRefreshLoop(functions,external,{tag,text,call,expr,binary}) {
    const helpers=new Map();
    for(const fn of functions) {
        const name=text(fn.name);
        helpers.set(name,helpers.has(name) ? null : fn);
    }
    const writes=new Set(["Text","Tooltip","CurrentValue"].map(s=>"libNtve_gf_SetDialogItem"+s));
    const queries=new Map([["PlayerStatus",1],["PlayerType",1],["PlayerGroupHasPlayer",2],
        ["PlayerGroupSingle",1],["IntToText",1],["StringExternal",1],["StringToText",1]]);
    return function refresh(original,locals) {
        const ret=original.at(-1), loop=original.at(-2);
        if(tag(ret)!=="ReturnStatement" || !["TrueKeyword","FalseKeyword"].includes(tag(ret.expression)) ||
           tag(loop)!=="ForStatement" || tag(loop.statement)!=="Block" ||
           loop.statement.statements.length!==1) return null;
        const invoke=expr(loop.statement.statements[0]), name=call(invoke), fn=helpers.get(name);
        if(!fn || locals.has(name) || external.has(name) || text(fn.type)!=="void" ||
           fn.parameters.length!==1 || text(fn.parameters[0].type)!=="int" ||
           invoke.arguments.length!==1 || tag(invoke.arguments[0])!=="Identifier" ||
           !locals.has(text(invoke.arguments[0]))) return null;
        // The updater must receive the local induction variable. A header
        // that writes another slot could change control ownership.
        const axis=text(invoke.arguments[0]), step=loop.incrementor;
        if(loop.initializer || binary(step)!=="+=" || text(step.left)!==axis ||
           tag(step.right)!=="NumericLiteral" || text(step.right)!=="1" ||
           !["<","<="].includes(binary(loop.condition)) || text(loop.condition.left)!==axis ||
           !["Identifier","NumericLiteral"].includes(tag(loop.condition.right))) return null;
        const names=new Set([text(fn.parameters[0].name)]);
        for(const s of fn.body.statements) if(tag(s)==="VariableDeclaration") names.add(text(s.name));
        const fields=new Set();
        const safe=umsEveryNode(fn.body,n=>{
            if(tag(n)==="PostfixUnaryExpression" ||
               (tag(n)==="PrefixUnaryExpression" && ["++","--"].includes(text(n.operator)))) return false;
            if(tag(n)==="BinaryExpression" && binary(n).endsWith("=") &&
               !["==","!=","<=",">="].includes(binary(n)))
                return tag(n.left)==="Identifier" && names.has(text(n.left));
            if(tag(n)!=="CallExpression") return true;
            const key=call(n);
            if(!key || names.has(key) || helpers.has(key) || external.has(key)) return false;
            if(queries.has(key)) return n.arguments.length===queries.get(key);
            if(!writes.has(key) || n.arguments.length!==3 || tag(n.parent)!=="ExpressionStatement") return false;
            const [target,,group]=n.arguments;
            if(tag(target)!=="Identifier" || names.has(text(target)) ||
               call(group)!=="PlayerGroupSingle" || group.arguments.length!==1 || text(group.arguments[0])!==text(fn.parameters[0].name)) return false;
            fields.add(text(target));
            return true;
        });
        if(!safe || !fields.size || !umsEveryNode(loop,n=>tag(n)!=="CallExpression" || n===invoke)) return null;
        return {loop,fields};
    };
}

// Initializers may fill an entire progress range before the script
// publishes the handle. Treat that sequence as one typed declaration.
// A cursor read inside a value or a group argument cannot qualify.
function umsMeterSetup(list,start,stop,{tag,spell,call,available,value}) {
    const required=new Set(["DialogControlSetPosition","DialogControlSetSize",
        "libNtve_gf_SetDialogItemMinimumValue","libNtve_gf_SetDialogItemMaximumValue",
        "libNtve_gf_SetDialogItemCurrentValue"]);
    const seen=new Set();
    function native(e,id,size) {
        return call(e)===id && available(id) && e.arguments.length===size;
    }
    const make=list[start]?.expression;
    if(!native(make,"DialogControlCreate",2) || !native(make.arguments[0],"DialogLastCreated",0) ||
       spell(make.arguments[1])!=="c_triggerControlTypeProgressBar" ||
       !available("c_triggerControlTypeProgressBar")) return false;
    for(let i=start+1;i<stop;i++) {
        const e=list[i].expression, name=call(e);
        if(tag(list[i])!=="ExpressionStatement" || seen.has(name) ||
           !(required.has(name) || name==="libNtve_gf_SetDialogItemTintColor" ||
             name==="DialogControlSetVisible" && ["TrueKeyword","FalseKeyword"].includes(tag(e.arguments[2]))) ||
           !native(e,name,umsUIArities.get(name)) ||
           !native(e.arguments[0],"DialogControlLastCreated",0)) return false;
        const pg=name.startsWith("libNtve_") ? e.arguments.length-1 : 1;
        if(!native(e.arguments[pg],"PlayerGroupAll",0) ||
           !e.arguments.every((arg,j)=>j===0 || j===pg || value(arg))) return false;
        required.delete(name);
        seen.add(name);
    }
    return !required.size;
}

// The regular builder has already proved a bounded loop with constant
// limits. Accept only visibility writes on that cursor, and only before
// the first child. A second loop may refresh captions after publication,
// but only the original handler can execute that update.
function umsMeterFamily(body,members,refresh,stable,locals,ctx) {
    const {tag,text,call,expr,binary,last,available}=ctx;
    const cursor=n=>last(n,"DialogControlLastCreated");
    const parent=n=>last(n,"DialogLastCreated");
    const settings=new Set(), meters=new Set();
    let active=false, at=0;
    for(let i=0;i<body.length;i++) {
        const stmt=body[i], e=expr(stmt);
        if(tag(stmt)==="ForStatement") {
            if(active || tag(stmt.statement)!=="Block" || stmt.statement.statements.length!==1) return;
            const show=expr(stmt.statement.statements[0]);
            if(call(show)!=="DialogSetVisible" || show.arguments.length!==3 ||
               !parent(show.arguments[0]) || !available("DialogSetVisible") || !stable(show.arguments[2])) return;
            const pg=show.arguments[1];
            if(call(pg)!=="PlayerGroupSingle" || !available("PlayerGroupSingle") || pg.arguments.length!==1 ||
               tag(pg.arguments[0])!=="Identifier" || !locals.has(text(pg.arguments[0]))) return;
            settings.add(stmt);
            continue;
        }
        if(!e) return;
        if(binary(e)==="=" && tag(e.left)==="Identifier" && locals.has(text(e.left)) &&
           tag(e.right)==="NumericLiteral") {
            settings.add(stmt);
            continue;
        }
        if(!["DialogControlCreate","libNtve_gf_CreateDialogItemLabel"].includes(call(e))) continue;
        active=true;
        const name=members[at++];
        const start=i;
        let found=false;
        for(i++;i<body.length;i++) {
            const setter=expr(body[i]);
            if(binary(setter)==="=") {
                if(text(setter.left)!==name || !cursor(setter.right)) return;
                found=true;
                break;
            }
            if(call(e)!=="DialogControlCreate" &&
               (!["libNtve_gf_SetDialogItemStyle","libNtve_gf_SetDialogItemRenderPriority"].includes(call(setter)) ||
                !available(call(setter)) || setter.arguments.length!==3 || !cursor(setter.arguments[0]) ||
                !setter.arguments.slice(1).every(stable))) return;
            settings.add(body[i]);
        }
        if(!found) return;
        if(call(e)==="DialogControlCreate") {
            if(!umsMeterSetup(body,start,i,{tag,spell:text,call,available,value:stable})) return;
            settings.add(stmt);
            meters.add(name);
        }
    }
    if(!meters.size || at!==members.length || [...refresh.fields].some(id=>!members.includes(id))) return;
    return {meters,settings};
}
