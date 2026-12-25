// An initializer may delegate just the window and its decoration to a
// private helper. Specialize that helper without calling the script again.
// The compiler must separately prove that every child has a repair route.
function umsStartupWindows(file, body, chain, refs, output, ctx) {
    const {tag,spell,call,defs,hiddenCalls,sdkUI,stockType,shadowedConstants}=ctx;
    const direct=(node,name)=>call(node)===name && sdkUI(node);
    const eq=node=>tag(node)==="BinaryExpression" && spell(node.operatorToken)==="=";
    const bare=node=>tag(node)==="Identifier";
    const stable=node=>{
        if(["NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(node))) return spell(node);
        if(tag(node)==="PrefixUnaryExpression" && tag(node.operand)==="NumericLiteral" &&
            spell(node).startsWith("-")) return spell(node);
        if(bare(node) && umsUIConstants.has(spell(node)) && !shadowedConstants.has(spell(node))) return spell(node);
        if(call(node)==="PlayerGroupAll" && !node.arguments.length && !hiddenCalls.has(call(node)) &&
            !defs.has(call(node))) return "PlayerGroupAll()";
        return null;
    };
    for(const stmt of body) {
        if(tag(stmt)!=="ExpressionStatement") continue;
        const invoke=stmt.expression, name=call(invoke), fn=defs.get(name);
        if(!fn || !fn.body || hiddenCalls.has(name) || refs.get(name)?.length!==1 || ctx.strings.has(name) ||
           tag(invoke)!=="CallExpression" || fn.parameters.length!==invoke.arguments.length) continue;
        const lines=fn.body.statements;
        if(!lines.every(s=>tag(s)==="ExpressionStatement") || lines.length<2 || lines.length>5) continue;
        const ops=lines.map(s=>s.expression), create=ops.shift(), publish=ops.pop();
        if(!direct(create,"DialogCreate") || !eq(publish) || !bare(publish.left) ||
           !direct(publish.right,"DialogLastCreated")) continue;
        const owner=spell(publish.left);
        if(ctx.localNames.has(owner) || !file.statements.some(n=>tag(n)==="VariableDeclaration" &&
            spell(n.name)===owner && spell(n.type)==="int")) continue;

        // Only a literal initialization dominating the call can replace a
        // local. A later write, an increment or a branch invalidates it.
        const values=new Map(), locals=new Set(), invalid=new Set();
        for(const s of body) {
            if(tag(s)==="VariableDeclaration" && spell(s.type)==="int" && !s.initializer && s.pos<stmt.pos)
                locals.add(spell(s.name));
        }
        const work=[...body];
        while(work.length) {
            const n=work.pop();
            if(bare(n) && locals.has(spell(n))) {
                const p=n.parent, key=spell(n);
                if(tag(p)==="BinaryExpression" && p.left===n &&
                   !["==","!=",">","<",">=","<=","+","-","*","/","%"].includes(spell(p.operatorToken))) {
                    if(!eq(p) || values.has(key) || !body.includes(p.parent) || p.end>stmt.pos ||
                       p.parent.expression!==p) invalid.add(key);
                    else values.set(key,stable(p.right));
                }
                if(["PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(p)) &&
                    /[+]{2}|--/.test(spell(p))) invalid.add(key);
            }
            sdk_utils.forEachChild(n,c=>{work.push(c);});
        }
        const args=invoke.arguments.map(n=>stable(n) ??
            (bare(n) && !invalid.has(spell(n)) ? values.get(spell(n)) : null));
        if(args.some(v=>!v)) continue;
        const bindings=new Map(fn.parameters.map((p,i)=>[spell(p.name),args[i]]));
        const render=n=>{
            if(bare(n) && bindings.has(spell(n))) return bindings.get(spell(n));
            if(direct(n,"DialogLastCreated")) return "DialogLastCreated()";
            const id=call(n);
            if(["StringToText","Color","ColorWithAlpha"].includes(id) && !hiddenCalls.has(id) &&
               !defs.has(id) && umsControlArguments.get(id)===n.arguments.length) {
                const fields=n.arguments.map(stable);
                return fields.every(Boolean) ? id+"("+fields.join(",")+")" : null;
            }
            return stable(n);
        };
        let image=false, valid=true;
        const recipe=[];
        for(const op of [create,...ops]) {
            if(tag(op)!=="CallExpression" || !sdkUI(op)) {valid=false;break;}
            const fields=op.arguments.map(render);
            if(fields.some(a=>!a) || fields.slice(op===create?0:1).includes("DialogLastCreated()") ||
               (op!==create && fields[0]!=="DialogLastCreated()")) {valid=false;break;}
            if(op!==create) {
                if(direct(op,"libNtve_gf_CreateDialogItemImage") && !image && op===ops[ops.length-1]) image=true;
                else if(!direct(op,"DialogSetImageVisible") && !(direct(op,"DialogSetVisible") &&
                        fields[1]==="PlayerGroupAll()" && fields[2]==="false")) {valid=false;break;}
            }
            recipe.push(call(op)+"("+fields.join(",")+");");
        }
        if(!valid) continue;
        recipe.push(owner+"=DialogLastCreated();");

        // No opaque calls may add children or change the current window.
        // Match every control creation, including those inside nested loops.
        const origins=[];
        const scan=[...body], children=new Set();
        while(scan.length && valid) {
            const n=scan.pop();
            if(tag(n)==="CallExpression" && n!==invoke) {
                const id=call(n);
                if(stockType(n)) {
                    const parent=n.arguments[0];
                    if(n.pos<stmt.end || tag(n.parent)!=="ExpressionStatement" ||
                       !(spell(parent)===owner || direct(parent,"DialogLastCreated"))) valid=false;
                    children.add(n);
                    origins.push(n.pos);
                } else if(!(sdkUI(n) && (id==="DialogControlLastCreated" || id==="DialogLastCreated" ||
                    id==="DialogControlFadeTransparency" || /^(DialogControlSet|libNtve_gf_SetDialogItem)/.test(id))) &&
                    (hiddenCalls.has(id) || defs.has(id) || umsControlArguments.get(id)!==n.arguments.length)) valid=false;
            }
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
        }
        if(!valid || !origins.length) continue;
        // Outside the constructor, the owner can only be used as a window.
        const all=[file];
        while(all.length && valid) {
            const n=all.pop();
            if(bare(n) && spell(n)===owner) {
                const p=n.parent;
                if(p!==publish && tag(p)!=="VariableDeclaration" && !children.has(p) &&
                   !(eq(p) && p.left===n && ["0","c_invalidDialogId"].includes(spell(p.right))) &&
                   !(direct(p,"DialogSetVisible") && p.arguments[0]===n)) valid=false;
            }
            sdk_utils.forEachChild(n,c=>{all.push(c);});
        }
        if(valid) output.push({owner,helper:name,chain,origins,image,recipe:recipe.join("\n")});
    }
}
