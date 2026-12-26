// A startup routine can stage several controls in locals, then position all
// of them against the last anonymous image. Keep the original creation order.
function umsLayoutGroups(body,locals,chain,decl,output,runs,{tag,spell,call,sdkUI,stockType,safeArguments,defs,hiddenCalls}) {
    const direct=(i)=>tag(body[i])==="ExpressionStatement" ? body[i].expression : null;
    const native=(node,id)=>call(node)===id && sdkUI(node);
    const cursor=n=>native(n,"DialogControlLastCreated");
    const claim=n=>tag(n)==="BinaryExpression" && tag(n.operatorToken)==="EqualsToken" &&
        cursor(n.right);
    function creator(n) {
        if(!["c_triggerControlTypeImage","c_triggerControlTypeLabel"].includes(stockType(n)) ||
           !native(n.arguments[0],"DialogLastCreated") || !safeArguments(n.arguments)) return false;
        // A helper can mutate a published field without borrowing LastCreated.
        // Published aliases are interchangeable with locals only across pure reads.
        const stack=[...n.arguments];
        while(stack.length) {
            const node=stack.pop();
            if(tag(node)==="CallExpression" && defs.has(call(node))) return false;
            if(tag(node)==="BinaryExpression" && !["+", "-", "*", "/"].includes(spell(node.operatorToken)))
                return false;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        return true;
    }
    const all=n=>call(n)==="PlayerGroupAll" && !n.arguments.length &&
        !defs.has("PlayerGroupAll") && !hiddenCalls.has("PlayerGroupAll");
    function placement(n,named=false) {
        if(!native(n,"DialogControlSetPositionRelative")) return false;
        const [item,players,anchor,ref,relative,x,y]=n.arguments;
        return (named ? scalar(item) : tag(item)==="Identifier" && locals.has(spell(item))) &&
            cursor(ref) && all(players) &&
            [anchor,relative,x,y].every(a=>["Identifier","NumericLiteral"].includes(tag(a)));
    }
    const priority=n=>native(n,"libNtve_gf_SetDialogItemRenderPriority") && cursor(n.arguments[0]) &&
        tag(n.arguments[1])==="NumericLiteral" && all(n.arguments[2]);
    const scalar=node=>/^gv_\w+(?:\.\w+)*$/.test(spell(node)) && !locals.has(spell(node).split(".")[0]);
    // Re-analyze the gameplay source independently. A scalar sibling may
    // have been named by the author or projected by an earlier AST pass.
    function published(at) {
        const host=direct(at);
        if(!claim(host) || !scalar(host.left) || !creator(direct(at-1))) return;
        const names=new Set();
        for(let i=at+1;placement(direct(i),true);i++) {
            const field=spell(direct(i).arguments[0]);
            if(names.has(field) || field===spell(host.left)) return;
            names.add(field);
        }
        if(names.size<2) return;
        const members=[];
        let i=at-1;
        while(names.size) {
            const slot=direct(--i);
            if(!claim(slot) || !names.delete(spell(slot.left))) return;
            members.push(spell(slot.left));
            if(priority(direct(--i))) i--;
            if(!creator(direct(i))) return;
        }
        runs.push([spell(host.left),members.reverse()]);
    }
    function group(at) {
        const host=direct(at);
        if(!creator(host) || stockType(host)!=="c_triggerControlTypeImage") return;
        const targets=new Map();
        for(let i=at+1;placement(direct(i));i++) {
            const item=direct(i).arguments[0], id=spell(item);
            if(targets.has(id)) return;
            targets.set(id,item);
        }
        if(targets.size<2) return;
        const parts=[], fields=new Set();
        let i=at;
        while(targets.size) {
            let slot=direct(--i), field="";
            if(!claim(slot)) return;
            if(tag(slot.left)==="PropertyAccessExpression" || !locals.has(spell(slot.left))) {
                field=spell(slot.left);
                if(!/^gv_\w+(?:\.\w+)*$/.test(field) || fields.has(field) ||
                   locals.has(field.split(".")[0])) return;
                fields.add(field);
                slot=direct(--i);
                if(priority(slot)) slot=direct(--i);
            }
            if(!claim(slot) || tag(slot.left)!=="Identifier") return;
            if(priority(direct(--i))) i--;
            if(!creator(direct(i))) return;
            const id=spell(slot.left), target=targets.get(id);
            if(!target) return;
            // Do not discard an escaping scratch value. Its next assignment
            // must dominate all later uses, even if the local is reused.
            const local=locals.get(id);
            if(local.decl.pos>=slot.pos) return;
            const next=local.uses.filter(n=>n.pos>slot.pos && n!==target).sort((a,b)=>a.pos-b.pos)[0];
            if(next && (next.pos<target.pos || !claim(next.parent) || next.parent.left!==next ||
                next.parent.parent.parent!==body[at].parent)) return;
            parts.push([id,field,slot.left.pos,slot.parent.end,target.pos]);
            targets.delete(id);
        }
        if(fields.size && decl<body[i].pos) output.push({chain,decl,stop:body[at].end,parts});
    }
    for(let i=1;i<body.length;i++) {
        if(placement(direct(i))) group(i-1);
        else if(placement(direct(i),true)) published(i-1);
    }
}
