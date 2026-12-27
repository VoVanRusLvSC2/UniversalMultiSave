// Only pure, seat-local expressions can sit on either side of the
// publication. In particular a helper could replace the control cursor.
function umsSeatCaption(statements,assignment,cursor,{kindOf,spell,native},globalStyle=false) {
    function caption(x,depth=0) {
        if(depth>32) return false;
        if(kindOf(x)==="ParenthesizedExpression") return caption(x.expression,depth+1);
        if(kindOf(x)==="BinaryExpression" && spell(x.operatorToken)==="+")
            return caption(x.left,depth+1) && caption(x.right,depth+1);
        if(native(x,"StringExternal",1) || native(x,"StringToText",1))
            return kindOf(x.arguments[0])==="StringLiteral";
        if(!native(x,"IntToText",1)) return false;
        const value=x.arguments[0];
        return kindOf(value)==="ElementAccessExpression" && kindOf(value.expression)==="Identifier" &&
            spell(value.argumentExpression)===cursor && spell(value.expression)!==spell(assignment.left.expression);
    }
    let text=false, style=null;
    for(const stmt of statements) {
        if(stmt===assignment.parent) continue;
        if(kindOf(stmt)!=="ExpressionStatement") return null;
        const e=stmt.expression;
        if(!native(e,"libNtve_gf_SetDialogItemText",3) && !native(e,"libNtve_gf_SetDialogItemStyle",3)) return null;
        const [target,value,group]=e.arguments;
        if(!native(target,"DialogControlLastCreated",0) || !native(group,"PlayerGroupSingle",1) ||
           spell(group.arguments[0])!==cursor) return null;
        if(native(e,"libNtve_gf_SetDialogItemText",3) && !text && caption(value)) text=true;
        else if(native(e,"libNtve_gf_SetDialogItemStyle",3) && !style && kindOf(value)==="StringLiteral")
            style=spell(value);
        else return null;
    }
    return globalStyle ? text && !style : (text && style ? style : null);
}

// A single raw label has all-player geometry, followed by one active-seat
// publication loop. Never replay the user expression computing its caption.
function umsActiveCaptions(loops,unsafe,shadowed,uses,tag,spell) {
    const groups=[], taken=new Set();
    if(!loops.size || ["PlayerGroupActive","PlayerGroupAll","PlayerGroupSingle","PlayerGroupNextPlayer",
        "DialogLastCreated","DialogControlLastCreated","IntToText","StringExternal","StringToText",
        "libNtve_gf_SetDialogItemText","c_triggerControlTypeLabel"].some(n=>shadowed.has(n))) return groups;
    const is=(e,name,n)=>tag(e)==="CallExpression" && spell(e.expression)===name &&
        e.arguments.length===n && !shadowed.has(name);
    const expr=s=>tag(s)==="ExpressionStatement" ? s.expression : null;
    const field=(s,fn)=>{
        const e=expr(s);
        return tag(e)==="BinaryExpression" && spell(e.operatorToken)==="=" && tag(e.left)==="Identifier" &&
            is(e.right,fn,0) ? spell(e.left) : "";
    };
    function row(list,i) {
        const name=loops.get(list[i+6]), make=expr(list[i]);
        if(!name || unsafe.has(name) || !is(make,"DialogControlCreate",2) ||
           !is(make.arguments[0],"DialogLastCreated",0) || spell(make.arguments[1])!=="c_triggerControlTypeLabel" ||
           [...uses.get(name)].some(n=>!["initialize","libNtve_gf_SetDialogItemText"].includes(n))) return;
        const setters=[];
        for(const [offset,method,n] of [[1,"libNtve_gf_SetDialogItemStyle",3],
                [2,"DialogControlSetPosition",5],[3,"DialogControlSetSize",4]]) {
            const e=expr(list[i+offset]);
            if(!is(e,method,n) || !is(e.arguments[0],"DialogControlLastCreated",0)) return;
            const args=e.arguments.slice(1);
            if(offset===1) {
                if(tag(args[0])!=="StringLiteral" || !is(args[1],"PlayerGroupAll",0)) return;
            } else {
                if(!is(args[0],"PlayerGroupAll",0) ||
                   !args.slice(-2).every(a=>/^-?\d+$/.test(spell(a)))) return;
                if(offset===2 && (!/^c_anchor\w+$/.test(spell(args[1])) || shadowed.has(spell(args[1])))) return;
            }
            setters.push([method,args.map(spell)]);
        }
        return [name,setters];
    }
    for(const [loop,id] of loops) {
        if(taken.has(id)) continue;
        const list=loop.parent.statements, start=list.indexOf(loop)-6;
        if(start<1 || tag(loop.parent.parent)!=="FunctionDeclaration") continue;
        const entries=[];
        let j=start;
        for(;j<list.length;j+=7) {
            const item=row(list,j);
            if(!item) break;
            entries.push(item);
            taken.add(item[0]);
        }
        const next=expr(list[j]);
        if(!entries.length || !is(next,"libNtve_gf_CreateDialogItemButton",9) ||
           !is(next.arguments[0],"DialogLastCreated",0) || !field(list[j+1],"DialogControlLastCreated")) continue;
        let anchor="",parent="";
        for(let i=start-1;i>=0;i--) {
            if(!anchor) anchor=field(list[i],"DialogControlLastCreated");
            parent=field(list[i],"DialogLastCreated");
            if(parent) break;
        }
        if(parent && anchor) groups.push([parent,anchor,spell(loop.parent.parent.name),
            list.slice(start,start+4).map(spell),entries]);
    }
    return groups;
}
