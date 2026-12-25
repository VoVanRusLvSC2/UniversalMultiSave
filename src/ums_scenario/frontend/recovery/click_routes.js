// Record direct comparisons, not arbitrary reads of the event cursor.
// The compiler must separately prove that the callback has a fixed owner.
function umsClickRoutes({tag,spell,call,defs,hiddenCalls,localNames,containingFunction}) {
    const listeners=[], comparisons=[];
    const builtin=name=>!defs.has(name) && !hiddenCalls.has(name);
    function observe(n) {
        if (call(n)==="TriggerAddEventDialogControl") {
            const [owner,seat,target,event]=n.arguments;
            if(n.arguments.length===4 && tag(owner)==="Identifier" && !localNames.has(spell(owner)) &&
               [seat,target,event].every(a=>tag(a)==="Identifier" && builtin(spell(a))) &&
               spell(seat)==="c_playerAny" && spell(target)==="c_invalidDialogControlId" &&
               spell(event)==="c_triggerControlEventTypeClick" && builtin(call(n))) listeners.push(spell(owner));
        }
        if(call(n)!=="EventDialogControl" || !builtin(call(n)) || n.arguments.length) return;
        const test=n.parent;
        if(tag(test)!=="BinaryExpression" || test.left!==n || spell(test.operatorToken)!=="==") return;
        let field=test.right, slot="";
        if(tag(field)==="ElementAccessExpression") {
            if(tag(field.argumentExpression)!=="NumericLiteral") return;
            slot=spell(field.argumentExpression);
            if(!/^(0|[1-9][0-9]{0,5})$/.test(slot)) return;
            field=field.expression;
        }
        const names=[];
        while(tag(field)==="PropertyAccessExpression") {
            names.unshift(spell(field.name));
            field=field.expression;
        }
        if(tag(field)!=="Identifier" || localNames.has(spell(field))) return;
        names.unshift(spell(field));
        comparisons.push([containingFunction(n),names.join("."),slot]);
    }
    return {observe,listeners,comparisons};
}
