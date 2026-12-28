// A caller may mix several native kinds in one array. Only admit
// disjoint literal ranges with a fixed, unit-step local cursor.
function umsCellRange(lhs,ctx) {
    const {tag,spell}=ctx;
    if(tag(lhs)!=="ElementAccessExpression") return;
    const num=x=>tag(x)==="NumericLiteral" && /^(0|[1-9][0-9]{0,5})$/.test(spell(x));
    let axis=lhs.argumentExpression, shift=0;
    if(num(axis)) return [+spell(axis),+spell(axis)];
    // A companion publication can use a zero-based array in a one-based
    // loop. Selection readers return the cursor itself and must not shift.
    if(!ctx.readBlock) {
        while(tag(axis)==="ParenthesizedExpression") axis=axis.expression;
        if(tag(axis)==="BinaryExpression" && num(axis.right)) {
            const op=spell(axis.operatorToken);
            if(op!=="+" && op!=="-") return;
            shift=(op==="+"?1:-1)*Number(spell(axis.right));
            axis=axis.left;
        }
    }
    if(tag(axis)!=="Identifier") return;
    const block=ctx.readBlock || lhs.parent.parent.parent, loop=block.parent;
    if(tag(loop)!=="ForStatement" || loop.statement!==block || loop.initializer) return;
    const outer=loop.parent, statements=outer.statements;
    if(!statements) return;
    let scope=outer;
    if(ctx.readBlock) {
        while(tag(scope.parent)==="IfStatement" && tag(scope.parent.parent)==="Block")
            scope=scope.parent.parent;
    }
    if(tag(scope.parent)!=="FunctionDeclaration") return;
    const start=statements[statements.indexOf(loop)-1]?.expression;
    const check=loop.condition, step=loop.incrementor;
    const same=x=>tag(x)==="Identifier" && spell(x)===spell(axis);
    const op=(x,t)=>tag(x)==="BinaryExpression" && same(x.left) && spell(x.operatorToken)===t;
    if(!op(start,"=") || !num(start.right) || !op(step,"+=") || spell(step.right)!=="1" ||
       !(op(check,"<=")||op(check,"<"))) return;
    const locals=scope.statements.filter(s=>tag(s)==="VariableDeclaration" && s.end<=start.pos);
    if(!locals.some(s=>same(s.name) && spell(s.type)==="int")) return;
    let bound=check.right;
    if(tag(bound)==="Identifier") {
        const decl=locals.find(s=>spell(s.name)===spell(bound));
        if(!decl || spell(decl.type)!=="int" || !decl.modifiers?.some(m=>spell(m)==="const")) return;
        bound=decl.initializer;
    }
    if(!num(bound)) return;
    // A companion array may be zero-based while the control slots start
    // at one. Only read-only constant shifts preserve the loop proof.
    function indexUse(n) {
        let term=n;
        if(tag(term.parent)==="BinaryExpression" && term.parent.left===term &&
           ["+","-"].includes(spell(term.parent.operatorToken)) && num(term.parent.right)) term=term.parent;
        while(tag(term.parent)==="ParenthesizedExpression") term=term.parent;
        return tag(term.parent)==="ElementAccessExpression" && term.parent.argumentExpression===term;
    }
    const work=[block];
    while(work.length) {
        const n=work.pop();
        if(n!==ctx.indexRead && same(n) && !indexUse(n)) return;
        sdk_utils.forEachChild(n,c=>{work.push(c);});
    }
    const low=Number(spell(start.right))+shift;
    const high=Number(spell(bound))-(op(check,"<")?1:0)+shift;
    if(low<0 || high<low || high>999999) return;
    return [low,high];
}

// A progress bar is safe to sample only after the value is materialized.
// Allow straight-line setters with literal operands and no escaping cursor.
function umsProgressTail(list,at,lhs,ctx) {
    const {tag,spell,call,sdkUI,defs,hiddenCalls}=ctx;
    const literal=n=>["NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n)) ||
        (tag(n)==="PrefixUnaryExpression" && tag(n.operand)==="NumericLiteral" && spell(n).startsWith("-"));
    const plain=(n,id,k)=>call(n)===id && n.arguments.length===k && !defs.has(id) && !hiddenCalls.has(id);
    let value=false;
    for(const stmt of list.slice(at+1)) {
        const e=stmt.expression;
        if(!e || tag(stmt)!=="ExpressionStatement") return false;
        if(plain(e,"Wait",2) && literal(e.arguments[0]) && spell(e.arguments[1])==="c_timeGame")
        {
            const work=list.slice(list.indexOf(stmt)+1);
            while(work.length) {
                const child=work.pop();
                if(call(child)==="DialogControlLastCreated") return false;
                sdk_utils.forEachChild(child,c=>{work.push(c);});
            }
            return value;
        }
        if(!sdkUI(e)) return false;
        const [target,...args]=e.arguments;
        if(!(call(target)==="DialogControlLastCreated" && sdkUI(target)) && spell(target)!==spell(lhs)) return false;
        if(!["DialogControlSetVisible","DialogControlSetSize","DialogControlSetPosition","DialogControlFadeTransparency",
             "libNtve_gf_SetDialogItemFillColor","libNtve_gf_SetDialogItemColor","libNtve_gf_SetDialogItemMinimumValue",
             "libNtve_gf_SetDialogItemMaximumValue","libNtve_gf_SetDialogItemCurrentValue"].includes(call(e))) return false;
        if(!args.every(n=>literal(n)||plain(n,"PlayerGroupAll",0)||
            (plain(n,"Color",3)&&n.arguments.every(literal))||
            (tag(n)==="Identifier"&&umsUIConstants.has(spell(n))))) return false;
        if(call(e)==="libNtve_gf_SetDialogItemCurrentValue" && plain(args[1],"PlayerGroupAll",0)) value=true;
    }
    return value;
}
