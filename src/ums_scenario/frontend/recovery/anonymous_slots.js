// Own the return value of each anonymous constructor. The original expression
// still executes exactly once and LastCreated remains available to setters.
function umsAnonymousSlots(left,file,{tag,spell,call,path,argument,sdkUI,keepsDialog,defs,hiddenCalls,privateCallbacks,transferIndex,loopExits}) {
    if (tag(left.expression)!=="Identifier" || tag(left.argumentExpression)!=="Identifier") return null;
    const owner=path(left), index=spell(left.argumentExpression);
    const decl=file.statements.find(v=>tag(v)==="VariableDeclaration" && spell(v.name)===spell(left.expression));
    if (!decl || !decl.type.size || tag(decl.type)!=="ArrayType" || spell(decl.type.elementType)!=="int") return null;
    const statement=left.parent.parent, list=statement.parent.statements;
    let fn=statement;
    while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
    if (!fn || ![...fn.parameters,...fn.body.statements.filter(s=>tag(s)==="VariableDeclaration")]
            .some(v=>spell(v.type)==="int" && spell(v.name)===index)) return null;
    if (!list || !list.includes(statement)) return null;
    const sites=[], aliases=new Map(), pendingAliases=[], aliasEffects=new Map(), pendingExits=new Map();
    const local=name=>fn.body.statements.find(v=>tag(v)==="VariableDeclaration" && spell(v.name)===name);
    const safeCall=name=>!defs.has(name) && !hiddenCalls.has(name);
    function alias(stmt,expr) {
        const lhs=expr.left;
        if (tag(lhs)!=="ElementAccessExpression" || tag(lhs.expression)!=="Identifier" ||
            spell(lhs.argumentExpression)!==index || call(expr.right)!=="DialogControlLastCreated" || !sdkUI(expr.right)) return false;
        const id=spell(lhs.expression), v=local(id), statements=stmt.parent.statements;
        if (!v || tag(v.type)!=="ArrayType" || spell(v.type)!==spell(decl.type) || aliases.has(id) ||
            !sites.length || statements[statements.indexOf(stmt)-1]?.end!==sites.at(-1)[4]) return false;
        aliases.set(id,expr);
        return true;
    }
    // A branch or setter may use the index, but never mutate it between
    // registering the dialog and assigning the control to the same slot.
    function stable(node) {
        const kind=tag(node);
        if (kind==="CallExpression" && tag(node.parent)!=="ExpressionStatement" &&
            (!safeCall(call(node)) || !/^(?:DialogLastCreated|DialogControlLastCreated|Color|ColorWithAlpha|StringToText|PlayerGroupAll|PlayerGroupSingle|IntToText|StringExternal|PlayerName|PlayerGetColorIndex|libNtve_gf_ConvertPlayerColorToColor)$/.test(call(node)))) return false;
        if (kind==="BinaryExpression" && !["==","!=","<",">","<=",">=","&&","||","+","-","*","/","%"].includes(spell(node.operatorToken))) return false;
        if (kind==="PostfixUnaryExpression" || (kind==="PrefixUnaryExpression" && /^[+-]{2}/.test(spell(node)))) return false;
        let ok=true;
        sdk_utils.forEachChild(node,child=>{if (!stable(child)) ok=false;});
        return ok;
    }
    // A following constructor closes the implicit LastCreated reference.
    // Leaving an if arm resumes at the statement after the entire if.
    function nextStatement(stmt) {
        while (stmt && tag(stmt.parent)==="Block") {
            const block=stmt.parent;
            const next=block.statements[block.statements.indexOf(stmt)+1];
            if (next) return next;
            stmt=block.parent;
            while (stmt && tag(stmt.parent)==="IfStatement") stmt=stmt.parent;
            if (tag(stmt)!=="IfStatement") break;
        }
        return null;
    }
    function readsLast(node) {
        if (tag(node)==="CallExpression" && call(node)==="DialogControlLastCreated") return true;
        let found=false;
        sdk_utils.forEachChild(node,child=>{if (readsLast(child)) found=true;});
        return found;
    }
    function privateImage(stmt, args) {
        if (args.some(arg=>arg.startsWith("@"))) return "";
        let mode="fixed";
        for (let next=nextStatement(stmt); next; next=nextStatement(next)) {
            const expr=next.expression, name=call(expr);
            if (tag(next)!=="ExpressionStatement" || !sdkUI(expr)) return "";
            if (/^libNtve_gf_CreateDialogItem(Image|Button|CheckBox|Label)$/.test(name)) {
                if (expr.arguments.some(readsLast)) return "";
                return mode;
            }
            if (name!=="DialogControlFadeTransparency" || expr.arguments.length!==4 ||
                call(expr.arguments[0])!=="DialogControlLastCreated" || !sdkUI(expr.arguments[0]) ||
                call(expr.arguments[1])!=="PlayerGroupAll" ||
                !expr.arguments.slice(2).every(arg=>tag(arg)==="NumericLiteral")) return "";
            mode="fade";
        }
        return "";
    }
    // Static setters can establish a baseline even when the constructor
    // receives a dynamic caption. A cursor escape or branch stops proof.
    // Every reachable branch must replace the cursor before reading it.
    // A missing else falls through to the next statement of the outer block.
    function replacesCursor(stmt) {
        const pending=[stmt], seen=new Set();
        while(pending.length) {
            const node=pending.pop();
            if(!node) return false;
            if(seen.has(node)) continue;
            seen.add(node);
            if(tag(node)==="IfStatement") {
                if(!stable(node.expression) || readsLast(node.expression)) return false;
                pending.push(node.thenStatement,node.elseStatement || nextStatement(node));
            } else if(tag(node)==="Block") {
                pending.push(node.statements[0]);
            } else {
                const expr=node.expression;
                if(tag(node)!=="ExpressionStatement" || !sdkUI(expr) ||
                   !/^libNtve_gf_CreateDialogItem(Image|Button|CheckBox|Label)$/.test(call(expr)) ||
                   expr.arguments.some(readsLast) || !stable(expr)) return false;
            }
        }
        return true;
    }
    // Statements which cannot read or replace the control cursor can
    // separate its last setter from the next proven constructor.
    function independent(stmt) {
        if(tag(stmt)!=="ExpressionStatement") return false;
        const expr=stmt.expression;
        if(tag(expr)==="BinaryExpression") {
            const id=spell(expr.left), v=local(id);
            return tag(expr.left)==="Identifier" && ["+=","-="].includes(spell(expr.operatorToken))
                && id!==index && v && spell(v.type)==="int" && tag(expr.right)==="NumericLiteral";
        }
        return ["DialogSetVisible","DialogSetImageVisible"].includes(call(expr))
            && sdkUI(expr) && stable(expr) && !readsLast(expr);
    }
    function closedSetters(stmt,creator,args) {
        const label=creator==="libNtve_gf_CreateDialogItemLabel";
        if(!label && creator!=="libNtve_gf_CreateDialogItemImage") return null;
        if(args.some(v=>v.startsWith("@") && !(label ? v==="@caption" : v==="@artwork" || v==="@tint"))) return null;
        const writes=new Set();
        let last=stmt;
        for(let next=nextStatement(stmt); next; next=nextStatement(next)) {
            last=next;
            const expr=next.expression, name=call(expr);
            if(independent(next)) continue;
            // visit validates the alias cell. Worker effects are available only
            // after every use of that cell has been resolved.
            if(next===nextStatement(stmt) && tag(expr)==="BinaryExpression" &&
               spell(expr.operatorToken)==="=" && call(expr.right)==="DialogControlLastCreated") {
                pendingAliases.push([sites.length,expr,label]);
                continue;
            }
            if(tag(next)==="IfStatement" || /^libNtve_gf_CreateDialogItem/.test(name))
                return replacesCursor(next) ? [...writes].sort() : null;
            if(tag(next)!=="ExpressionStatement" || !sdkUI(expr)) return null;
            // A typed caption is captured per seat. Do not replay the expression:
            // a localized value may have depended on scores that have since changed.
            if(label && name==="libNtve_gf_SetDialogItemText" && expr.arguments.length===3 &&
               call(expr.arguments[0])==="DialogControlLastCreated" && sdkUI(expr.arguments[0]) &&
               call(expr.arguments[2])==="PlayerGroupAll" && safeCall(call(expr.arguments[2])) &&
               !expr.arguments[2].arguments.length && stable(expr.arguments[1]) && !readsLast(expr.arguments[1])) {
                writes.add(name);
                continue;
            }
            const [item,value,group]=expr.arguments;
            if(expr.arguments.length!==3 || call(item)!=="DialogControlLastCreated" || !sdkUI(item) ||
               call(group)!=="PlayerGroupAll" || !safeCall(call(group)) || group.arguments.length) return null;
            if(label && name==="libNtve_gf_SetDialogItemStyle" && tag(value)==="StringLiteral" ||
               !label && ["libNtve_gf_SetDialogItemRenderPriority","libNtve_gf_SetDialogItemRotation"].includes(name) && tag(value)==="NumericLiteral" ||
               !label && name==="libNtve_gf_SetDialogItemDesaturated" &&
                   ["TrueKeyword","FalseKeyword"].includes(tag(value)) ||
               (name==="libNtve_gf_SetDialogItemColor" || (!label && name==="libNtve_gf_SetDialogItemDesaturationColor")) &&
                   ["Color","ColorWithAlpha"].includes(call(value)) &&
                   safeCall(call(value)) && value.arguments.every(x=>tag(x)==="NumericLiteral")) writes.add(name);
            else return null;
        }
        // A final control in a loop has no next sibling. Both the back
        // edge and every exit must be checked after indexing all callers.
        // Keep alias validation independent of that flow proof.
        const block=last.parent;
        if(loopExits && block===stmt.parent && block.statements?.at(-1)===last &&
            ["WhileStatement","ForStatement"].includes(tag(block.parent)) &&
            block.parent.statement===block)
            pendingExits.set(sites.length,[block.statements,[...writes].sort()]);
        return null;
    }
    function visit(stmt) {
        if (tag(stmt)==="Block") return stmt.statements.every(visit);
        if (tag(stmt)==="IfStatement") {
            if (!stable(stmt.expression) || !keepsDialog(stmt.expression) || tag(stmt.thenStatement)!=="Block" ||
                (stmt.elseStatement && !["Block","IfStatement"].includes(tag(stmt.elseStatement)))) return false;
            return visit(stmt.thenStatement) && (!stmt.elseStatement || visit(stmt.elseStatement));
        }
        if (tag(stmt)!=="ExpressionStatement") return false;
        const expr=stmt.expression, name=call(expr);
        if (tag(expr)==="BinaryExpression") {
            if (spell(expr.operatorToken)==="=") return alias(stmt,expr);
            // Harmless layout cursor arithmetic. Never duplicate it on load.
            if (tag(expr.left)!=="Identifier" || !["+=","-="].includes(spell(expr.operatorToken))) return false;
            const id=spell(expr.left), v=local(id);
            return id!==index && v && spell(v.type)==="int" && tag(expr.right)==="NumericLiteral";
        }
        if (!stable(expr) || !sdkUI(expr)) return false;
        if (/^libNtve_gf_CreateDialogItem(Image|Button|CheckBox|Label)$/.test(name)) {
            const parent=expr.arguments[0];
            if (call(parent)!=="DialogLastCreated" || !sdkUI(parent)) return false;
            const args=expr.arguments.slice(1).map(argument);
            // Per-seat journals provide the mutable operands. The initial
            // expressions run only during normal gameplay.
            if (name.endsWith("Label") && args[5]===null) args[5]="@caption";
            if (name.endsWith("Image")) {
                if (args[6]===null) args[6]="@artwork";
                if (args[9]===null) args[9]="@tint";
            }
            if (args.includes(null)) return false;
            if (name.endsWith("Label") && args[7]!=="false") return false;
            const mode=name.endsWith("Image") ? privateImage(stmt,args) : "";
            sites.push([name,args,expr.expression.pos,expr.end,stmt.end,mode,mode ? null : closedSetters(stmt,name,args)]);
            return true;
        }
        // Assignments, waits, aliases and unproven calls can invalidate the
        // array index or expose a second owner. Do not copy their behavior.
        return /^(DialogSet|DialogControlSet|DialogControlFade|libNtve_gf_SetDialogItem)/.test(name) &&
            keepsDialog(stmt);
    }
    for (const stmt of list.slice(list.indexOf(statement)+1)) {
        if (call(stmt.expression)==="DialogCreate" && sdkUI(stmt.expression)) break;
        if (!visit(stmt)) return null;
    }
    if (!sites.length) return null;
    const transfers=umsAliasTransfers(file,fn,aliases,{aliasEffects,tag,spell,call,sdkUI,defs,privateCallbacks,transferIndex});
    // A label already journals its caption from creation. A later worker
    // write cannot establish the initial value of any other property.
    for(const [index,write,label] of pendingAliases) {
        const effects=aliasEffects.get(write);
        if(!effects || [...effects].some(name=>!label || name!=="libNtve_gf_SetDialogItemText")) {
            sites[index][6]=null;
            pendingExits.delete(index);
        }
    }
    if(transfers) for(const [index,[list,writes]] of pendingExits)
        loopExits.push([sites[index],list,writes]);
    return transfers ? [owner,index,decl.end,spell(decl.type.size),sites,...transfers] : null;
}
