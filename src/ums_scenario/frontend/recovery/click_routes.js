// Record direct comparisons, not arbitrary reads of the event cursor.
// The compiler must separately prove that the callback has a fixed owner.
function umsClickRoutes({tag,spell,call,defs,hiddenCalls,localNames,containingFunction}) {
    const subscriptions=new Map();
    const listeners=[], pointer=[], selectionChanged=[], checked=[], comparisons=[], selections=[], indexed=[], reversed=[], excluded=[];
    // Keep the entire operand so packed-script verification can distinguish
    // a player index from an unrelated slot in the same declaration.
    function indexedComparison(test,reverse=false,output=indexed) {
        const operand=reverse ? test.left : test.right;
        let root=operand, axes=0;
        while(tag(root)==="PropertyAccessExpression" || tag(root)==="ElementAccessExpression") {
            if(tag(root)==="ElementAccessExpression") {
                const a=root.argumentExpression;
                if(!["Identifier","NumericLiteral"].includes(tag(a)) &&
                   !(["EventPlayer","IntLoopCurrent","IntLoopCurrentDeprecated"].includes(call(a)) && builtin(call(a)) && !a.arguments.length)) return;
                axes++;
            }
            root=root.expression;
        }
        // Scalar equality has its own collector. Inequality must also cover scalar fields.
        if((!axes && !reverse && output!==excluded) || tag(root)!=="Identifier" || localNames.has(spell(root))) return;
        (reverse ? reversed : output).push([containingFunction(test), spell(operand)]);
    }
    const builtin=name=>!defs.has(name) && !hiddenCalls.has(name);
    // A predicate may read the click cursor on behalf of its caller.
    // Keep only a single synchronous call site and a value-only body.
    function predicates(file) {
        const candidates=new Map();
        for(const [name] of indexed) {
            const fn=defs.get(name);
            if(!fn || hiddenCalls.has(name) || spell(fn.type)!=="bool" ||
               fn.parameters.length!==1 || spell(fn.parameters[0].type)!=="int") continue;
            const stack=[fn.body];
            let safe=true;
            while(stack.length && safe) {
                const node=stack.pop();
                if(tag(node)==="CallExpression" && call(node)!=="EventDialogControl") safe=false;
                if(["WhileStatement","ForStatement","DoStatement","ExpressionStatement"].includes(tag(node))) safe=false;
                sdk_utils.forEachChild(node,c=>{stack.push(c);});
            }
            if(safe) candidates.set(name,[]);
        }
        if(!candidates.size) return [];
        const stack=[file];
        while(stack.length) {
            const node=stack.pop();
            if(tag(node)==="Identifier" && candidates.has(spell(node))) {
                const name=spell(node), p=node.parent;
                if(tag(p)!=="FunctionDeclaration" || p.name!==node) {
                    if(call(p)!==name || p.expression!==node || p.arguments.length!==1) candidates.delete(name);
                    else {
                        const arg=p.arguments[0];
                        if(!["NumericLiteral","Identifier"].includes(tag(arg)) &&
                           !(["IntLoopCurrent","IntLoopCurrentDeprecated","EventPlayer"].includes(call(arg)) &&
                             builtin(call(arg)) && !arg.arguments.length)) candidates.delete(name);
                        else candidates.get(name).push([containingFunction(p),spell(arg)]);
                    }
                }
            }
            if(tag(node)==="StringLiteral") candidates.delete(spell(node).slice(1,-1));
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        return [...candidates].filter(([,sites])=>sites.length===1)
            .map(([name,sites])=>[name,spell(defs.get(name).parameters[0].name),...sites[0]]);
    }
    function nextToCreation(n,owner) {
        const row=n.parent, list=row?.parent?.statements;
        if(!list || tag(row)!=="ExpressionStatement" || row.expression!==n) return false;
        for(let i=list.indexOf(row)-1;i>=0;i--) {
            const prev=list[i];
            if(tag(prev)!=="ExpressionStatement") return false;
            const e=prev.expression;
            if(call(e)==="TriggerAddEventDialogControl" && e.arguments.length===4 &&
               spell(e.arguments[0])===owner) continue;
            return tag(e)==="BinaryExpression" && spell(e.operatorToken)==="=" &&
                tag(e.left)==="Identifier" && spell(e.left)===owner &&
                call(e.right)==="TriggerCreate" && builtin("TriggerCreate") &&
                e.right.arguments.length===1 && tag(e.right.arguments[0])==="StringLiteral";
        }
        return false;
    }
    function observe(n) {
        if (call(n)==="TriggerAddEventDialogControl") {
            const [owner,seat,target,event]=n.arguments;
            if(owner && tag(owner)==="Identifier") {
                const name=spell(owner);
                subscriptions.set(name,(subscriptions.get(name)||0)+1);
            }
            if(n.arguments.length===4 && tag(owner)==="Identifier" && !localNames.has(spell(owner)) &&
               [seat,target,event].every(a=>tag(a)==="Identifier" && builtin(spell(a))) &&
               spell(seat)==="c_playerAny" && spell(target)==="c_invalidDialogControlId" &&
               builtin(call(n))) {
                for(const kind of ["Click","MouseEnter","MouseExit"])
                    if(spell(event)==="c_triggerControlEventType"+kind) pointer.push([spell(owner),kind]);
                if(spell(event)==="c_triggerControlEventTypeClick") listeners.push(spell(owner));
                if(spell(event)==="c_triggerControlEventTypeSelectionChanged") selectionChanged.push(spell(owner));
                if(spell(event)==="c_triggerControlEventTypeChecked") checked.push(spell(owner));
            }
            // Preserve a wildcard control subscription scoped to an active
            // player ordinal. Startup and packed checks independently verify
            // the complete ordered roster and the captured player values.
            if(n.arguments.length===4 && tag(owner)==="Identifier" && !localNames.has(spell(owner)) &&
               builtin(call(n)) && call(seat)==="PlayerGroupPlayer" && builtin(call(seat)) &&
               seat.arguments.length===2 && call(seat.arguments[0])==="PlayerGroupActive" &&
               !seat.arguments[0].arguments.length && builtin("PlayerGroupActive") &&
               tag(seat.arguments[1])==="NumericLiteral" && /^[1-9][0-9]*$/.test(spell(seat.arguments[1])) &&
               [target,event].every(a=>tag(a)==="Identifier" && builtin(spell(a))) &&
               spell(target)==="c_invalidDialogControlId" && spell(event)==="c_triggerControlEventTypeClick" &&
               nextToCreation(n,spell(owner)))
                pointer.push([spell(owner),"ActiveClick:"+n.pos+":"+spell(seat.arguments[1])]);
        }
        if(call(n)!=="EventDialogControl" || !builtin(call(n)) || n.arguments.length) return;
        const test=n.parent;
        if(tag(test)!=="BinaryExpression") return;
        if(spell(test.operatorToken)==="!=" && test.left===n) {
            indexedComparison(test,false,excluded);
            return;
        }
        if(spell(test.operatorToken)!=="==") return;
        if(test.right===n) {indexedComparison(test,true);return;}
        if(test.left!==n) return;
        indexedComparison(test);
        let field=test.right, slot="", selection;
        if(tag(field)==="ElementAccessExpression") {
            slot=spell(field.argumentExpression);
            if(tag(field.argumentExpression)==="Identifier") {
                let cond=test;
                while(tag(cond.parent)==="ParenthesizedExpression") cond=cond.parent;
                const branch=cond.parent, block=branch.parent;
                if(tag(branch)!=="IfStatement" || branch.expression!==cond || branch.elseStatement ||
                   tag(block)!=="Block" || block.statements.length!==1 ||
                   tag(branch.thenStatement)!=="Block" || branch.thenStatement.statements.length!==1) return;
                const assign=branch.thenStatement.statements[0].expression;
                if(tag(assign)!=="BinaryExpression" || spell(assign.operatorToken)!=="=" ||
                   tag(assign.left)!=="Identifier" || spell(assign.left)===slot ||
                   tag(assign.right)!=="Identifier" || spell(assign.right)!==slot) return;
                const bounds=umsCellRange(field,{tag,spell,readBlock:block,indexRead:assign.right});
                if(!bounds || bounds[0]>bounds[1]) return;
                const check=block.parent.condition;
                selection=[slot,spell(assign.left),...bounds,spell(check.operatorToken),spell(check.right)];
            } else if(tag(field.argumentExpression)!=="NumericLiteral" || !/^(0|[1-9][0-9]{0,5})$/.test(slot)) return;
            field=field.expression;
        }
        const names=[];
        while(tag(field)==="PropertyAccessExpression") {
            names.unshift(spell(field.name));
            field=field.expression;
        }
        if(tag(field)!=="Identifier" || localNames.has(spell(field))) return;
        names.unshift(spell(field));
        if(selection) {selections.push([containingFunction(n),names.join("."),...selection]);return;}
        comparisons.push([containingFunction(n),names.join("."),slot]);
    }
    return {observe,predicates,checked,selectionChanged,pointer,subscriptions,listeners,comparisons,selections,indexed,reversed,excluded};
}
