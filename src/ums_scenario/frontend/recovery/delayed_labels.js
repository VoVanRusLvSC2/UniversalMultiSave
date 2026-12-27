// Diagnosis accepts a wider set of cases. Projection requires a private
// dialog and literal constructor parameters outside the journaled caption.
function umsDelayedLabels(text, project=false) {
    const file=umsAnalysisFile("labels.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const empty=(n,name)=>call(n)===name && n.arguments.length===0;
    const start=n=>n.pos+text.slice(n.pos,n.end).search(/\S/);
    const result=[];
    const uses=new Map(), declared=new Set();
    if(project) for(const n of file.statements) {
        if(tag(n)==="VariableDeclaration" && n.name) uses.set(spell(n.name),[]);
    }
    function lastDirect(node,block) {
        while(node && node.parent!==block) node=node.parent;
        return node;
    }
    // A user helper may call more helpers. Follow their actual bodies, but
    // never assume that an unavailable library preserves the control cursor.
    const definitions=new Map();
    for(const n of file.statements) if(n.body && n.name) {
        const name=spell(n.name);
        definitions.set(name,definitions.has(name)?null:n.body);
    }
    const independent=new Set(["ActorSend","Point","Color","ColorWithAlpha","UnitFilter",
        "UnitGroup","UnitGroupCount","UnitGroupUnitFromEnd","UnitGetOwner","UnitGetPosition",
        "UnitKill","RegionEntireMap","TriggerEnable","TriggerCreate","WaterSetState",
        "SoundLink","SoundPlay","PlayerGroupAll","IntToText","StringExternal","Wait",
        ...["ActorLastCreated","CreateModelAtPoint","CreateActorAtPoint","SetFacing",
            "SetTintColor","SetHeight","SetScale","ModelSwap","UnitInRegion"].map(k=>"libNtve_gf_"+k)]);
    function safeHelper(root,active=new Set()) {
        const name=call(root);
        if(!name || active.has(name)) return false;
        if(!declared.has(name)) {
            // The async event handler owns a different execution frame.
            if(name==="TriggerExecute") return root.arguments.length===3 && spell(root.arguments[2])==="false";
            return independent.has(name);
        }
        const body=definitions.get(name);
        if(!body || active.size>=24) return false;
        const stack=[body];
        active.add(name);
        while(stack.length) {
            const n=stack.pop();
            if(tag(n)==="CallExpression" && !safeHelper(n,active)) return false;
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        active.delete(name);
        return true;
    }
    function projectLabel(list,i,field,label,targets) {
        const get=j=>list[j]?.expression;
        const ctor=get(i-1), image=get(i+1), show=get(i+2), style=get(i+4);
        const block=list[i].parent, fn=block.parent;
        if(fn.body!==block || !fn.name || !fn.parameters || fn.parameters.length!==2 ||
           !targets.length || label!==get(i+3) || tag(list[i+5])!=="ForStatement" ||
           call(image)!=="DialogSetImageVisible" || call(show)!=="DialogSetVisible" ||
           call(style)!=="libNtve_gf_SetDialogItemStyle" || style.arguments.length!==3 ||
           tag(style.arguments[1])!=="StringLiteral" || !empty(style.arguments[2],"PlayerGroupAll")) return;
        const literal=x=>tag(x)==="NumericLiteral" || (tag(x)==="PrefixUnaryExpression" &&
            /^-\d+(?:\.\d+)?$/.test(spell(x)));
        const stable=x=>literal(x) || ["TrueKeyword","FalseKeyword"].includes(tag(x)) ||
            (tag(x)==="Identifier" && /^c_anchor\w+$/.test(spell(x)) && !declared.has(spell(x)));
        const a=label.arguments;
        if(ctor.arguments.length!==6 || !ctor.arguments.every(stable) ||
           image.arguments.length!==2 || !stable(image.arguments[1]) ||
           show.arguments.length!==3 || !empty(show.arguments[1],"PlayerGroupAll") || !stable(show.arguments[2]) ||
           a.length!==10 || !a.every((x,j)=>[0,6,7].includes(j) || stable(x)) ||
           spell(a[8])!=="false" || call(a[7])!=="ColorWithAlpha" || !a[7].arguments.every(literal)) return;
        const deps=["DialogCreate","DialogLastCreated","DialogControlLastCreated","DialogDestroy",
            "ColorWithAlpha","StringToText","PlayerGroupAll","Wait",call(label),call(image),call(show),call(style)];
        const safe=new Set([...deps,"IntToText","StringExternal","DialogControlFadeTransparency",
            "libNtve_gf_SetDialogItemText","DialogControlSetPosition"]);
        if([...safe].some(name=>declared.has(name))) return;
        // A second phase can follow a world update or another long wait.
        // Require a closed inventory of implicit references in the callback.
        const actions=new Set(["libNtve_gf_SetDialogItemText","DialogControlFadeTransparency",
                               "DialogControlSetPosition"]);
        const pending=list.slice(i+5),calls=[],effects=[];
        targets=[];
        while(pending.length) {
            const n=pending.pop();
            if(tag(n)==="CallExpression") {
                calls.push(n);
                if(call(n)==="DialogControlLastCreated") {
                    const setter=n.parent, op=call(setter);
                    if(!actions.has(op) || setter.arguments[0]!==n || n.arguments.length ||
                       tag(setter.parent)!=="ExpressionStatement") return;
                    effects.push(op);
                    targets.push(n);
                }
            }
            sdk_utils.forEachChild(n,c=>{pending.push(c);});
        }
        if(!targets.length) return;
        targets.sort((a,b)=>a.pos-b.pos);
        const last=lastDirect(targets[targets.length-1],block);
        if(!last || !["ExpressionStatement","ForStatement"].includes(tag(last))) return;
        const setters=new Set(targets.map(n=>n.parent));
        for(const n of calls) {
            if(n.pos>=last.end || setters.has(n) || targets.includes(n)) continue;
            if(!safeHelper(n)) return;
        }
        // The caption is evaluated by the original constructor only.
        const stack=[a[6]];
        while(stack.length) {
            const n=stack.pop();
            if(tag(n)==="CallExpression" && !["StringExternal","IntToText","StringToText"].includes(call(n))) return;
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        let decl=0;
        for(const n of uses.get(field) || []) {
            const p=n.parent;
            if(n===get(i).left) continue;
            if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
               !p.initializer && !decl) { decl=p.end; continue; }
            if(tag(p)==="BinaryExpression" && p.left===n &&
               ["=","!=","=="].includes(spell(p.operatorToken)) && spell(p.right)==="c_invalidDialogId") continue;
            if(call(p)==="DialogDestroy" && p.arguments[0]===n) continue;
            return;
        }
        if(!decl || decl>=block.pos) return;
        const childArgs=a.slice(1).map((arg,j)=>j===5?'StringToText("")':spell(arg));
        result.push({field,decl,effects,callback:spell(fn.name),local:start(block)+1,
            capture:label.parent.end,release:last.end,targets:targets.map(n=>[start(n),n.end]),
            panel:spell(ctor),childArgs,style:spell(style.arguments[1]),image:spell(image.arguments[1]),
            visible:spell(show.arguments[2])});
    }
    function inspect(list,i) {
        const assign=list[i].expression;
        if(tag(assign)!=="BinaryExpression" || spell(assign.operatorToken)!=="=" ||
           tag(assign.left)!=="Identifier" || !empty(assign.right,"DialogLastCreated") ||
           call(list[i-1]?.expression)!=="DialogCreate") return;
        const field=spell(assign.left);
        let label=null, wait=null;
        const reads=[],targets=[];
        function statement(stmt,loop) {
            if(tag(stmt)!=="ExpressionStatement") return false;
            const e=stmt.expression;
            if(loop && tag(e)==="BinaryExpression" && tag(e.left)==="Identifier" &&
               spell(e.left)!==field && tag(e.right)==="NumericLiteral") return true;
            const name=call(e);
            if(!name) return false;
            const target=e.arguments[0];
            if(!label) {
                if(!target || !empty(target,"DialogLastCreated") && spell(target)!==field) return false;
                if(name==="libNtve_gf_CreateDialogItemLabel") label=e;
                else if(!["DialogSetImageVisible","DialogSetVisible"].includes(name)) return false;
                return true;
            }
            if(name==="Wait") { wait=e; return true; }
            if(!empty(target,"DialogControlLastCreated") ||
               !["libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemStyle",
                 "DialogControlFadeTransparency","DialogControlSetPosition"].includes(name)) return false;
            if(loop || wait) { reads.push([start(e),name,loop]); targets.push(target); }
            return true;
        }
        for(let j=i+1;j<list.length;j++) {
            const stmt=list[j];
            if(["ForStatement","WhileStatement","DoStatement"].includes(tag(stmt))) {
                const body=stmt.statement?.statements;
                if(!label || !body || !body.some(s=>call(s.expression)==="Wait")) break;
                const end=reads.length;
                if(!body.every(s=>statement(s,true))) { reads.length=end; targets.length=end; break; }
            } else if(!statement(stmt,false)) break;
        }
        if(project && reads.length && wait) projectLabel(list,i,field,label,targets);
        else if(reads.length && wait) result.push([field,start(label),reads]);
    }
    const pending=[file],blocks=[];
    while(pending.length) {
        const n=pending.pop();
        if(tag(n)==="Block") blocks.push(n);
        if(project && n.name && ["VariableDeclaration","ParameterDeclaration","FunctionDeclaration"].includes(tag(n)))
            declared.add(spell(n.name));
        if(project && tag(n)==="Identifier") uses.get(spell(n))?.push(n);
        sdk_utils.forEachChild(n,c=>{pending.push(c);});
    }
    for(const n of blocks) n.statements.forEach((s,i)=>inspect(n.statements,i));
    return JSON.stringify(result);
}
