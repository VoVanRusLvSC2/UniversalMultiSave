// Prove a fixed family of standard controls on an anonymous startup dialog.
// A stable native ID is NOT assumed across games. Rebind by the original array
// slots, checking their types and common owner before the first write.
function umsStartupSlots(file,functions,tag,text,call,binary,expr,owners,activations,references,shadow,collisions) {
    const entryNames=umsStartupSymbols(file,tag,text);
    const arrays=new Map(), unsafe=new Set([...shadow,...collisions]);
    for(const n of file.statements) if(tag(n)==="VariableDeclaration") {
        const name=text(n.name);
        unsafe.add(name);
        if(!n.initializer && tag(n.type)==="ArrayType" && /^int\s*\[/.test(text(n.type))) arrays.set(name,[]);
    }
    if(!arrays.size) return {};
    const symbols=["DialogCreate","DialogLastCreated","DialogControlCreate","DialogControlLastCreated",
        "DialogControlSetVisible","DialogControlSetEnabled","DialogControlSetPositionRelative",
        "DialogControlSetPosition","DialogControlSetSize","libNtve_gf_SetDialogItemText",
        "libNtve_gf_SetDialogItemTooltip","DialogSetVisible","DialogSetImageVisible","DialogSetFullscreen",
        "c_invalidDialogControlId","c_triggerControlTypeButton","c_triggerControlTypeImage",
        "PlayerGroupAll","PlayerGroupSingle","EventDialogControl","StringExternal","StringToText"];
    if(symbols.some(n=>unsafe.has(n)) || [...unsafe].some(n=>n.startsWith("c_anchor"))) return {};
    const scan=[file],initCalls=[];
    while(scan.length) {
        const n=scan.pop();
        if(tag(n)==="Identifier") {
            if(arrays.has(text(n))) arrays.get(text(n)).push(n);
            if(text(n)===entryNames.globals && tag(n.parent)!=="FunctionDeclaration") initCalls.push(n);
        }
        if(["DialogControlGetDialog","DialogDestroy","DialogControlDestroy","DialogDestroyAll","DialogControlDestroyAll"].includes(call(n))) return {};
        if(call(n)==="EventDialogControl" && !["==","!="].includes(binary(n.parent))) return {};
        sdk_utils.forEachChild(n,c=>{scan.push(c);});
    }
    const init=functions.filter(n=>text(n.name)===entryNames.globals);
    const start=functions.filter(n=>text(n.name)===entryNames.entry);
    if(init.length!==1 || start.length!==1 || initCalls.length!==1 ||
       call(initCalls[0].parent)!==entryNames.globals || initCalls[0].parent.parent?.parent!==start[0].body) return {};
    const num=x=>tag(x)==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(text(x));
    const bool=x=>["TrueKeyword","FalseKeyword"].includes(tag(x));
    const anchor=x=>tag(x)==="Identifier" && /^c_anchor\w+$/.test(text(x));
    const last=(x,name)=>call(x)===name && !x.arguments.length;
    const all=x=>last(x,"PlayerGroupAll");
    const fixedText=x=>["StringExternal","StringToText"].includes(call(x)) &&
        x.arguments.length===1 && tag(x.arguments[0])==="StringLiteral";
    const result={};
    for(const fn of functions) {
        const cb=text(fn.name), trigger=owners.get(cb);
        if(!trigger || activations.get(cb)!==1 ||
           !references.get(cb)?.every(n=>tag(n.parent)==="FunctionDeclaration")) continue;
        const stmts=fn.body.statements, guard=stmts[0];
        if(stmts.length<5 || tag(guard)!=="IfStatement" || guard.elseStatement ||
            text(guard.expression)!=="!runActions" || guard.thenStatement.statements?.length!==1 ||
            tag(guard.thenStatement.statements[0])!=="ReturnStatement" ||
            tag(guard.thenStatement.statements[0].expression)!=="TrueKeyword" ||
            tag(stmts[stmts.length-1])!=="ReturnStatement" ||
            tag(stmts[stmts.length-1].expression)!=="TrueKeyword") continue;
        let key="", pending="", active=false;
        const slots=new Map(), bound=new Set();
        const slot=x=>tag(x)==="ElementAccessExpression" && tag(x.expression)==="Identifier" &&
            text(x.expression)===key && num(x.argumentExpression) && slots.has(text(x.argumentExpression));
        if(!stmts.slice(1,-1).every((stmt,i)=>{
            const x=expr(stmt), op=call(x), a=x?.arguments;
            if(!i) return op==="DialogCreate" && a.length===6 && num(a[0]) && num(a[1]) &&
                anchor(a[2]) && num(a[3]) && num(a[4]) && bool(a[5]);
            if(pending) {
                if(binary(x)!=="=" || !last(x.right,"DialogControlLastCreated") ||
                   tag(x.left)!=="ElementAccessExpression" || tag(x.left.expression)!=="Identifier" ||
                   !num(x.left.argumentExpression)) return false;
                const name=text(x.left.expression), index=text(x.left.argumentExpression);
                if((key && key!==name) || !arrays.has(name) || collisions.has(name) || slots.has(index)) return false;
                key=name; bound.add(x); slots.set(index,pending); pending=""; active=true;
                return true;
            }
            if(!op) return false;
            if(op==="DialogControlCreate" && a.length===2 && last(a[0],"DialogLastCreated") &&
                ["c_triggerControlTypeButton","c_triggerControlTypeImage"].includes(text(a[1]))) {
                pending=text(a[1]); return true;
            }
            if(!active) return last(a[0],"DialogLastCreated") && (
                (["DialogSetImageVisible","DialogSetFullscreen"].includes(op) && a.length===2 && bool(a[1])) ||
                (op==="DialogSetVisible" && a.length===3 && all(a[1]) && bool(a[2])));
            if(["DialogControlSetVisible","DialogControlSetEnabled"].includes(op))
                return a.length===3 && (slot(a[0]) || last(a[0],"DialogControlLastCreated")) && all(a[1]) && bool(a[2]);
            if(!last(a[0],"DialogControlLastCreated")) return false;
            if(["libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemTooltip"].includes(op))
                return a.length===3 && fixedText(a[1]) && all(a[2]);
            if(!all(a[1])) return false;
            if(op==="DialogControlSetSize") return a.length===4 && num(a[2]) && num(a[3]);
            if(op==="DialogControlSetPosition") return a.length===5 && anchor(a[2]) && num(a[3]) && num(a[4]);
            return op==="DialogControlSetPositionRelative" && a.length===7 && anchor(a[2]) && slot(a[3]) &&
                   anchor(a[4]) && num(a[5]) && num(a[6]);
        }) || pending || !key) continue;
        const refs=arrays.get(key);
        if(!refs.every(n=>{
            const access=n.parent, p=access.parent;
            if(tag(access)==="VariableDeclaration") return p===file && access.name===n;
            if(tag(access)!=="ElementAccessExpression" || access.expression!==n) return false;
            if(binary(p)==="=" && p.left===access) return bound.has(p) ||
                (text(p.right)==="c_invalidDialogControlId" && p.pos>=init[0].body.pos && p.end<=init[0].body.end);
            if(!slot(access)) return false;
            if(["==","!="].includes(binary(p))) return true;
            if(call(p)==="DialogControlSetPositionRelative" && p.arguments[3]===access &&
               p.pos>=fn.body.pos && p.end<=fn.body.end) return true;
            return ["DialogControlSetVisible","DialogControlSetEnabled"].includes(call(p)) &&
                p.arguments.length===3 && p.arguments[0]===access;
        })) continue;
        result[key]=[cb,trigger,Object.fromEntries(slots)];
    }
    return result;
}

// Resolve a local window after a yield using a child created on the same
// unconditional startup path. The child's stable slot, never a banked native
// integer, identifies the current session's parent.
function umsLocalPanels(file,functions,tag,text,call,binary,expr,owners,activations,references,shadow,collisions) {
    const entryNames=umsStartupSymbols(file,tag,text);
    const arrays=new Map(), unsafe=new Set([...shadow,...collisions]);
    for(const n of file.statements) if(tag(n)==="VariableDeclaration") {
        unsafe.add(text(n.name));
        if(!n.initializer && tag(n.type)==="ArrayType" && /^int\s*\[/.test(text(n.type))) arrays.set(text(n.name),[]);
    }
    const last=(x,name)=>call(x)===name && !x.arguments.length;
    const windows=new Set(["DialogSetVisible","DialogSetImageVisible","DialogSetFullscreen"]);
    if(!arrays.size || [...windows,"DialogCreate","DialogLastCreated","DialogControlCreate",
        "DialogControlLastCreated","PlayerGroupAll","c_invalidDialogControlId","c_invalidDialogId"]
        .some(n=>unsafe.has(n)) || [...unsafe].some(n=>n.startsWith("c_triggerControlType"))) return [];
    const result=[], scan=[file], initCalls=[];
    while(scan.length) {
        const node=scan.pop();
        if(tag(node)==="Identifier") {
            if(arrays.has(text(node))) arrays.get(text(node)).push(node);
            if(text(node)===entryNames.globals && tag(node.parent)!=="FunctionDeclaration") initCalls.push(node);
        }
        sdk_utils.forEachChild(node,c=>{scan.push(c);});
    }
    const init=functions.filter(n=>text(n.name)===entryNames.globals);
    const start=functions.filter(n=>text(n.name)===entryNames.entry);
    if(init.length!==1 || start.length!==1 || initCalls.length!==1 ||
       call(initCalls[0].parent)!==entryNames.globals || initCalls[0].parent.parent?.parent!==start[0].body) return [];
    for(const fn of functions) {
        const cb=text(fn.name), trigger=owners.get(cb);
        if(!trigger || activations.get(cb)!==1 ||
           !references.get(cb)?.every(n=>tag(n.parent)==="FunctionDeclaration")) continue;
        const body=fn.body.statements, idx=body.findIndex(s=>call(expr(s))==="DialogCreate");
        if(idx<1) continue;
        const guard=body[idx-1], capture=expr(body[idx+1]);
        if(tag(guard)!=="IfStatement" || guard.elseStatement || text(guard.expression)!=="!runActions" ||
            guard.thenStatement.statements?.length!==1 || tag(guard.thenStatement.statements[0])!=="ReturnStatement" ||
            binary(capture)!=="=" || tag(capture.left)!=="Identifier" || !last(capture.right,"DialogLastCreated")) continue;
        const local=text(capture.left);
        if(body.filter(s=>tag(s)==="VariableDeclaration" && text(s.name)===local &&
            text(s.type)==="int" && !s.initializer).length!==1) continue;
        let j=idx+2;
        while(windows.has(call(expr(body[j])))) {
            const a=expr(body[j]).arguments;
            if(!last(a[0],"DialogLastCreated") || !["TrueKeyword","FalseKeyword"].includes(tag(a[a.length-1])) ||
               !(a.length===2 || (a.length===3 && last(a[1],"PlayerGroupAll")))) break;
            j++;
        }
        const create=expr(body[j]), assign=expr(body[j+1]);
        if(call(create)!=="DialogControlCreate" || create.arguments.length!==2 ||
           !(last(create.arguments[0],"DialogLastCreated") || text(create.arguments[0])===local) ||
           !/^c_triggerControlType(Button|Label|Image|Pulldown|ListBox|CheckBox)$/.test(text(create.arguments[1])) ||
           binary(assign)!=="=" || !last(assign.right,"DialogControlLastCreated") ||
           tag(assign.left)!=="ElementAccessExpression" || tag(assign.left.expression)!=="Identifier" ||
           tag(assign.left.argumentExpression)!=="NumericLiteral") continue;
        const base=text(assign.left.expression), slot=text(assign.left.argumentExpression);
        if(!arrays.has(base) || collisions.has(base) || !/^(0|[1-9]\d*)$/.test(slot)) continue;
        if(!arrays.get(base).every(n=>{
            const access=n.parent, p=access.parent;
            if(tag(access)==="VariableDeclaration") return access.parent===file && access.name===n;
            if(tag(access)!=="ElementAccessExpression" || access.expression!==n) return false;
            if(binary(p) && p.left===access && !["==","!=","<",">","<=",">="].includes(binary(p))) {
                if(binary(p)!=="=") return false;
                if(p===assign || (text(p.right)==="c_invalidDialogControlId" &&
                     p.pos>=init[0].body.pos && p.end<=init[0].body.end)) return true;
                return tag(access.argumentExpression)==="NumericLiteral" &&
                    Number(text(access.argumentExpression))!==Number(slot);
            }
            return tag(p)!=="PrefixUnaryExpression" && tag(p)!=="PostfixUnaryExpression";
        })) continue;
        let valid=true, used=false;
        const nodes=[fn.body];
        while(nodes.length && valid) {
            const n=nodes.pop(),p=n.parent;
            if(tag(n)==="Identifier" && text(n)===local) {
                if(p===capture || p===create || (tag(p)==="VariableDeclaration" && p.name===n && p.parent===fn.body)) {}
                else if(binary(p)==="=" && p.left===n && text(p.right)==="c_invalidDialogId" && p.end<capture.pos) {}
                else if(call(p)==="DialogSetVisible" && p.arguments[0]===n && n.pos>assign.end) used=true;
                else valid=false;
            }
            sdk_utils.forEachChild(n,c=>{nodes.push(c);});
        }
        if(valid && used) result.push([trigger,cb,local,base,slot,text(create.arguments[1]),
            umsChoiceArrays(file,fn,j,arrays,unsafe,tag,text,call,binary,expr)]);
    }
    return result;
}

// A menu created before the first wait may have several global arrays.
// Keep explicit proofs for the row producer, label and selection reader.
// Never call the map's constructors, tally functions or event listeners here.
function umsChoiceArrays(file,fn,open,arrays,unsafe,tag,text,call,binary,expr) {
    const entryNames=umsStartupSymbols(file,tag,text);
    const body=fn.body.statements, groups={}, bindings=new Set(), links=new Set();
    const last=n=>call(n)==="DialogControlLastCreated" && n.arguments.length===0;
    const all=n=>call(n)==="PlayerGroupAll" && n.arguments.length===0;
    const literal=n=>tag(n)==="NumericLiteral" || (tag(n)==="PrefixUnaryExpression" &&
        text(n.operator)==="-" && tag(n.operand)==="NumericLiteral");
    const anchor=n=>tag(n)==="Identifier" && /^c_anchor\w+$/.test(text(n));
    const safeOps=new Set(["UserDataInstanceCount","UserDataInstance","UserDataGetString","StringExternal","StringToText",
        "DialogControlSetSize","DialogControlSetPosition","DialogControlSetPositionRelative",
        "DialogControlAddItem","DialogControlSelectItem","DialogControlGetSelectedItem","libNtve_gf_SetDialogItemStyle",
        "libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemTooltip"]);
    if([...safeOps].some(name=>unsafe.has(name))) return {};
    function pure(root) {
        const scan=[root];
        while(scan.length) {
            const n=scan.pop();
            if(tag(n)==="CallExpression" && !["UserDataInstanceCount","UserDataInstance","UserDataGetString",
                "StringExternal","StringToText"].includes(call(n))) return false;
            if(tag(n)==="BinaryExpression" && !["==","!=",">=","<=",">","<","||","&&","+","-","*"].includes(binary(n))) return false;
            if(["PostfixUnaryExpression","PrefixUnaryExpression"].includes(tag(n)) && !literal(n)) return false;
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
        }
        return true;
    }
    const locals=new Set(body.filter(s=>tag(s)==="VariableDeclaration" && text(s.type)==="int").map(s=>text(s.name)));
    const writeLocal=n=>["=","+="].includes(binary(n)) && locals.has(text(n.left)) && pure(n.right);
    const add=n=>call(n)==="DialogControlAddItem" && n.arguments.length===3 &&
        last(n.arguments[0]) && all(n.arguments[1]) && pure(n.arguments[2]);
    const id=n=>tag(n)==="ElementAccessExpression" && tag(n.expression)==="Identifier" &&
        tag(n.argumentExpression)==="NumericLiteral" && /^(0|[1-9]\d*)$/.test(text(n.argumentExpression));
    let current="",kind="",rows=0;
    for(let i=open;i<body.length;i++) {
        const stmt=body[i], x=expr(stmt), op=call(x), a=x?.arguments;
        if(op==="DialogControlCreate") {
            if(kind && kind!=="c_triggerControlTypeLabel" && !rows) return {};
            if(a.length!==2 || call(a[0])!=="DialogLastCreated" || a[0].arguments.length) return {};
            kind=text(a[1]); rows=0;
            if(!["c_triggerControlTypePulldown","c_triggerControlTypeListBox","c_triggerControlTypeLabel"].includes(kind)) return {};
            const put=expr(body[++i]);
            if(binary(put)!=="=" || !id(put.left) || !last(put.right)) return {};
            current=text(put.left.expression);
            if(!arrays.has(current) || Object.prototype.hasOwnProperty.call(Object.prototype,current)) return {};
            const index=text(put.left.argumentExpression);
            const slots=groups[current] || (groups[current]={});
            if(slots[index]) return {};
            slots[index]=kind;
            bindings.add(put);
            continue;
        }
        if(!current) return {};
        if(writeLocal(x)) continue;
        if(kind!=="c_triggerControlTypeLabel") {
            if(add(x)) { rows++; continue; }
            if(tag(stmt)==="ForStatement" && (!stmt.initializer || writeLocal(stmt.initializer)) &&
               stmt.condition && pure(stmt.condition) && writeLocal(stmt.incrementor) &&
               stmt.statement?.statements?.length===1 && add(expr(stmt.statement.statements[0]))) { rows++; continue; }
            if(op==="DialogControlSelectItem" && a.length===3 && last(a[0]) && all(a[1]) && literal(a[2])) continue;
        }
        if(op==="DialogControlSetSize" && a.length===4 && last(a[0]) && all(a[1]) && a.slice(2).every(literal)) continue;
        if(op==="DialogControlSetPosition" && a.length===5 && last(a[0]) && all(a[1]) && anchor(a[2]) && a.slice(3).every(literal)) continue;
        if(op==="DialogControlSetPositionRelative" && a.length===7 && last(a[0]) && all(a[1]) && anchor(a[2]) &&
           id(a[3]) && text(a[3].expression)===current && groups[current][text(a[3].argumentExpression)] &&
           anchor(a[4]) && a.slice(5).every(literal)) { links.add(a[3]); continue; }
        if(["libNtve_gf_SetDialogItemStyle","libNtve_gf_SetDialogItemText"].includes(op) &&
           a.length===3 && last(a[0]) && all(a[2]) && pure(a[1])) continue;
        // Only accept the completed, unconditional prefix. An implicit handle
        // in the tail could still mutate a member without naming its field.
        if(body.slice(i).some(s=>text(s).includes("DialogControlLastCreated"))) return {};
        break;
    }
    if(kind!=="c_triggerControlTypeLabel" && !rows) return {};
    function reader(p,access) {
        if(call(p)==="DialogControlGetSelectedItem") return p.arguments.length===2 && p.arguments[0]===access;
        const target=file.statements.filter(s=>tag(s)==="FunctionDeclaration" && s.body && text(s.name)===call(p));
        if(target.length!==1 || target[0].parameters.length!==p.arguments.length) return false;
        const param=target[0].parameters[p.arguments.indexOf(access)];
        if(!param || text(param.type)!=="int") return false;
        const scan=[target[0].body];
        let count=0;
        while(scan.length) {
            const n=scan.pop();
            if(tag(n)==="Identifier" && text(n)===text(param.name)) {
                if(call(n.parent)!=="DialogControlGetSelectedItem" || n.parent.arguments[0]!==n ||
                    n.parent.arguments.length!==2) return false;
                count++;
            }
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
        }
        return count>0;
    }
    for(const [name,slots] of Object.entries(groups)) {
        if(!Object.values(slots).some(k=>k!=="c_triggerControlTypeLabel")) return {};
        if(!arrays.get(name).every(n=>{
            const access=n.parent, p=access.parent;
            if(tag(access)==="VariableDeclaration") return access.parent===file && access.name===n;
            if(tag(access)!=="ElementAccessExpression" || access.expression!==n) return false;
            if(bindings.has(p) || links.has(access)) return true;
            if(binary(p)==="=" && p.left===access && text(p.right)==="c_invalidDialogControlId") {
                let owner=p;
                while(owner && tag(owner)!=="FunctionDeclaration") owner=owner.parent;
                return !!owner && text(owner.name)===entryNames.globals;
            }
            if(!id(access) || !slots[text(access.argumentExpression)]) return false;
            if(call(p)==="libNtve_gf_SetDialogItemTooltip") return p.arguments.length===3 && p.arguments[0]===access;
            return reader(p,access);
        })) return {};
    }
    return groups;
}

// Only a direct load followed by a pure scalar read can be rebound on resume.
function umsProfileRead(source) {
    const file=umsAnalysisFile("profile.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length ||
       file.statements.length!==1) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const unwrap=n=>{
        while(tag(n)==="ParenthesizedExpression") n=n.expression;
        return n;
    };
    const call=(n,name,size)=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" &&
        text(n.expression)===name && n.arguments.length===size;
    const stmts=file.statements[0].body?.statements;
    if(stmts?.length!==2 || tag(stmts[0])!=="ExpressionStatement" ||
       tag(stmts[1])!=="IfStatement") return null;
    const load=stmts[0].expression;
    if(!call(load,"BankLoad",2)) return null;
    const [key,player]=load.arguments;
    if(tag(key)!=="StringLiteral" || tag(player)!=="Identifier") return null;
    const test=unwrap(stmts[1].expression);
    if(tag(test)!=="BinaryExpression" || !["==","!="].includes(text(test.operatorToken)) ||
       tag(unwrap(test.right))!=="NumericLiteral") return null;
    const read=unwrap(test.left);
    if(!call(read,"BankValueGetAsInt",3) || !call(read.arguments[0],"BankLastCreated",0) ||
       !read.arguments.slice(1).every(n=>["StringLiteral","Identifier"].includes(tag(n)))) return null;
    return JSON.stringify([text(key),text(player)]);
}

function umsProfileSetter(source, id) {
    const file=umsAnalysisFile("setter.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length ||
       file.statements.length!==1) return null;
    const body=file.statements[0].body?.statements;
    if(body?.length!==1) return null;
    const call=body[0].expression;
    const name=n=>n?.expression && sdk_utils.getKindName(n.kind)==="CallExpression" &&
        source.slice(n.expression.pos,n.expression.end).trim();
    if(name(call)!=="libNtve_gf_SetDialogItemText" || call.arguments.length!==3 ||
       name(call.arguments[0])!=="DialogControlLastCreated" || call.arguments[0].arguments.length) return null;
    return "libNtve_gf_SetDialogItemText("+id+","+call.arguments.slice(1).map(
        n=>source.slice(n.pos,n.end).trim()).join(",")+");";
}

// Prove one private dialog and one raw image per iteration. The saved frame,
// never a constructor replay, owns the group cursor and all later setters.
// A setter on a raw image uses the tracked integer journal. A shadowed
// SDK value or computed expression cannot establish this constructor.
function umsBlendPredicate(tag,text,call,unsafe) {
    const blend="libNtve_gf_SetDialogItemBlendMode";
    const blendModes=new Set(["Normal","Multiply","Lighten","Darken","Add","Subtract","Alpha"]
        .map(mode=>"c_triggerBlendMode"+mode));
    return n=>call(n)===blend && !unsafe.has(blend) && n.arguments.length===3 &&
        tag(n.arguments[1])==="Identifier" && blendModes.has(text(n.arguments[1])) &&
        !unsafe.has(text(n.arguments[1]));
}

function umsPlayerImages(file,functions,tag,text,call,binary,expr,owners,activations,references,shadow,collisions,history=false) {
    const entryNames=umsStartupSymbols(file,tag,text);
    const arrays=new Map(), unsafe=new Set([...shadow,...collisions]);
    for(const n of file.statements) if(tag(n)==="VariableDeclaration") {
        unsafe.add(text(n.name));
        if(!n.initializer && (history ? text(n.type)==="int" :
           tag(n.type)==="ArrayType" && /^int\s*\[\s*\d+\s*\]$/.test(text(n.type))))
            arrays.set(text(n.name),[]);
    }
    const names=["PlayerGroupActive","PlayerGroupNextPlayer","Wait","DialogCreate","DialogLastCreated",
        "DialogControlCreate","DialogControlLastCreated","c_triggerControlTypeImage","c_timeGame",
        "c_invalidDialogId","c_invalidDialogControlId","TriggerAddEventMapInit"];
    if(!arrays.size || names.some(n=>unsafe.has(n))) return [];
    const scan=[file],initCalls=[];
    while(scan.length) {
        const n=scan.pop();
        if(tag(n)==="Identifier") {
            if(arrays.has(text(n))) arrays.get(text(n)).push(n);
            if(text(n)===entryNames.globals && tag(n.parent)!=="FunctionDeclaration") initCalls.push(n);
        }
        sdk_utils.forEachChild(n,c=>{scan.push(c);});
    }
    const init=functions.filter(n=>text(n.name)===entryNames.globals);
    const start=functions.filter(n=>text(n.name)===entryNames.entry);
    const once=init.length===1 && start.length===1 && initCalls.length===1 &&
        call(initCalls[0].parent)===entryNames.globals && initCalls[0].parent.parent?.parent===start[0].body;
    // Setter names and required argument counts, grouped by receiver.
    const windows=new Map([["DialogSetVisible",3], ["DialogSetImageVisible",2]]);
    // Width and height are sampled from the window. Keep expressions out of
    // reconstruction, including changes driven by another player's status.
    if(!history) windows.set("DialogSetSize",3);
    function sizeOperand(n) {
        const name=call(n);
        if(name) return !unsafe.has(name) && umsDimensionReads.get(name)===n.arguments.length &&
            n.arguments.every(sizeOperand);
        if(tag(n)==="ParenthesizedExpression") return sizeOperand(n.expression);
        if(tag(n)==="BinaryExpression") return ["+","-","*","/"].includes(binary(n)) &&
            sizeOperand(n.left) && sizeOperand(n.right);
        if(tag(n)==="ElementAccessExpression") return sizeOperand(n.expression) && sizeOperand(n.argumentExpression);
        return ["NumericLiteral","Identifier"].includes(tag(n));
    }
    const controls=new Map([
        ["DialogControlSetVisible",3],
        ["DialogControlSetEnabled",3],
        ["DialogControlSetSize",4],
        ["DialogControlFadeTransparency",4],
        ["libNtve_gf_SetDialogItemImage",3],
    ]);
    if(!history) controls.set("DialogControlSetPosition",5);
    const validBlend=umsBlendPredicate(tag,text,call,unsafe);
    // Inspect all consumers, including setters outside the startup callback.
    function exclusive(key,binding,child,create,writes) {
        return arrays.get(key)?.every(n=>{
            if(tag(n.parent)==="VariableDeclaration") return n.parent.parent===file && n.parent.name===n;
            const ref=history?n:n.parent;
            if(!history && (tag(ref)!=="ElementAccessExpression" || ref.expression!==n)) return false;
            const p=ref.parent;
            if(p===binding && ref===binding.left) return true;
            if(binary(p)==="=" && ref===p.left && once &&
               text(p.right)===(child?"c_invalidDialogControlId":"c_invalidDialogId")) {
                let owner=p;
                while(owner && tag(owner)!=="FunctionDeclaration") owner=owner.parent;
                return owner===init[0];
            }
            if(p.arguments?.[0]!==ref) return false;
            if(p===create) return true;
            const name=call(p);
            const setters=child ? controls : windows;
            if(name==="DialogControlSetPosition" && (!child || p.arguments.length!==5 ||
               !/^c_anchor(TopLeft|Top|TopRight|Left|Center|Right|BottomLeft|Bottom|BottomRight)$/.test(text(p.arguments[2])) ||
               unsafe.has(text(p.arguments[2])))) return false;
            if(name==="DialogSetSize" && !p.arguments.every(sizeOperand)) return false;
            if(unsafe.has(name)) return false;
            if(!(child && validBlend(p)) && setters.get(name)!==p.arguments.length) return false;
            writes.add(name);
            return true;
        });
    }
    const out=[];
    const literal=n=>tag(n)==="NumericLiteral" && /^\d+$/.test(text(n));
    const offset=n=>literal(n) || (tag(n)==="PrefixUnaryExpression" && text(n.operator)==="-" && literal(n.operand));
    for(const fn of functions) {
        const callback=text(fn.name), trigger=owners.get(callback);
        if(!trigger || activations.get(callback)!==1 ||
           !references.get(callback)?.every(n=>tag(n.parent)==="FunctionDeclaration") ||
           references.get(trigger).filter(n=>call(n.parent)==="TriggerAddEventMapInit").length!==1) continue;
        const body=fn.body.statements;
        const loop=body[body.length-2];
        if(body.length<7 || tag(loop)!=="WhileStatement" || text(loop.expression)!=="true" ||
           tag(body.at(-1))!=="ReturnStatement" || text(body.at(-1).expression)!=="true") continue;
        const delay=expr(body[body.length-5]);
        const delayed=!history && call(delay)==="Wait" && delay.arguments.length===2 &&
            tag(delay.arguments[0])==="NumericLiteral" && text(delay.arguments[1])==="c_timeGame";
        const prefix=delayed?6:5;
        const guard=body[body.length-prefix];
        if(tag(guard)!=="IfStatement" || text(guard.expression)!=="!runActions" || guard.elseStatement ||
           guard.thenStatement.statements.length!==1 || tag(guard.thenStatement.statements[0])!=="ReturnStatement" ||
           text(guard.thenStatement.statements[0].expression)!=="true" ||
           !body.slice(0,-prefix).every(s=>tag(s)==="VariableDeclaration" && !s.initializer)) continue;
        const group=expr(body[body.length-4]), index=expr(body[body.length-3]);
        if(binary(group)!=="=" || binary(index)!=="=" || call(group.right)!=="PlayerGroupActive" ||
           group.right.arguments.length || text(index.right)!=="-1") continue;
        const g=text(group.left), seat=text(index.left);
        const locals=body.filter(s=>tag(s)==="VariableDeclaration" && !s.initializer);
        if(!locals.some(s=>text(s.name)===g && text(s.type)==="playergroup") ||
           !locals.some(s=>text(s.name)===seat && text(s.type)==="int")) continue;
        const stmts=loop.statement.statements;
        if(stmts.length<8 || g===seat || locals.length!==2) continue;
        const next=expr(stmts[0]), stop=stmts[1];
        if(binary(next)!=="=" || text(next.left)!==seat || call(next.right)!=="PlayerGroupNextPlayer" ||
           next.right.arguments.map(text).join(",")!==g+","+seat || tag(stop)!=="IfStatement" ||
           binary(stop.expression)!=="<" || text(stop.expression.left)!==seat || text(stop.expression.right)!=="0" ||
           stop.elseStatement || stop.thenStatement.statements.length!==1 ||
           tag(stop.thenStatement.statements[0])!=="BreakStatement") continue;
        const steps=[];
        let valid=true;
        for(const stmt of stmts.slice(2)) {
            const x=expr(stmt);
            if(call(x)==="Wait" && x.arguments.length===2 && tag(x.arguments[0])==="NumericLiteral" &&
               text(x.arguments[1])==="c_timeGame") continue;
            if(!x) {valid=false;break;}
            steps.push(x);
        }
        if(!valid || steps.length<4) continue;
        const [make,bind,create,link]=steps;
        if(call(make)!=="DialogCreate" || make.arguments.length!==6 ||
           call(create)!=="DialogControlCreate" || create.arguments.length!==2 ||
           text(create.arguments[1])!=="c_triggerControlTypeImage") continue;
        const [w,h,a,x,y,modal]=make.arguments;
        if(!literal(w) || !literal(h) || tag(a)!=="Identifier" || !/^c_anchor\w+$/.test(text(a)) ||
           unsafe.has(text(a)) || !offset(x) || !offset(y) || !["false","true"].includes(text(modal))) continue;
        const binding=(n,getter)=>binary(n)==="=" && call(n.right)===getter && !n.right.arguments.length &&
            (history ? tag(n.left)==="Identifier" :
                tag(n.left)==="ElementAccessExpression" && text(n.left.argumentExpression)===seat);
        if(!binding(bind,"DialogLastCreated") || !binding(link,"DialogControlLastCreated") ||
           text(create.arguments[0])!==text(bind.left)) continue;
        const parent=text(history?bind.left:bind.left.expression),child=text(history?link.left:link.left.expression);
        const writes=new Set();
        if(parent===child || collisions.has(parent) || collisions.has(child) ||
           !exclusive(parent,bind,false,create,writes) || !exclusive(child,link,true,null,writes)) continue;
        if(!steps.slice(4).every(n=>validBlend(n) ? text(n.arguments[0])===text(link.left) :
            (controls.has(call(n)) || windows.has(call(n))) &&
            !unsafe.has(call(n)) && text(n.arguments[0])===text(controls.has(call(n))?link.left:bind.left))) continue;
        // Setters may read a player array but must not run a nested constructor,
        // mutate the cursor or invoke an opaque helper during evaluation.
        // The anchor identifier has its own allowlist and shadow check above.
        const params=steps.slice(4).flatMap(n=>call(n)==="DialogControlSetPosition" ?
            [n.arguments[1],...n.arguments.slice(3)] : n.arguments.slice(validBlend(n)?2:1));
        while(params.length && valid) {
            const n=params.pop();
            if(tag(n)==="ElementAccessExpression" && tag(n.expression)==="Identifier" &&
               text(n.argumentExpression)===seat) continue;
            if(["StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))) continue;
            if(call(n)==="PlayerGroupAll" && !unsafe.has(call(n)) && !n.arguments.length) continue;
            valid=false;
        }
        if(valid) out.push([trigger,callback,seat,parent,child,make.arguments.map(text),g,[...writes].sort(),...(delayed?["delayed"]:[])]);
    }
    return out;
}
