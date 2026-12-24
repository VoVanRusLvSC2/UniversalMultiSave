// A private timed panel has no global variable. Recover the exact constructor
// inputs and the last rendered pose, not the next loop iteration's counters.
function umsMotionPanel(source) {
    const file=umsAnalysisFile("motion.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const vars=new Map(), required=new Map(), setup=[], frame=[], snapshot=[], updates=[];
    const block=file.statements[0]?.body?.statements;
    if (!block) return "";
    let i=0;
    while (tag(block[i])==="VariableDeclaration") {
        const d=block[i++];
        // A replay must not re-evaluate a declaration with hidden effects.
        if (d.initializer || vars.has(spell(d.name))) return "";
        vars.set(spell(d.name),spell(d.type));
    }
    // Private TriggerCreate wrappers copy their arguments from globals once.
    // Keep these statements on initial entry only. Never replay a mailbox read.
    const entry=[];
    while (tag(block[i])==="ExpressionStatement" && tag(block[i].expression)==="BinaryExpression") {
        const e=block[i].expression;
        if (spell(e.operatorToken)!=="=" || !vars.has(spell(e.left)) ||
            !["Identifier","NumericLiteral","StringLiteral"].includes(tag(e.right))) return "";
        entry.push(spell(block[i++]));
    }
    const start=block[i]?.expression;
    if (tag(block[i])!=="ExpressionStatement" || call(start)!=="DialogCreate" || start.arguments.length!==6) return "";
    function stable(n) {
        if (["StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))) return true;
        if (tag(n)==="Identifier") {
            const id=spell(n), type=vars.get(id);
            if (!type) return /^c_(anchor|triggerImageType|triggerBlendMode)[A-Za-z]+$/.test(id);
            if (!["int","fixed","string","color","bool","text"].includes(type)) return false;
            required.set(id,type);
            return true;
        }
        if (tag(n)==="ParenthesizedExpression") return stable(n.expression);
        if (tag(n)==="PrefixUnaryExpression") return /^-\d+(?:\.\d+)?$/.test(spell(n));
        if (tag(n)==="BinaryExpression") return spell(n.operatorToken)==="+" && stable(n.left) && stable(n.right);
        if (call(n)==="StringExternal") return n.arguments.length===1 && tag(n.arguments[0])==="StringLiteral";
        return ["PlayerGroupAll","Color","ColorWithAlpha","StringToText"].includes(call(n)) &&
            n.arguments.every(stable);
    }
    if (!start.arguments.every(stable)) return "";
    setup.push("uwMotion48Panel=UMSW48_BeginMotion(UMSL47_"+spell(start)+");");
    setup.push('uwMotion48Generation=UMSL47_Epoch("UMS47.DG."+IntToString(uwMotion48Panel));');
    i++;
    let child=false, children=0;
    const arity=new Map([["DialogSetImageVisible",2],["DialogSetVisible",3],
        ["libNtve_gf_CreateDialogItemImage",12],["libNtve_gf_CreateDialogItemLabel",10],
        ["libNtve_gf_SetDialogItemStyle",3],["DialogControlFadeTransparency",4],
        ["libNtve_gf_SetDialogItemDesaturated",3],["libNtve_gf_SetDialogItemDesaturationColor",3]]);
    while (tag(block[i])==="ExpressionStatement" && call(block[i].expression)!=="Wait") {
        const e=block[i++].expression, name=call(e);
        if (!arity.has(name) || e.arguments.length!==arity.get(name)) return "";
        const args=e.arguments;
        const make=name.startsWith("libNtve_gf_CreateDialogItem");
        const item=name.startsWith("libNtve_gf_Set") || name==="DialogControlFadeTransparency";
        if ((item && !child) || spell(args[0])!==(item?"DialogControlLastCreated()":"DialogLastCreated()") ||
            !args.slice(1).every(stable)) return "";
        if (name==="DialogControlFadeTransparency" && !["0","0.0"].includes(spell(args[2]))) return "";
        setup.push(name+"("+(item?"uwMotion48Image":"uwMotion48Panel")+", "+args.slice(1).map(spell).join(", ")+");");
        if (make) {
            setup.push("uwMotion48Image=UMSL47_DialogControlLastCreated();");
            child=true;
            children++;
        }
    }
    const loop=block[i++];
    if (spell(block[i])==='DataTableSetBool(true,"UMS.ui.retired."+IntToString(DialogLastCreated()),true);') i++;
    const drop=block[i++]?.expression;
    if (!child || tag(block[i-1])!=="ExpressionStatement" || call(drop)!=="UMSL47_DialogDestroy" ||
        drop.arguments.length!==1 || spell(drop.arguments[0])!=="DialogLastCreated()" ||
        tag(block[i])!=="ReturnStatement" || spell(block[i].expression)!=="true" || i+1!==block.length) return "";
    // A one-shot notice uses the scheduler's remaining delay. Never read the
    // mutable wrapper arguments again when reconstructing its caption.
    if (tag(loop)==="ExpressionStatement" && call(loop.expression)==="Wait") {
        const args=loop.expression.arguments;
        if (args.length!==2 || !["c_timeGame","c_timeReal"].includes(spell(args[1])) ||
            !(tag(args[0])==="NumericLiteral" || ["int","fixed"].includes(vars.get(spell(args[0]))))) return "";
        const code=[...entry,...setup,spell(loop),"UMSW48_ReleaseMotion(uwMotion48Panel,uwMotion48Generation);","return true;"];
        return JSON.stringify({code,replay:setup,inputs:[...required],pose:[]});
    }
    if (tag(loop)!=="WhileStatement" || children!==1) return "";
    const pending=[loop.expression];
    while (pending.length) {
        const n=pending.pop();
        if (!["NumericLiteral","Identifier","BinaryExpression","ParenthesizedExpression"].includes(tag(n))
            && !tag(n).endsWith("Token")) return "";
        if (tag(n)==="Identifier" && vars.get(spell(n))!=="int") return "";
        if (tag(n)==="BinaryExpression" &&
            !["<",">","<=",">=","!=","==","&&","||"].includes(spell(n.operatorToken))) return "";
        sdk_utils.forEachChild(n,c=>{pending.push(c);});
    }
    const body=loop.statement.statements;
    if (!body?.length || body.some(n=>tag(n)!=="ExpressionStatement")) return "";
    const wait=body[body.length-1].expression;
    if (call(wait)!=="Wait" || wait.arguments.length!==2 || tag(wait.arguments[0])!=="NumericLiteral" ||
        !["c_timeGame","c_timeReal"].includes(spell(wait.arguments[1]))) return "";
    const pose=new Map();
    for (const stmt of body.slice(0,-1)) {
        const e=stmt.expression;
        if (tag(e)==="BinaryExpression" && ["+=","-="].includes(spell(e.operatorToken))) {
            if (!pose.has(spell(e.left)) || !(tag(e.right)==="NumericLiteral" || vars.get(spell(e.right))==="int")) return "";
            updates.push(spell(stmt));
            continue;
        }
        const name=call(e), pos=name==="DialogControlSetPosition";
        if (updates.length || (!pos && name!=="libNtve_gf_SetDialogItemRotation")) return "";
        if (e.arguments.length!==(pos?5:3) || spell(e.arguments[0])!=="DialogControlLastCreated()") return "";
        const args=e.arguments.map(spell);
        args[0]="uwMotion48Image";
        for (let j=1;j<args.length;j++) {
            if ((pos && j>=3) || (!pos && j===1)) {
                if (vars.get(args[j])!=="int" || required.has(args[j])) return "";
                if (!pose.has(args[j])) pose.set(args[j],"uwMotion48Pose"+pose.size);
                args[j]=pose.get(args[j]);
            } else if (!stable(e.arguments[j])) return "";
        }
        frame.push(name+"("+args.join(", ")+");");
    }
    if (!pose.size || !updates.length || [...pose.keys()].some(id=>required.has(id))) return "";
    for (const [id,temp] of pose) snapshot.push(temp+"="+id+";");
    const code=[...entry,...setup,"while ("+spell(loop.expression)+") {",
        "if (!UMSW48_MotionLive(uwMotion48Panel,uwMotion48Generation)) { return true; }",
        ...snapshot,...frame,...updates,
        spell(body[body.length-1]),"}","UMSW48_ReleaseMotion(uwMotion48Panel,uwMotion48Generation);","return true;"];
    return JSON.stringify({code,replay:[...setup,...frame],inputs:[...required],pose:[...pose.values()]});
}
