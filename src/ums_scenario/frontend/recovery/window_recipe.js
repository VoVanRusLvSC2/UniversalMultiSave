// Only replay constructors with immutable arguments. Never copy a callback
// body, a selector with side effects, or the actions between two waits.
function umsWindowRecipe(text,local) {
    const file=umsAnalysisFile("recipe.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const word=n=>n && text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? word(n.expression) : "";
    const assign=n=>tag(n)==="BinaryExpression" && word(n.operatorToken)==="=";
    const stack=[file], nodes=[];
    while(stack.length) {
        const node=stack.pop();
        nodes.push(node);
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
    }
    nodes.sort((a,b)=>a.pos-b.pos);
    const number=n=>tag(n)==="NumericLiteral" ||
        (tag(n)==="PrefixUnaryExpression" && tag(n.operand)==="NumericLiteral" && word(n).startsWith("-"));
    const bool=n=>["TrueKeyword","FalseKeyword"].includes(tag(n));
    const constant=n=>{
        if(bool(n)||number(n)||tag(n)==="StringLiteral") return true;
        if(tag(n)==="Identifier") return /^c_(anchor\w+|triggerImageTypeNormal|triggerBlendModeNormal)$/.test(word(n));
        if(["StringExternal","StringToText"].includes(call(n)))
            return n.arguments.length===1 && tag(n.arguments[0])==="StringLiteral";
        if(["Color","ColorWithAlpha"].includes(call(n)))
            return n.arguments.length===(call(n)==="Color"?3:4) && n.arguments.every(number);
        return false;
    };
    const entry=nodes.find(n=>assign(n)&&word(n.left)===local&&call(n.right)==="DialogLastCreated");
    if(!entry) return "";
    const block=entry.parent.parent, list=block.statements;
    const create=list?.[list.indexOf(entry.parent)-1]?.expression;
    if(call(create)!=="DialogCreate" || create.arguments.length!==6 || !create.arguments.every(constant)) return "";
    const recipe={args:create.arguments.map(word),children:[]};
    const named=new Set(), claims=new Set();
    for(const n of nodes) {
        if(tag(n)!=="Identifier" || word(n)!==local) continue;
        const p=n.parent;
        if(tag(p)==="VariableDeclaration" || assign(p)) continue;
        if(tag(p)!=="CallExpression" || p.arguments[0]!==n || tag(p.parent)!=="ExpressionStatement") return "";
        const name=call(p), args=p.arguments;
        if(name==="UMSL47_DialogDestroy") continue;
        if(name==="DialogSetImageVisible" || name==="DialogSetVisible") {
            const field=name==="DialogSetVisible"?"visible":"back";
            if(p.parent.parent!==block || field in recipe || !bool(args.at(-1)) ||
               (field==="visible" ? args.length!==3 || call(args[1])!=="PlayerGroupAll" ||
                    args[1].arguments.length : args.length!==2)) return "";
            recipe[field]=word(args.at(-1));
            continue;
        }
        const match=/^(?:UMSX_)?libNtve_gf_CreateDialogItem(Image|Label)$/.exec(name);
        if(!match || args.length!==(match[1]==="Image"?12:10) || !args.slice(1).every(constant)) return "";
        const siblings=p.parent.parent.statements;
        const at=siblings?.indexOf(p.parent), bind=siblings?.[at+1]?.expression;
        if(!assign(bind)) return "";
        const child={kind:match[1],args:args.slice(1).map(word)};
        if(call(bind.right)==="DialogControlLastCreated") {
            // An unexported background is safe only when its sole mutation
            // sets a constant opacity synchronously at creation.
            const item=word(bind.left), fade=siblings[at+2]?.expression;
            const refs=nodes.filter(t=>tag(t)==="Identifier" && word(t)===item);
            if(p.parent.parent!==block || tag(bind.left)!=="Identifier" ||
               !refs.some(t=>tag(t.parent)==="VariableDeclaration") ||
               !["UMSX_Fade","DialogControlFadeTransparency"].includes(call(fade)) ||
               fade.arguments.length!==4 || word(fade.arguments[0])!==item ||
               call(fade.arguments[1])!=="PlayerGroupAll" || fade.arguments[1].arguments.length ||
               !number(fade.arguments[2]) || Number(word(fade.arguments[2]))!==0 || !number(fade.arguments[3])) return "";
            if(!refs.every(t=>t===bind.left || t===fade.arguments[0] || tag(t.parent)==="VariableDeclaration" ||
               (assign(t.parent) && t.parent.left===t && t.pos<bind.pos && word(t.parent.right)==="c_invalidDialogControlId"))) return "";
            child.opacity=word(fade.arguments[3]);
        } else {
            const claim=bind.right;
            if(call(claim)!=="UMSL47_Claim" || claim.arguments.length!==3 ||
               tag(claim.arguments[1])!=="TrueKeyword" || call(claim.arguments[2])!=="UMSL47_DialogControlLastCreated" ||
               claim.arguments[2].arguments.length) return "";
            child.field=word(bind.left);
            child.key=word(claim.arguments[0]).replace(/\s/g,"");
            if(!/^gv_\w+(\[\d+\])?$/.test(child.field) ||
               !/^"A[a-f0-9]{16}"(\+"_"\+IntToString\(\d+\))?$/.test(child.key) ||
               named.has(child.field) || claims.has(child.key)) return "";
            named.add(child.field);
            claims.add(child.key);
        }
        recipe.children.push(child);
    }
    if(!recipe.visible || !recipe.back || named.size<2 || named.size>28) return "";
    return JSON.stringify(recipe);
}
