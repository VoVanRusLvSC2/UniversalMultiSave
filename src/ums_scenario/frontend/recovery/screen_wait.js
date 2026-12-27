// A restored thread cannot inherit the engine's last-created register.
// Only replay literal presentation setup. Never replay a gameplay expression.
function umsScreenWait(text) {
    const file=umsAnalysisFile("button.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length ||
       file.statements.length!==1) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression"?spell(n.expression):"";
    const list=file.statements[0]?.body?.statements;
    if(!list) return null;
    const expr=i=>tag(list[i])==="ExpressionStatement"?list[i].expression:null;
    const make="libNtve_gf_DisplayScreenButton";
    const at=list.findIndex((_,i)=>call(expr(i))===make);
    if(at<0) return null;
    const args=expr(at).arguments;
    const literal=n=>tag(n)==="NumericLiteral" && /^[0-9]+$/.test(spell(n));
    const offset=n=>literal(n) || (tag(n)==="PrefixUnaryExpression" && /^-[0-9]+$/.test(spell(n)));
    const empty=(n,name)=>call(n)===name && n.arguments.length===0;
    if(args.length!==8 || !literal(args[0]) || !/^[1-9]\d*$/.test(spell(args[0])) ||
       Number(spell(args[0]))>50 || call(args[1])!=="StringExternal" ||
       args[1].arguments.length!==1 || tag(args[1].arguments[0])!=="StringLiteral" ||
       !args.slice(2,4).every(literal) || tag(args[4])!=="Identifier" ||
       !args.slice(5,7).every(offset) || tag(args[7])!=="Identifier") return null;
    const slot=spell(args[0]), constants=[spell(args[4])];
    let i=at+1;
    if(call(expr(i))==="libNtve_gf_SetScreenButtonBorderImage") {
        const border=expr(i++).arguments;
        if(border.length!==4 || spell(border[0])!==slot || tag(border[1])!=="StringLiteral" ||
           tag(border[2])!=="StringLiteral" || tag(border[3])!=="Identifier") return null;
        constants.push(spell(border[3]));
    }
    function fade(n) {
        if(!["DialogControlFadeTransparency","UMSX_Fade"].includes(call(n))) return false;
        const a=n.arguments;
        return a.length===4 && empty(a[0],"DialogControlLastCreated") &&
            empty(a[1],"PlayerGroupAll") && a.slice(2).every(x=>tag(x)==="NumericLiteral");
    }
    if(!fade(expr(i)) || Number(spell(expr(i).arguments[2]))!==0 ||
       call(expr(i+1))!=="Wait" || !fade(expr(i+2))) return null;
    const wait=expr(i+1).arguments;
    if(wait.length!==2 || tag(wait[0])!=="NumericLiteral" || spell(wait[1])!=="c_timeGame") return null;
    const last=expr(i+2);
    const render=n=>spell(n.expression)+"(libNtve_gf_ScreenButton("+slot+"),"+
        n.arguments.slice(1).map(spell).join(",")+")";
    const start=n=>n.pos+text.slice(n.pos,n.end).search(/\S/);
    const create=list.slice(at,i).map(s=>spell(s)).join("\n");
    return JSON.stringify([slot,spell(args[7]),constants,list[at].end,start(last),
        list[i+2].end,create,render(expr(i)),render(last),spell(list[i+2])]);
}
