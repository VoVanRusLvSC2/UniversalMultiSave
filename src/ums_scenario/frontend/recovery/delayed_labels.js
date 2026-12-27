// Locate implicit label references across a suspension. This is diagnostic
// evidence, not permission to replay the surrounding gameplay statements.
function umsDelayedLabels(text) {
    const file=umsAnalysisFile("labels.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const empty=(n,name)=>call(n)===name && n.arguments.length===0;
    const start=n=>n.pos+text.slice(n.pos,n.end).search(/\S/);
    const result=[];
    function inspect(list,i) {
        const assign=list[i].expression;
        if(tag(assign)!=="BinaryExpression" || spell(assign.operatorToken)!=="=" ||
           tag(assign.left)!=="Identifier" || !empty(assign.right,"DialogLastCreated") ||
           call(list[i-1]?.expression)!=="DialogCreate") return;
        const field=spell(assign.left);
        let label=null, wait=null;
        const reads=[];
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
            if(loop || wait) reads.push([start(e),name,loop]);
            return true;
        }
        for(let j=i+1;j<list.length;j++) {
            const stmt=list[j];
            if(["ForStatement","WhileStatement","DoStatement"].includes(tag(stmt))) {
                const body=stmt.statement?.statements;
                if(!label || !body || !body.some(s=>call(s.expression)==="Wait")) break;
                const end=reads.length;
                if(!body.every(s=>statement(s,true))) { reads.length=end; break; }
            } else if(!statement(stmt,false)) break;
        }
        if(reads.length && wait) result.push([field,start(label),reads]);
    }
    const pending=[file];
    while(pending.length) {
        const n=pending.pop();
        if(tag(n)==="Block") n.statements.forEach((s,i)=>inspect(n.statements,i));
        sdk_utils.forEachChild(n,c=>{pending.push(c);});
    }
    return JSON.stringify(result);
}
