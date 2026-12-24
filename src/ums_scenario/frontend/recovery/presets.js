// Project a closed window preset into native calls only. A map helper is
// never invoked during recovery, even when it is a wrapper around a wrapper.
function umsWindowConstructors(file, text, tag, call) {
    const declarations=new Map(), ready=new Map();
    const settings=new Set(["DialogSetVisible","DialogSetImageVisible","DialogSetFullscreen",
        "DialogSetSize","DialogSetPosition","DialogSetEnabled","DialogSetRenderPriority"]);
    const hidden=new Set();
    for(const stmt of file.statements) {
        if(tag(stmt)==="VariableDeclaration") hidden.add(text(stmt.name));
        if(tag(stmt)!=="FunctionDeclaration" || !stmt.body) continue;
        const id=text(stmt.name);
        declarations.set(id,declarations.has(id) ? null : stmt);
    }
    const available=name=>!hidden.has(name) && !declarations.has(name);
    function api(x,name) {
        return call(x)===name && available(name) && x.arguments.length===umsUIArities.get(name);
    }
    function literal(a) {
        if (tag(a)==="Identifier") return umsUIConstants.has(text(a)) && available(text(a));
        if (tag(a)==="PrefixUnaryExpression") return text(a.operator)==="-" && tag(a.operand)==="NumericLiteral";
        return ["NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(a));
    }
    const all=a=>call(a)==="PlayerGroupAll" && available("PlayerGroupAll") && !a.arguments.length;
    const setter=x=>settings.has(call(x)) && api(x,call(x)) && api(x.arguments[0],"DialogLastCreated") &&
        x.arguments.slice(1).every(a=>literal(a) || all(a));
    function body(name, depth=0) {
        if(ready.has(name)) return ready.get(name);
        const fn=declarations.get(name);
        if(!fn || depth>=12 || hidden.has(name) || text(fn.type)!=="void" || fn.parameters.length) return null;
        ready.set(name,null);
        const stmts=fn.body.statements;
        if(!stmts.length || !stmts.every(s=>tag(s)==="ExpressionStatement")) return null;
        const first=stmts[0].expression;
        if(!call(first)) return null;
        const out=api(first,"DialogCreate") && first.arguments.every(literal)
            ? [text(first)] : !first.arguments.length && body(call(first),depth+1);
        if(!out || !stmts.slice(1).every(s=>setter(s.expression))) return null;
        const result=out.concat(stmts.slice(1).map(s=>text(s.expression)));
        if(result.length>64) return null;
        ready.set(name,result);
        return result;
    }
    return {get:x=>call(x) && !x.arguments.length && body(call(x)), api, setter, literal, all, available};
}

// A complete, straight-line family is required. The window recipe creates
// just the parent. ChildPrepare restores presence and ownership separately,
// and the existing per-seat layout queue resolves links after all children.
function umsPresetFamily(stmts, start, preset, text, tag, call, literalArgument, unique) {
    const {api,setter,literal,all,available}=preset;
    const action=s=>tag(s)==="ExpressionStatement" ? s.expression : null;
    const builders=new Set(["Image","Label","Button","CheckBox"].map(k=>"libNtve_gf_CreateDialogItem"+k));
    const formatters=new Map([["StringExternal",1],["StringToText",1],["Color",3],["ColorWithAlpha",4]]);
    function safe(a) {
        if(literal(a)) return text(a);
        if(tag(a)==="Identifier") return literalArgument(a);
        const name=call(a);
        if(!formatters.has(name) || !available(name) || a.arguments.length!==formatters.get(name) ||
            !a.arguments.every(literal)) return null;
        return text(a);
    }
    function binding(x,getter) {
        if(tag(x)!=="BinaryExpression" || text(x.operatorToken)!=="=" || !api(x.right,getter)) return "";
        let root=x.left;
        while(tag(root)==="PropertyAccessExpression") root=root.expression;
        return tag(root)==="Identifier" && unique(text(x.left)) ? text(x.left) : "";
    }
    const first=action(stmts[start]);
    const recipe=preset.get(first);
    if(!recipe) return null;
    const window=recipe.slice();
    let i=start+1;
    while(setter(action(stmts[i]))) window.push(text(action(stmts[i++])));
    const assignment=action(stmts[i++]);
    const owner=binding(assignment,"DialogLastCreated");
    if(!owner) return null;
    window.push(text(assignment));
    const members=new Map(), links=[];
    let last="";
    while(i<stmts.length) {
        const stmt=stmts[i++], x=action(stmt), name=call(x);
        if(tag(stmt)==="ReturnStatement" && i===stmts.length &&
            (!stmt.expression || tag(stmt.expression)==="TrueKeyword")) break;
        if(api(x,"DialogControlSetPositionRelative")) {
            const [child,group,anchor,other,side,dx,dy]=x.arguments;
            const target=api(other,"DialogControlLastCreated") ? last : text(other);
            if(!members.has(text(child)) || !members.has(target) || text(child)===target ||
               !all(group) || ![anchor,side,dx,dy].every(literal)) return null;
            links.push([text(child),target]);
            continue;
        }
        if(!builders.has(name) || !api(x,name) ||
           !(api(x.arguments[0],"DialogLastCreated") || text(x.arguments[0])===owner)) return null;
        const args=x.arguments.slice(1).map(safe);
        if(args.includes(null)) return null;
        const child=[name+"("+[owner,...args].join(", ")+")"];
        while(api(action(stmts[i]),"libNtve_gf_SetDialogItemRenderPriority")) {
            const p=action(stmts[i++]);
            if(!api(p.arguments[0],"DialogControlLastCreated") || !literal(p.arguments[1]) || !all(p.arguments[2])) return null;
            child.push(text(p));
        }
        const bind=action(stmts[i++]);
        last=binding(bind,"DialogControlLastCreated");
        if(!last || last===owner || members.has(last)) return null;
        child.push(text(bind));
        members.set(last,[owner,child.join("; ")+";"]);
    }
    if(!members.size) return null;
    return {owner, members, links, recipe:"\n    "+window.join(";\n    ")+";", helper:call(first)};
}
