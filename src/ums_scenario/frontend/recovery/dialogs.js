// Project a straight-line window constructor. Never replay a handler prefix,
// an arbitrary helper, or a setter on a handle from another window.
function umsDialogBuilders(source) {
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? text(n.expression) : "";
    const binary=n=>tag(n)==="BinaryExpression" ? text(n.operatorToken) : "";
    const expr=n=>tag(n)==="ExpressionStatement" ? n.expression : null;
    const functions=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body);
    const shadow=new Set(functions.map(f=>text(f.name)));
    const scalar=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        ["int","text","string","bool","fixed"].includes(text(n.type))).map(n=>text(n.name)));
    const windows=new Set(["DialogSetVisible","DialogSetImageVisible","DialogSetTitle",
        "DialogSetImage","DialogSetFullscreen","DialogSetTransparency","DialogSetSize","DialogSetPosition"]);
    const create=new Set(["DialogControlCreate", ...["Button","CheckBox","Image","Label","EditBox",
        "ListBox","ProgressBar","PullDown","Slider"].map(s=>"libNtve_gf_CreateDialogItem"+s)]);
    const controls=new Set(["DialogControlFadeTransparency",
        ...["Enabled","Visible","FullDialog","Position","Size","PropertyAsBool","PropertyAsInt",
            "PropertyAsFixed","PropertyAsText","PropertyAsString","PropertyAsColor"].map(s=>"DialogControlSet"+s),
        ...["BackgroundVisible","Color","CurrentValue","Desaturated","DesaturationColor","FillColor",
            "Image","Image2","ImageType","MaximumValue","MinimumValue","Style","Text","Tooltip",
            "BlendMode","Checked"].map(s=>"libNtve_gf_SetDialogItem"+s)]);
    const reads=new Set(["Color","ColorWithAlpha","StringExternal","StringToText","IntToText",
        "PlayerGroupAll","PlayerGroupActive","PlayerGroupSingle","PlayerGroupCount","DialogGetWidth","DialogGetHeight"]);
    const recipes=new Map(), seen=new Set(), ambiguous=new Set();
    function visit(fn) {
        const block=fn.body.statements, locals=new Set(fn.parameters.map(p=>text(p.name)));
        const declarations=new Set(), values=new Map(), initialized=new Set();
        const prefix=[], handles=new Set(), edits=[], aliases=new Set();
        let owner="", fresh=false, counter="";
        function integer(n) {
            switch(tag(n)) {
            case "Identifier": return values.get(text(n));
            case "NumericLiteral": return Number(text(n));
            case "ParenthesizedExpression": return integer(n.expression);
            case "PrefixUnaryExpression": if (text(n.operator)==="-") return -integer(n.operand); break;
            case "BinaryExpression":
                if (binary(n)==="+") return integer(n.left)+integer(n.right);
                if (binary(n)==="-") return integer(n.left)-integer(n.right);
            }
        }
        function path(n) {
            if (tag(n)==="Identifier") return text(n);
            if (tag(n)==="PropertyAccessExpression") {
                const base=path(n.expression);
                if (base) return base+"."+text(n.name);
            }
            if (tag(n)==="ElementAccessExpression") {
                const base=path(n.expression), index=integer(n.argumentExpression);
                if (base && Number.isSafeInteger(index) && index>=0) return base+"["+index+"]";
            }
            return "";
        }
        const available=name=>!shadow.has(name) && !locals.has(name);
        function last(n,name) {
            return call(n)===name && available(name) && !n.arguments.length;
        }
        function pure(n) {
            switch(tag(n)) {
            case "NumericLiteral": case "StringLiteral": case "TrueKeyword": case "FalseKeyword": return true;
            case "ParenthesizedExpression":return pure(n.expression);
            case "PrefixUnaryExpression":return ["-","+","!"].includes(text(n.operator)) && pure(n.operand);
            case "BinaryExpression":return ["+","-","*","/","==","!=","<",">","<=",">=","&&","||"].includes(binary(n)) && pure(n.left) && pure(n.right);
            case "Identifier":return locals.has(text(n)) ? initialized.has(text(n)) : text(n).startsWith("c_") || scalar.has(text(n)) || owner===text(n) || handles.has(text(n));
            case "PropertyAccessExpression":case "ElementAccessExpression":return !!path(n) && (path(n)===owner || handles.has(path(n)));
            case "CallExpression":
                if (last(n,"DialogLastCreated")) return !!owner;
                if (last(n,"DialogControlLastCreated")) return fresh;
                return reads.has(call(n)) && available(call(n)) && n.arguments.every(pure);
            }
            return false;
        }
        function assign(n) {
            const id=text(n?.left), op=binary(n);
            if (!declarations.has(id) || id===counter || !["=","+=","-="].includes(op)) return false;
            if (!pure(n.right) || (op!=="=" && !initialized.has(id))) {
                initialized.delete(id); values.delete(id); return false;
            }
            const num=integer(n.right);
            values.set(id,op==="=" ? num : values.get(id)+(op==="+=" ? num : -num));
            initialized.add(id);
            handles.delete(id);
            return true;
        }
        function operation(n) {
            if (tag(n)==="ForStatement") return loop(n);
            const e=expr(n), target=binary(e)==="=" ? path(e.left) : "";
            if (target && last(e.right,"DialogLastCreated") && !locals.has(target.split(".")[0].split("[")[0])) {
                aliases.add(target);
                return true;
            }
            if (target && (locals.has(target.split(".")[0].split("[")[0]) && !declarations.has(target))) return false;
            if (target && fresh && last(e.right,"DialogControlLastCreated")) {
                if (target===owner || aliases.has(target) || target===counter) return false;
                values.delete(target);
                handles.add(target);
                return true;
            }
            const action=target ? e.right : e, name=call(action);
            if (!name || !available(name)) return assign(e);
            if (target && (target===counter || target===owner || aliases.has(target))) return false;
            const args=action.arguments;
            if (target && !create.has(name)) return assign(e);
            if (create.has(name) || windows.has(name)) {
                if (path(args[0])!==owner && !aliases.has(path(args[0])) && !last(args[0],"DialogLastCreated")) return false;
                if (!args.slice(1).every(pure)) return false;
                if (create.has(name)) {
                    if (target && declarations.has(target)) values.delete(target);
                    fresh=true;
                    if (target) handles.add(target);
                }
                return true;
            }
            if (!controls.has(name) || !args.slice(1).every(pure)) return false;
            if (!handles.has(path(args[0])) && !(fresh && last(args[0],"DialogControlLastCreated"))) return false;
            if (name==="DialogControlFadeTransparency") edits.push(action.expression);
            return true;
        }
        function loop(n) {
            if (counter || tag(n.statement)!=="Block") return false;
            const unwrap=x=>tag(x)==="ParenthesizedExpression" ? unwrap(x.expression) : x;
            const step=n.incrementor;
            let test=unwrap(n.condition);
            // The editor emits a signed-step disjunction even for constant +1.
            if (binary(test)==="||") {
                const positive=unwrap(test.left), guard=unwrap(positive.left);
                if (binary(positive)!=="&&" || binary(guard)!==">=" || integer(guard.left)!==1 ||
                    integer(guard.right)!==0 || text(guard.left)!==text(step?.right)) return false;
                const negative=unwrap(test.right), other=unwrap(negative.left);
                if (binary(negative)!=="&&" || binary(other)!=="<" || text(other.left)!==text(guard.left) ||
                    integer(other.right)!==0 || !pure(other.left) || !pure(other.right)) return false;
                test=unwrap(positive.right);
            }
            if (!["<","<="].includes(binary(test))) return false;
            const key=text(test.left);
            if (!declarations.has(key) || binary(step)!=="+=" || text(step.left)!==key || integer(step.right)!==1 || !pure(step.right)) return false;
            if (n.initializer && (binary(n.initializer)!=="=" || text(n.initializer.left)!==key || !assign(n.initializer))) return false;
            const begin=values.get(key), end=integer(test.right)+(binary(test)==="<="?1:0);
            if (![begin,end].every(Number.isSafeInteger) || begin<0 || end<=begin || end>512 || (end-begin)*n.statement.statements.length>8192) return false;
            if (!pure(n.condition) || !pure(test.right)) return false;
            counter=key;
            for (let i=begin;i<end;i++) {
                values.set(key,i);
                if (!n.statement.statements.every(operation) || values.get(key)!==i || integer(step.right)!==1 || integer(test.right)+(binary(test)==="<="?1:0)!==end) return false;
            }
            values.set(key,end);
            counter="";
            return true;
        }
        for (const n of block) if (tag(n)==="VariableDeclaration") locals.add(text(n.name));
        // A second factory, even inside a branch, makes replay ambiguous.
        function find(n) {
            if (binary(n)==="=" && ["DialogLastCreated","DialogCreate"].includes(call(n.right))) {
                const key=path(n.left);
                if (key && !locals.has(key.split(".")[0])) {
                    if (seen.has(key)) ambiguous.add(key);
                    seen.add(key);
                }
            }
            sdk_utils.forEachChild(n,find);
        }
        find(fn.body);
        for (let i=0;i<block.length;i++) {
            const n=block[i], e=expr(n);
            if (tag(n)==="VariableDeclaration") {
                const id=text(n.name);
                if (!["int","fixed","text","string","bool"].includes(text(n.type)) || (n.initializer && !pure(n.initializer))) continue;
                declarations.add(id);
                if (n.initializer) { initialized.add(id); values.set(id,integer(n.initializer)); }
                prefix.push(text(n));
                continue;
            }
            const direct=binary(e)==="=", ctor=direct ? e.right : e;
            if (call(ctor)!=="DialogCreate") {
                if (assign(e)) prefix.push(text(n));
                else if (tag(n)!=="ReturnStatement") {
                    // Unknown branches may overwrite a local used by a later constructor.
                    function invalidate(x) {
                        if (["=","+=","-=","*=","/=","%="].includes(binary(x))) {
                            initialized.delete(text(x.left)); values.delete(text(x.left));
                        }
                        sdk_utils.forEachChild(x,invalidate);
                    }
                    invalidate(n);
                }
                continue;
            }
            if (!available("DialogCreate") || !ctor.arguments.every(pure)) continue;
            const bind=direct ? e : expr(block[i+1]);
            if (binary(bind)!=="=" || (!direct && !last(bind.right,"DialogLastCreated"))) continue;
            const key=path(bind.left);
            if (!key || key.includes("[") || locals.has(key.split(".")[0])) continue;
            owner=key;
            const before=new Map(values), ready=new Set(initialized);
            let stop=i+(direct?1:2), valid=true;
            while (stop<block.length) {
                const next=block[stop], a=expr(next);
                if (call(a)==="DialogCreate" || call(a?.right)==="DialogCreate") break;
                // LastCreated before the first child points outside this window.
                // Exclude the unrelated setter, including all its arguments.
                if (!fresh && controls.has(call(a)) && last(a.arguments[0],"DialogControlLastCreated")) {
                    edits.push(next);
                    stop++;
                    continue;
                }
                if (!operation(next)) {
                    const op=call(a)||call(a?.right);
                    if (create.has(op) || tag(next)==="ForStatement") valid=false;
                    break;
                }
                stop++;
            }
            if (valid) {
                let body=source.slice(n.pos,block[stop-1].end);
                for (const x of [...new Set(edits)].reverse()) {
                    if (x.pos<n.pos || x.end>block[stop-1].end) continue;
                    body=body.slice(0,x.pos-n.pos)+(tag(x)==="ExpressionStatement" ? "" : "UMSX_Fade")+body.slice(x.end-n.pos);
                }
                recipes.set(key,"\n    "+prefix.concat(body.trim()).join("\n    "));
            }
            values.clear(); initialized.clear();
            before.forEach((v,k)=>values.set(k,v)); ready.forEach(k=>initialized.add(k));
            handles.clear(); aliases.clear(); edits.length=0; owner=""; fresh=false; counter="";
        }
    }
    for (const fn of functions) if (text(fn.body).includes("DialogCreate")) visit(fn);
    for (const key of ambiguous) recipes.delete(key);
    return JSON.stringify(Object.fromEntries(recipes));
}
