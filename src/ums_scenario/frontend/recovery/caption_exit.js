// Track a borrowed last-control cursor until *every* path overwrites it.
// A zero-trip loop can be transparent but cannot close the cursor.
function umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments}) {
    const catalog=new Map(umsControlArguments);
    for(const [name,n] of umsControlArities)
        if(name.startsWith("DialogControlSet") || name.startsWith("libNtve_gf_SetDialogItem"))
            catalog.set(name,n);
    for(const [name,n] of [["DialogCreate",6],["DialogSetImageVisible",2],["DialogSetVisible",3]])
        catalog.set(name,n);
    const independent=umsControlBoundary({tag,call,defs,hiddenCalls},catalog);
    function value(node,known) {
        if(!node) return;
        if(tag(node)==="ParenthesizedExpression") return value(node.expression,known);
        if(tag(node)==="Identifier") return known.get(spell(node));
        if(tag(node)==="NumericLiteral" && /^(0|[1-9]\d{0,8})$/.test(spell(node))) return Number(spell(node));
        if(tag(node)!=="BinaryExpression") return;
        const a=value(node.left,known), b=value(node.right,known);
        const op=spell(node.operatorToken);
        if(typeof a==="boolean" && typeof b==="boolean") {
            if(op==="&&") return a && b;
            if(op==="||") return a || b;
        }
        if(typeof a!=="number" || typeof b!=="number") return;
        if(op==="<") return a<b;
        if(op===">") return a>b;
        if(op==="<=") return a<=b;
        if(op===">=") return a>=b;
    }
    const memo=new Map();
    function helper(fn,depth) {
        if(memo.has(fn)) return memo.get(fn);
        memo.set(fn,-1); // Recursive paths need a separate termination proof.
        const result=withLocals(fn.body.statements,fn.body.statements,depth);
        memo.set(fn,result);
        return result;
    }
    // Local constants declared before a handoff still constrain the first
    // iteration. Never import mutable values or declarations from a caller.
    function withLocals(list,declarations,depth) {
        const constants=new Map(),locals=new Set();
        for(const n of declarations) {
            if(tag(n)!=="VariableDeclaration" || spell(n.type)!=="int") continue;
            const key=spell(n.name);
            if(locals.has(key)) return -1;
            locals.add(key);
            if(n.modifiers?.some(t=>tag(t)==="ConstKeyword"))
                constants.set(key,value(n.initializer,constants));
        }
        // The ownership pass can already have consumed the index seed.
        const prev=declarations[declarations.length-1];
        const seed=list!==declarations && tag(list[0])==="ForStatement" &&
            tag(prev)==="ExpressionStatement" && tag(prev.expression)==="BinaryExpression" &&
            tag(prev.expression.left)==="Identifier" && locals.has(spell(prev.expression.left));
        return scan(seed?[prev,...list]:list,constants,locals,depth);
    }
    // -1 unknown or observed, 0 transparent, 1 definitely overwritten.
    function scan(list,constants,locals,depth) {
        if(depth>24) return -1;
        for(let i=0;i<list.length;i++) {
            const stmt=list[i];
            if(tag(stmt)==="VariableDeclaration" && independent([stmt])) continue;
            if(tag(stmt)==="IfStatement" && independent([stmt.expression])) {
                const arms=[stmt.thenStatement,stmt.elseStatement].filter(Boolean);
                if(arms.some(arm=>tag(arm)!=="Block")) return -1;
                const states=arms.map(arm=>scan(arm.statements,constants,locals,depth+1));
                if(states.includes(-1)) return -1;
                if(states.length===2 && states.every(state=>state===1)) return 1;
                continue;
            }
            if(tag(stmt)==="ForStatement" && tag(stmt.statement)==="Block" && stmt.condition &&
               independent([stmt.initializer,stmt.condition,stmt.incrementor].filter(Boolean))) {
                const state=scan(stmt.statement.statements,constants,locals,depth+1);
                if(state<0) return -1;
                const prev=list[i-1]?.expression;
                if(state===1 && !stmt.initializer && tag(list[i-1])==="ExpressionStatement" &&
                   tag(prev)==="BinaryExpression" && tag(prev.operatorToken)==="EqualsToken" &&
                   tag(prev.left)==="Identifier" && locals.has(spell(prev.left))) {
                    const initial=new Map(constants);
                    initial.set(spell(prev.left),value(prev.right,constants));
                    if(value(stmt.condition,initial)===true) return 1;
                }
                continue;
            }
            if(tag(stmt)!=="ExpressionStatement") return -1;
            const expr=stmt.expression;
            if(stockType(expr)) return safeArguments(expr.arguments) ? 1 : -1;
            const name=call(expr), fn=defs.get(name);
            if(fn?.body && spell(fn.type)==="void" && !hiddenCalls.has(name) &&
               fn.parameters.length===expr.arguments.length && safeArguments(expr.arguments)) {
                const state=helper(fn,depth+1);
                if(state) return state;
            } else if(!independent([expr])) return -1;
        }
        return 0;
    }
    const closes=(suffix,prefix=[])=>withLocals(suffix,prefix,0)===1;

    // GUI grids seed each local immediately before its loop. Follow only
    // the first iteration, proving entry separately at every nesting level.
    // No setter, callback or subscript change may precede the next creator.
    closes.grid=function(list,start,axes,controlParent) {
        let fn=list[start];
        while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if(!fn) return false;
        const known=new Map(), mutable=new Set(), names=new Set();
        for(const n of fn.body.statements) {
            if(tag(n)!=="VariableDeclaration" || n.pos>=list[start].pos) continue;
            const key=spell(n.name);
            if(names.has(key)) return false;
            names.add(key);
            if(spell(n.type)!=="int") continue;
            if(n.modifiers?.some(t=>tag(t)==="ConstKeyword"))
                known.set(key,value(n.initializer,known));
            else mutable.add(key);
        }
        if(!axes.every(axis=>mutable.has(axis) || /^\d+$/.test(axis))) return false;
        // Never import a constant hidden by a nested binding.
        for(let scope=list[start].parent;scope && scope!==fn.body;scope=scope.parent) {
            if(scope.statements?.some(n=>tag(n)==="VariableDeclaration" && names.has(spell(n.name)))) return false;
        }
        // A computed position can be irrelevant to the loop guard. Accept
        // pure integer arithmetic there, but never treat it as a known bound.
        function offset(n) {
            if(tag(n)==="ParenthesizedExpression") return offset(n.expression);
            if(tag(n)==="Identifier") return mutable.has(spell(n)) || known.has(spell(n));
            if(tag(n)==="PrefixUnaryExpression" && spell(n).startsWith("-") && !spell(n).startsWith("--")) return offset(n.operand);
            if(tag(n)==="NumericLiteral") return typeof value(n,known)==="number";
            return tag(n)==="BinaryExpression" && ["+","-","*"].includes(spell(n.operatorToken)) &&
                offset(n.left) && offset(n.right);
        }
        const reserved=new Set(axes);
        let entered=false;
        while(start<list.length) {
            const head=list[start++];
            if(tag(head)==="ForStatement") {
                if(head.initializer || !head.condition || tag(head.statement)!=="Block" ||
                   value(head.condition,known)!==true) return false;
                entered=true;
                list=head.statement.statements;
                start=0;
                continue;
            }
            if(tag(head)!=="ExpressionStatement") return false;
            const expr=head.expression;
            if(tag(expr)==="CallExpression")
                return entered && !!(stockType(expr) || controlParent(expr)) && safeArguments(expr.arguments);
            if(tag(expr)!=="BinaryExpression" || tag(expr.operatorToken)!=="EqualsToken" ||
               tag(expr.left)!=="Identifier") return false;
            const key=spell(expr.left);
            if(!mutable.has(key) || reserved.has(key) || !offset(expr.right)) return false;
            reserved.add(key);
            known.set(key,value(expr.right,known));
        }
        return false;
    };
    // A while loop can leave LastCreated pointing at its last published
    // slot. Check the back edge and the fallthrough independently. Window
    // creation alone is never a barrier for the control cursor.
    closes.loopExit=function(list,start,axis,file) {
        const body=list[0]?.parent, loop=body?.parent, block=loop?.parent, fn=block?.parent;
        if(tag(loop)!=="WhileStatement" || loop.statement!==body ||
           tag(fn)!=="FunctionDeclaration" || fn.body!==block || !independent([loop.expression])) return false;
        const windowOps=new Map([["DialogCreate",6],["DialogLastCreated",0],
            ["DialogSetImageVisible",2],["DialogSetVisible",3],["PlayerGroupAll",0]]);
        const neutral=umsControlBoundary({tag,call,defs,hiddenCalls},windowOps);
        const plain=stmt=>tag(stmt)==="ExpressionStatement" && neutral([stmt]);
        let barrier=false;
        for(const stmt of list) {
            if(tag(stmt)==="ExpressionStatement" && stockType(stmt.expression)) {
                if(!safeArguments(stmt.expression.arguments)) return false;
                barrier=true;
                break;
            }
            if(!plain(stmt)) return false;
        }
        if(!barrier) return false;
        for(const stmt of list.slice(start)) {
            const expr=stmt.expression;
            if(tag(stmt)==="ExpressionStatement" && call(expr)==="Wait" &&
               !defs.has("Wait") && !hiddenCalls.has("Wait") && expr.arguments.length===2 &&
               tag(expr.arguments[0])==="NumericLiteral" && spell(expr.arguments[1])==="c_timeGame") continue;
            if(!["ExpressionStatement","IfStatement"].includes(tag(stmt)) ||
               !umsEveryNode(stmt,n=>!["CallExpression","ReturnStatement","BreakStatement",
                   "ContinueStatement","VariableDeclaration"].includes(tag(n)))) return false;
        }
        const outer=block.statements;
        let i=outer.indexOf(loop)+1;
        if(!i) return false;
        while(i+1<outer.length && tag(outer[i+1])!=="ForStatement" && plain(outer[i])) i++;
        const seed=outer[i]?.expression, next=outer[i+1];
        if(tag(outer[i])!=="ExpressionStatement" || tag(seed)!=="BinaryExpression" ||
           spell(seed.operatorToken)!=="=" || spell(seed.left)!==axis || tag(seed.left)!=="Identifier" ||
           tag(next)!=="ForStatement" || next.initializer || !next.condition || tag(next.statement)!=="Block")
            return false;
        const first=next.statement.statements[0];
        if(tag(first)!=="ExpressionStatement" || !stockType(first.expression) ||
           !safeArguments(first.expression.arguments)) return false;
        const known=new Map(), locals=new Set(fn.parameters.map(p=>spell(p.name)));
        let mutable=false;
        // Only literal integer globals and preceding local constants may
        // supply bounds. Never reuse a hidden constant or a mutable value.
        for(const stmt of file.statements) {
            if(stmt===fn) break;
            if(tag(stmt)!=="VariableDeclaration" || spell(stmt.type)!=="int" ||
               !stmt.modifiers?.some(t=>tag(t)==="ConstKeyword")) continue;
            const key=spell(stmt.name);
            if(!locals.has(key)) known.set(key,value(stmt.initializer,new Map()));
        }
        for(const stmt of outer) {
            if(stmt===loop) break;
            if(tag(stmt)!=="VariableDeclaration") continue;
            const key=spell(stmt.name);
            if(locals.has(key)) return false;
            locals.add(key);
            known.delete(key);
            if(spell(stmt.type)!=="int") continue;
            if(stmt.modifiers?.some(t=>tag(t)==="ConstKeyword")) known.set(key,value(stmt.initializer,known));
            else if(key===axis) mutable=true;
        }
        if(!mutable || body.statements.some(n=>tag(n)==="VariableDeclaration")) return false;
        const initial=value(seed.right,known);
        if(typeof initial!=="number") return false;
        known.set(axis,initial);
        return value(next.condition,known)===true;
    };
    return closes;
}
