// Isolate a literal image choice followed by delayed layout. The selected
// constructor becomes a child slot. The condition itself is never replayed.
function umsVariantPanels(source, names) {
    const file=new sdk_parser.Parser().parseFile("variants.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const direct=n=>tag(n)==="ExpressionStatement" ? n.expression : null;
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier"?text(n.expression):"";
    const last=(n,k)=>call(n)===k && !n.arguments.length;
    const permitted=new Set(JSON.parse(names)), globals=new Map(), unsafe=new Set();
    const native=new Set(["DialogCreate","DialogLastCreated","DialogControlLastCreated",
        "DialogSetPosition","DialogSetImageVisible","DialogSetVisible","Wait","DialogControlSetSize",
        "libNtve_gf_CreateDialogItemImage","PlayerGroupAll","Color","ColorWithAlpha","StringExternal","StringToText"]);
    const stack=[file];
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(n.name && ["VariableDeclaration","Parameter","ParameterDeclaration","FunctionDeclaration"].includes(tag(n))) {
            const id=text(n.name);
            if(native.has(id)) return "[]";
            if(n.parent===file && tag(n)==="VariableDeclaration" && !globals.has(id)) globals.set(id,n);
            else unsafe.add(id);
        }
    }
    function constant(n) {
        if(["StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))) return true;
        if(tag(n)==="Identifier") return /^c_\w+$/.test(text(n)) && !unsafe.has(text(n)) && !globals.has(text(n));
        if(tag(n)==="PrefixUnaryExpression") return /^-\d+(?:\.\d+)?$/.test(text(n));
        const count={PlayerGroupAll:0,Color:3,ColorWithAlpha:4,StringExternal:1,StringToText:1}[call(n)];
        return count!==undefined && n.arguments.length===count && n.arguments.every(constant);
    }
    const result=[];
    // A dynamic panel disqualifies only its own candidate. Other callbacks
    // have independent ownership and must still be inspected.
    candidate: for(const fn of file.statements) {
        if(tag(fn)!=="FunctionDeclaration" || !fn.body || text(fn.type)!=="bool" ||
           fn.parameters.length!==2 || !text(fn.body).includes("// Actions")) continue;
        const list=fn.body.statements, at=i=>direct(list[i]);
        const begin=list.findIndex(s=>call(direct(s))==="DialogCreate");
        if(begin<0) continue;
        let i=begin;
        const create=at(i++), set=at(i++);
        if(create.arguments.length!==6 || !create.arguments.every(constant) ||
           tag(set)!=="BinaryExpression" || text(set.operatorToken)!=="=" ||
           !last(set.right,"DialogLastCreated")) continue;
        const owner=text(set.left), root=owner.split(".")[0];
        if(!permitted.has(owner)||!globals.has(root)||unsafe.has(root)) continue;
        const setup=[];
        while(["DialogSetVisible","DialogSetImageVisible"].includes(call(at(i)))) {
            const op=at(i++);
            if(!last(op.arguments[0],"DialogLastCreated") || !op.arguments.slice(1).every(constant)) continue candidate;
            setup.push(text(op)+";");
        }
        let branch=list[i++];
        const images=[];
        while(tag(branch)==="IfStatement") {
            const body=branch.thenStatement.statements;
            const make=body?.length===1 && direct(body[0]);
            if(call(make)!=="libNtve_gf_CreateDialogItemImage" || make.arguments.length!==12 ||
               !last(make.arguments[0],"DialogLastCreated") || !make.arguments.slice(1).every(constant)) break;
            // Do not move a test that can itself replace the engine cursor.
            const pending=[branch.expression];
            while(pending.length){
                const n=pending.pop();
                if(["CallExpression","PostfixUnaryExpression"].includes(tag(n)) ||
                   tag(n)==="PrefixUnaryExpression" && /^(?:\+\+|--)/.test(text(n)) ||
                   tag(n)==="BinaryExpression" && !["==","!=","<",">","<=",">=","&&","||"].includes(text(n.operatorToken))) continue candidate;
                sdk_utils.forEachChild(n,c=>{pending.push(c);});
            }
            const parent = make.arguments[0];
            images.push([body[0].end,make.arguments.slice(1).map(text),parent.pos,parent.end]);
            branch=branch.elseStatement;
        }
        if(branch || images.length<2 || images.length>32 || call(at(i++))!=="Wait") continue;
        const ops=[];
        while(["DialogSetPosition","DialogControlSetSize"].includes(call(at(i)))) {
            const op=at(i++), panel=call(op)==="DialogSetPosition";
            if(op.arguments.length!==4 || !last(op.arguments[0],panel?"DialogLastCreated":"DialogControlLastCreated") ||
               !op.arguments.slice(1).every(constant)) break;
            ops.push([op.pos,op.parent.end,call(op),op.arguments.slice(1).map(text)]);
        }
        if(!ops.length || call(at(i))!=="Wait") continue;
        const tail=list.slice(i);
        let cursor=false;
        while(tail.length) {
            const n=tail.pop();
            if(["DialogLastCreated","DialogControlLastCreated"].includes(call(n))) cursor=true;
            sdk_utils.forEachChild(n,c=>{tail.push(c);});
        }
        if(cursor) continue;
        result.push({owner,fn:text(fn.name),decl:globals.get(root).end,local:fn.body.pos,
                     init:[text(create)+";",text(set)+";",...setup],images,ops});
    }
    return JSON.stringify(result);
}
