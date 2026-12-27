// Only pure, seat-local expressions can sit on either side of the
// publication. In particular a helper could replace the control cursor.
function umsSeatCaption(statements,assignment,cursor,{kindOf,spell,native}) {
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
    return text && style ? style : null;
}
