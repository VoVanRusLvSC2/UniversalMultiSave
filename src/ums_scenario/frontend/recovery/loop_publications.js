// A GUI player loop sometimes writes all columns of a row to the same
// array cell. Split only private write-only columns. No getter, constructor
// or placement expression is evaluated a second time in the game copy.
function umsLoopPublications(file,ctx) {
    const {tag,spell,call,defs,hiddenCalls,sdkUI,stockType,shadows}=ctx;
    const builtin=(n,id)=>call(n)===id && !defs.has(id) && !hiddenCalls.has(id) &&
        umsOwnerNeutral.get(id)===n.arguments.length;
    const cursor=n=>builtin(n,"PlayerGroupLoopCurrent") || builtin(n,"PlayerGroupLoopCurrentDeprecated");
    const last=n=>call(n)==="DialogControlLastCreated" && sdkUI(n);
    const plain=n=>umsControlValue(n,ctx);
    const result=[], candidates=new Map();
    for(const stmt of file.statements) {
        if(tag(stmt)!=="VariableDeclaration" || stmt.initializer || stmt.pos!==stmt.type.pos) continue;
        const width=/^int\s*\[\s*([1-9]\d{0,2})\s*\]$/.exec(spell(stmt.type));
        const name=spell(stmt.name);
        if(!width || +width[1]>256 || shadows.has(name)) continue;
        candidates.set(name,{decl:stmt,width:+width[1],uses:[],clears:[]});
    }
    // Reuse the identifier walk in umsWidgets. A second full AST pass
    // would run even on maps that have no matching loops.
    function reference(node,id) {
        const item=candidates.get(id);
        if(!item || node===item.decl.name) return;
        const left=node.parent, set=left.parent, stmt=set?.parent;
        if(tag(left)!=="ElementAccessExpression" || left.expression!==node ||
            tag(set)!=="BinaryExpression" || set.left!==left || spell(set.operatorToken)!=="=" ||
            tag(stmt)!=="ExpressionStatement" || tag(stmt.parent)!=="Block" ||
            node.pos<=item.decl.end) {
            candidates.delete(id);
            return;
        }
        if(cursor(left.argumentExpression) && last(set.right)) item.uses.push(set);
        else if(tag(left.argumentExpression)==="Identifier" && tag(set.right)==="Identifier" &&
            spell(set.right)==="c_invalidDialogControlId" && tag(stmt.parent.parent)==="ForStatement" &&
            stmt.parent.parent.parent===defs.get(umsStartupSymbols(file,tag,spell).globals)?.body)
            item.clears.push([stmt.end,spell(left.argumentExpression)]);
        else candidates.delete(id);
    }
    function finish() {
        for(const [name,item] of candidates) {
            if(shadows.has(name)) continue;
            const claims=item.uses.sort((a,b)=>a.pos-b.pos);
            if(claims.length<2 || claims.length>64 || item.clears.length>1) continue;
            const body=claims[0].parent.parent, loop=body.parent;
            if(tag(loop)!=="ForStatement" || tag(loop.parent)!=="Block" || loop.initializer ||
                tag(loop.condition)!=="PrefixUnaryExpression" || !spell(loop.condition).startsWith("!") ||
                !builtin(loop.condition.operand,"PlayerGroupLoopDone") ||
                !builtin(loop.incrementor,"PlayerGroupLoopStep") ||
                claims.some(c=>c.parent.parent!==body)) continue;
            const list=loop.parent.statements, i=list.indexOf(loop);
            const begin=list[i-1]?.expression;
            if(tag(list[i-1])!=="ExpressionStatement" || !builtin(begin,"PlayerGroupLoopBegin") ||
                !builtin(begin.arguments[0],"PlayerGroupActive") || tag(list[i+1])!=="ExpressionStatement" ||
                !builtin(list[i+1].expression,"PlayerGroupLoopEnd")) continue;
            let fn=loop;
            while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
            if(!fn) continue;
            const locals=new Set(fn.body.statements.filter(s=>tag(s)==="VariableDeclaration" &&
                spell(s.type)==="int" && s.pos<loop.pos).map(s=>spell(s.name)));
            let opened=0, published=0, valid=true;
            for(const stmt of body.statements) {
                if(tag(stmt)==="EmptyStatement") continue;
                const expr=stmt.expression;
                if(tag(stmt)!=="ExpressionStatement") { valid=false; break; }
                if(expr===claims[published] && opened===published+1) {
                    published++;
                    continue;
                }
                if(stockType(expr) && opened===published && expr.arguments.every(plain)) {
                    opened++;
                    continue;
                }
                if(opened && sdkUI(expr) && last(expr.arguments[0]) &&
                    ["libNtve_gf_SetDialogItemText","DialogControlSetVisible","DialogControlSetEnabled"].includes(call(expr)) &&
                    expr.arguments.slice(1).every(plain)) continue;
                if(published===claims.length && tag(expr)==="BinaryExpression" &&
                    tag(expr.left)==="Identifier" && locals.has(spell(expr.left)) &&
                    ["=","+=","-="].includes(spell(expr.operatorToken)) && plain(expr.right)) continue;
                valid=false; break;
            }
            if(valid && opened===published && published===claims.length)
                result.push([name,item.width,item.decl.pos,claims.slice(0,-1).map(s=>s.left.pos),item.clears]);
        }
        return result;
    }
    return {reference,finish};
}
