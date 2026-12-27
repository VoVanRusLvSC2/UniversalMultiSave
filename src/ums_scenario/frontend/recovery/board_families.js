// Managed scalar and indexed boards share the runtime slot table. Every
// board argument must be a named family member or a dominated cursor read.
// Constructors are never rerun to recover title expressions or player names.
function umsBoardFamilies(text, signatures) {
    const file=umsAnalysisFile("boards.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? text.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const catalog=new Map(JSON.parse(signatures));
    const forbidden=new Set(), candidates=new Map(), cursors=[], creations=[], calls=[], uses=new Map();
    const actions=new Set(["BoardDestroy","BoardItemSetText","BoardItemSetTextColor",
        "BoardItemSetBackgroundColor","BoardItemSetFontSize","BoardItemSetIcon",
        "BoardSetState","BoardMinimizeSetState","BoardSetName","BoardSetAnchor"]);
    function valid(n) {
        const name=call(n);
        return catalog.get(name)===n.arguments.length && !forbidden.has(name);
    }
    const todo=[file];
    while(todo.length) {
        const n=todo.pop();
        sdk_utils.forEachChild(n,c=>{todo.push(c);});
        if(tag(n)==="Identifier") {
            const id=spell(n);
            if(!uses.has(id)) uses.set(id,[]);
            uses.get(id).push(n);
        }
        if(["VariableDeclaration","Parameter","ParameterDeclaration","FunctionDeclaration"].includes(tag(n))) {
            const name=spell(n.name);
            if(tag(n)!=="FunctionDeclaration" || n.body) forbidden.add(name);
        }
        if(tag(n)!=="CallExpression") continue;
        const name=call(n);
        if(name==="BoardCreate") creations.push(n);
        else if(name==="BoardLastCreated") cursors.push(n);
        else if(actions.has(name)) calls.push(n);
        else if(name.startsWith("Board") || name.includes("EventBoard") ||
                name==="libNtve_gf_ShowHideLeaderboard") return "[]";
    }
    if(!creations.length || forbidden.has("c_boardNone")) return "[]";
    const bound=new Set(), regions=[];
    for(const ctor of creations) {
        const stmt=ctor.parent, body=stmt.parent?.statements;
        if(!body || tag(stmt)!=="ExpressionStatement" || !valid(ctor)) return "[]";
        const at=body.indexOf(stmt);
        let pos=at+1;
        const minimize=body[pos]?.expression;
        if(call(minimize)==="BoardMinimizeSetState" && call(minimize.arguments[0])==="BoardLastCreated") pos++;
        const assign=body[pos]?.expression;
        if(tag(assign)!=="BinaryExpression" || spell(assign.operatorToken)!=="=" ||
           call(assign.right)!=="BoardLastCreated" || tag(body[pos])!=="ExpressionStatement") return "[]";
        const ref=umsWindowAddress(assign.left,tag,spell);
        if(!ref?.stable || ref.path.includes(".")) return "[]";
        const name=ref.path.split("[")[0];
        if(candidates.has(name)) return "[]";
        candidates.set(name,{path:ref.path,binding:assign});
        bound.add(assign.right);
        regions.push({body,at,end:pos});
    }
    if(![...candidates.values()].some(entry=>entry.path.endsWith("[]"))) return "[]";
    const known=new Set();
    for(const [name,entry] of candidates) {
        let declared=false, releases=0;
        for(const n of uses.get(name)||[]) {
            if(tag(n.parent)==="VariableDeclaration" && n.parent.name===n && n.parent.parent===file &&
               !declared && !n.parent.initializer) {
                if(entry.path===name ? spell(n.parent.type)!=="int" : !/^int\[\d+\]$/.test(spell(n.parent.type))) return "[]";
                declared=true;
                continue;
            }
            const ref=entry.path===name?n:n.parent;
            if(ref!==n && (tag(ref)!=="ElementAccessExpression" || ref.expression!==n)) return "[]";
            const p=ref.parent;
            if(p===entry.binding && p.left===ref) continue;
            if(tag(p)==="BinaryExpression" && p.left===ref && spell(p.operatorToken)==="=" &&
               spell(p.right)==="c_boardNone" && tag(p.parent)==="ExpressionStatement") continue;
            if(!actions.has(call(p)) || p.arguments[0]!==ref) return "[]";
            if(call(p)==="BoardDestroy") {
                if(!umsWindowAddress(ref,tag,spell)?.stable || tag(p.parent)!=="ExpressionStatement") return "[]";
                releases++;
            }
            known.add(ref);
        }
        if(!declared || !releases) return "[]";
    }
    for(const cursor of cursors) {
        if(!valid(cursor)) return "[]";
        if(bound.has(cursor)) continue;
        const use=cursor.parent;
        if(!actions.has(call(use)) || call(use)==="BoardDestroy" || use.arguments[0]!==cursor) return "[]";
        let found=false;
        for(const region of regions) {
            let item=use;
            while(item && item.parent?.statements!==region.body) item=item.parent;
            if(!item) continue;
            const at=region.body.indexOf(item);
            if(at<=region.at) continue;
            region.end=Math.max(region.end,at);
            found=true;
            break;
        }
        if(!found) return "[]";
        known.add(cursor);
    }
    for(const op of calls) {
        if(!valid(op) || !known.has(op.arguments[0]) || tag(op.parent)!=="ExpressionStatement") return "[]";
    }
    for(const {body,at,end} of regions) {
        for(let i=at;i<=end;i++) {
            if(!umsEveryNode(body[i],n=>{
                if(tag(n)!=="CallExpression") return true;
                if(n!==body[at].expression && ["BoardCreate","BoardDestroy"].includes(call(n))) return false;
                return valid(n);
            })) return "[]";
        }
    }
    return JSON.stringify([...candidates.values()].map(item=>item.path));
}
