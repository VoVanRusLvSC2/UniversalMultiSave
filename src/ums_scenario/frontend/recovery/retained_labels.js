// Retained controls are hidden before replacement. Prove that no second
// visible instance can be orphaned, including by the first callback.
function umsRetainedLabels(file, sites, {tag,spell,call,defs,hiddenCalls,strings,referenced,
        scalarGlobals,localNames,hides,sdkUI}) {
    const groups=new Map();
    const direct=s=>tag(s)==="ExpressionStatement" ? s.expression : null;
    const native=(n,id,count)=>call(n)===id && n.arguments.length===count &&
        !hiddenCalls.has(id) && !defs.has(id);
    const global=n=>tag(n)==="Identifier" && scalarGlobals.has(spell(n)) && !localNames.has(spell(n));
    const key=n=>tag(n)==="StringLiteral";
    for(const [index,n,maker] of sites) {
        if(!global(n.left) || call(maker)!=="libNtve_gf_CreateDialogItemLabel" || !sdkUI(maker)) continue;
        const id=spell(n.left), args=maker.arguments;
        if(args.length!==10 || !global(args[0]) || !native(args[6],"StringExternal",1) ||
           !key(args[6].arguments[0]) || tag(args[8])!=="FalseKeyword" ||
           !native(args[7],"ColorWithAlpha",4) ||
           ![args[1],args[2],args[4],args[5],args[9],...args[7].arguments].every(a=>tag(a)==="NumericLiteral") ||
           !/^c_anchor\w+$/.test(spell(args[3])) || hiddenCalls.has(spell(args[3]))) continue;
        const statements=n.parent.parent?.statements, at=statements?.indexOf(n.parent);
        if(!at || at<1 || direct(statements[at-1])!==maker || direct(n.parent)!==n) continue;
        const prev=direct(statements[at-2]);
        const retire=hides.has(call(prev)) && prev.arguments.length===1 && spell(prev.arguments[0])===id;
        if(at!==(retire?2:1)) continue;
        if(!groups.has(id)) groups.set(id,[]);
        groups.get(id).push({index,n,retire,helper:retire?call(prev):"",tail:statements.slice(at+1),
            layout:JSON.stringify(args.map((a,i)=>i===6?"":spell(a))),parent:spell(args[0])});
    }
    const result=[];
    for(const [id,rows] of groups) {
        const first=rows.filter(r=>!r.retire);
        if(rows.length<2 || first.length!==1 || rows.some(r=>r.layout!==first[0].layout)) continue;
        const sequence=umsPublicationSequence(file,rows,{tag,spell,call,defs,strings,referenced,native,direct});
        if(sequence) result.push([id,first[0].parent,sequence,rows.map(r=>r.index),
            [...new Set(rows.map(r=>r.helper).filter(Boolean))]]);
    }
    return result;
}

// A sequence of callbacks owns one field. Prove a single entry and one
// successor per step. Check all handle uses together, including callbacks
// outside the sequence, before permitting a replacement without history.
function umsPublicationSequence(file, rows, {tag,spell,call,defs,strings,referenced,native,direct}) {
    const byHandle=new Map(), transitions=new Set(), allowed=new Set();
    const literalReturn=s=>tag(s)==="ReturnStatement" && tag(s.expression)==="TrueKeyword";
    const toggle=(e,state)=>native(e,"TriggerEnable",2) && tag(e.arguments[1])===state+"Keyword";
    const pureCalls=new Map([["PlayerGetPropertyInt",2],["TechTreeUnitCount",3],["EventPlayer",0],["BankValueGetAsFlag",3]]);
    function readOnly(n) {
        if(tag(n)==="BinaryExpression") return ["==","!=",">=","<=",">","<","&&","||"].includes(spell(n.operatorToken));
        if(tag(n)==="CallExpression") return pureCalls.has(call(n)) && native(n,call(n),pureCalls.get(call(n)));
        return !["PostfixUnaryExpression","PrefixUnaryExpression"].includes(tag(n)) || spell(n).startsWith("!");
    }
    let initial="";
    for(const row of rows) {
        const block=row.n.parent.parent, branch=block.parent, fn=branch.parent?.parent;
        if(tag(branch)!=="IfStatement" || branch.thenStatement!==block || branch.elseStatement ||
                tag(fn)!=="FunctionDeclaration" || !umsEveryNode(branch.expression,readOnly)) return;
        const body=fn.body.statements, guard=body[0];
        if(body.length!==3 || body[1]!==branch || !literalReturn(body[2]) ||
           tag(guard)!=="IfStatement" || guard.elseStatement ||
           guard.thenStatement.statements?.length!==1 || !literalReturn(guard.thenStatement.statements[0]) ||
           fn.parameters.length!==2 || spell(guard.expression).replace(/\s/g,"")!=="!"+spell(fn.parameters[1].name)) return;
        const name=spell(fn.name), creation=strings.get(name)?.parent;
        if(defs.get(name)!==fn || referenced.has(name) || !native(creation,"TriggerCreate",1) ||
           tag(creation.parent)!=="BinaryExpression" || creation.parent.right!==creation ||
           tag(creation.parent.left)!=="Identifier" || spell(creation.parent.operatorToken)!=="=") return;
        const handle=spell(creation.parent.left);
        if(byHandle.has(handle)) return;
        allowed.add(creation.parent.left);
        const statements=creation.parent.parent?.parent?.statements;
        if(!statements || direct(statements[0])!==creation.parent || statements.length!==(row.retire?3:2)) return;
        if(row.retire) {
            const disable=direct(statements[1]);
            if(!toggle(disable,"False") || spell(disable.arguments[0])!==handle) return;
        } else {
            if(initial) return;
            initial=handle;
        }
        const registration=direct(statements[statements.length-1]);
        if(!native(registration,"TriggerAddEventPlayerPropChange",3) || spell(registration.arguments[0])!==handle) return;
        allowed.add(registration.arguments[0]);
        let disabled=false, successor="";
        for(const s of row.tail) {
            const e=direct(s);
            if(!disabled && toggle(e,"False") && native(e.arguments[0],"TriggerGetCurrent",0)) {
                disabled=true;
            } else if(disabled && !successor && toggle(e,"True") && tag(e.arguments[0])==="Identifier") {
                successor=spell(e.arguments[0]);
                transitions.add(e);
            } else if(disabled || !native(e,"DialogSetVisible",3) || spell(e.arguments[0])!==row.parent ||
                      tag(e.arguments[1])!=="Identifier" ||
                      !["TrueKeyword","FalseKeyword"].includes(tag(e.arguments[2]))) return;
        }
        if(!disabled) return;
        byHandle.set(handle,{name,successor});
    }
    const ordered=[], seen=new Set();
    for(let id=initial;id;) {
        if(seen.has(id) || !byHandle.has(id)) return;
        seen.add(id);
        const step=byHandle.get(id);
        ordered.push([step.name,id]);
        id=step.successor;
    }
    if(seen.size!==rows.length) return;
    if(umsEveryNode(file,n=>{
        if(tag(n)!=="Identifier" || !seen.has(spell(n)) || allowed.has(n)) return true;
        const p=n.parent;
        if(tag(p)==="VariableDeclaration") return p.name===n && p.parent===file &&
                spell(p.type)==="trigger" && !p.initializer;
        return (transitions.has(p) || toggle(p,"False")) && p.arguments[0]===n;
    })) return ordered;
}
