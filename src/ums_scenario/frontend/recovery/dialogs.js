// Project a straight-line window constructor. Never replay a handler prefix,
// an arbitrary helper, or a setter on a handle from another window.
function umsDialogBuilders(source, withChildren=false, recordFields=null, stamped=recordFields!==null, presetScalars="[]", profileOnly=false, allowCopies=false) {
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? text(n.expression) : "";
    const binary=n=>tag(n)==="BinaryExpression" ? text(n.operatorToken) : "";
    const expr=n=>tag(n)==="ExpressionStatement" ? n.expression : null;
    const functions=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body);
    const shadow=new Set(functions.map(f=>text(f.name)));
    const preset=withChildren && !stamped ? umsWindowConstructors(file,text,tag,call) : null;
    const presetFamilies=new Map(), collisions=new Set(), singleLabels=new Map();
    const scalar=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        ["int","text","string","bool","fixed"].includes(text(n.type))).map(n=>text(n.name)));
    // Map and include proofs both supply typed, non-escaping leaves. Only
    // stamped includes may defer constructor arguments to their journal.
    const membersAllowed=new Set(recordFields!==null ? JSON.parse(recordFields) : []);
    const presetSlots=new Set([...membersAllowed,...JSON.parse(presetScalars)]);
    const bindable=name=>scalar.has(name) || membersAllowed.has(name);
    const windows=new Set(["DialogSetVisible","DialogSetImageVisible","DialogSetTitle",
        "DialogSetImage","DialogSetRenderPriority","DialogSetChannel","DialogSetOffscreen","DialogSetEnabled","DialogSetFullscreen","DialogSetTransparency","DialogSetSize","DialogSetPosition"]);
    const create=new Set(["DialogControlCreate", ...["Button","CheckBox","Image","Label","EditBox",
        "ListBox","ProgressBar","PullDown","Slider"].map(s=>"libNtve_gf_CreateDialogItem"+s)]);
    const controls=new Set(["DialogControlFadeTransparency",
        ...["Enabled","Visible","FullDialog","Position","Size","PropertyAsBool","PropertyAsInt",
            "PropertyAsFixed","PropertyAsText","PropertyAsString","PropertyAsColor"].map(s=>"DialogControlSet"+s),
        ...["BackgroundVisible","Color","CurrentValue","Desaturated","DesaturationColor","FillColor",
            "Image","Image2","ImageType","MaximumValue","MinimumValue","Style","Text","Tooltip",
            "BlendMode","Checked"].map(s=>"libNtve_gf_SetDialogItem"+s)]);
    if (stamped) {
        controls.add("libNtve_gf_SetDialogItemEditorValue");
        controls.add("libNtve_gf_SetDialogItemStyle");
        controls.add("libNtve_gf_SetDialogItemRenderPriority");
        controls.add("libNtve_gf_SetDialogItemAcceptMouse");
    }
    const reads=new Set(["Color","ColorWithAlpha","StringExternal","StringToText","IntToText",
        "PlayerGroupAll","PlayerGroupActive","PlayerGroupSingle","PlayerGroupCount","DialogGetWidth","DialogGetHeight"]);
    const recipes=new Map(), seen=new Set(), ambiguous=new Set(), registered=new Map();
    const children=new Map(), writes=new Map(), closures=new Map(), bindings=new Set();
    const refs=new Map(), standardChildren=new Map(), implicit=new Set(), references=new Map();
    const ownerNames=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        text(n.type)==="trigger").map(n=>text(n.name)));
    const relevant=new Set([...ownerNames,...shadow]);
    const activations=new Map(), panels=new Map();
    // Only properties with explicit, independent readback on registered panels.
    const panelFlags=new Set(["DialogSetVisible","DialogSetImageVisible","DialogSetEnabled",
        "DialogSetRenderPriority","DialogSetChannel","DialogSetOffscreen","DialogSetTransparency"]);
    const panelWrite=n=>panelFlags.has(call(n)) && !shadow.has(call(n)) &&
        n.arguments.length===(call(n)==="DialogSetVisible"?3:2);
    const flags=new Set(["DialogControlSetVisible","DialogControlSetEnabled"]);
    const initialArt=new Set();
    const artSetters=new Set(["libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemImageType"]);
    let destructive=false;
    let genericEvents=true;
    const lastReads=new Set();
    function inspect(n) {
        const name=call(n);
        if (["VariableDeclaration","ParameterDeclaration"].includes(tag(n)) && n.parent!==file)
            collisions.add(text(n.name));
        if (name==="TriggerCreate" && tag(n.arguments[0])==="StringLiteral") {
            const cb=text(n.arguments[0]).slice(1,-1);
            activations.set(cb,(activations.get(cb)||0)+1);
        }
        if (tag(n)==="Identifier" && relevant.has(text(n))) {
            if (!references.has(text(n))) references.set(text(n),[]);
            references.get(text(n)).push(n);
        }
        if (name==="DialogControlLastCreated" || name==="DialogLastCreated") implicit.add(n);
        if (name==="EventDialogControl" && !["==","!="].includes(binary(n.parent))) destructive=true;
        if (name==="DialogLastCreated" || name==="DialogControlLastCreated") {
            if (!(n.parent.arguments?.[0]===n && (controls.has(call(n.parent)) || windows.has(call(n.parent))))) {
                lastReads.add(n.parent);
            }
        }
        if (tag(n)==="Identifier" && scalar.has(text(n))) {
            const key=text(n);
            if (!refs.has(key)) refs.set(key,[]);
            refs.get(key).push(n);
        }
        if (["DialogDestroy","DialogControlDestroy","DialogDestroyAll","DialogControlDestroyAll"].includes(call(n))) destructive=true;
        if (call(n)==="TriggerAddEventDialogControl" && text(n.arguments[2])!=="c_invalidDialogControlId") genericEvents=false;
        if (["=","-=","+=","*=","/=","%=","&=","|=","^="].includes(binary(n)) && ["Identifier","PropertyAccessExpression","ElementAccessExpression"].includes(tag(n.left))) {
            const id=text(n.left);
            if (bindable(id) && !["c_invalidDialogControlId","c_invalidDialogId","0"].includes(text(n.right)))
                writes.set(id,(writes.get(id)||0)+1);
        }
    }
    if (withChildren) {
        const nodes=[file];
        while (nodes.length) {
            const n=nodes.pop();
            inspect(n);
            sdk_utils.forEachChild(n,c=>{ nodes.push(c); });
        }
    }
    // Preserve Galaxy evaluation and precedence. Follow only earlier,
    // sole writes and bound expansion even in a doubling dependency DAG.
    function constantInteger(node,budget,literalLocals) {
        if (--budget.left<0) return null;
        switch (tag(node)) {
        case "Identifier": {
            const rhs=literalLocals.get(text(node));
            if (!rhs || rhs.end>node.pos) return null;
            const replacement=constantInteger(rhs,budget,literalLocals);
            return replacement===null ? null : "("+replacement+")";
        }
        case "NumericLiteral":
            return !text(node).includes(".") && Number.isSafeInteger(Number(text(node))) ? text(node) : null;
        case "ParenthesizedExpression": {
            const inner=constantInteger(node.expression,budget,literalLocals);
            return inner===null ? null : "("+inner+")";
        }
        case "PrefixUnaryExpression": {
            if (text(node.operator)!=="-") return null;
            const inner=constantInteger(node.operand,budget,literalLocals);
            return inner===null ? null : "-"+inner;
        }
        case "BinaryExpression": {
            if (!["+","-","*"].includes(binary(node))) return null;
            const a=constantInteger(node.left,budget,literalLocals), b=constantInteger(node.right,budget,literalLocals);
            return a===null || b===null ? null : a+" "+binary(node)+" "+b;
        }
        default:return null;
        }
    }
    function visit(fn) {
        const original=fn.body.statements, locals=new Set(fn.parameters.map(p=>text(p.name)));
        for (const n of original) if (tag(n)==="VariableDeclaration") locals.add(text(n.name));
        // A zero tick belongs to the running handler. It must remain in the
        // worker. A constructor for already-bound handles cannot yield during
        // Prepare or advance the restored handler a second time.
        const block=original.filter(n=>{
            const e=expr(n);
            return !(call(e)==="Wait" && !shadow.has("Wait") && !locals.has("Wait") &&
                e.arguments.length===2 && tag(e.arguments[0])==="NumericLiteral" &&
                Number(text(e.arguments[0]))===0 && text(e.arguments[1])==="c_timeGame");
        });
        const declarations=new Set(), values=new Map(), initialized=new Set();
        // The wait compiler rebuilds temporary panels at the recorded
        // phase, before it resumes companion workers. A second owner here
        // would invalidate the local IDs and restore later visual phases.
        const retiredHere=new Set();
        let suspends=false, directSetup=true;
        if (withChildren) {
            const pending=[fn.body];
            while (pending.length) {
                const node=pending.pop(), action=call(node);
                if (action==="Wait") suspends=true;
                if (tag(node)==="CallExpression" && (shadow.has(action) ||
                    (!reads.has(action) && !windows.has(action) && !controls.has(action) && !create.has(action) &&
                     !["DialogCreate","DialogLastCreated","DialogControlLastCreated","UISetCursorVisible"].includes(action))))
                    directSetup=false;
                if (action==="DialogDestroy" || action==="UMSL47_DialogDestroy")
                    retiredHere.add(text(node.arguments[0]));
                sdk_utils.forEachChild(node,child=>{pending.push(child);});
            }
        }
        if (suspends && text(fn.body).includes("libNtve_gf_CreateDialogItemImage")) {
            const panel=umsTransientPanel(text(fn),true);
            if (panel) retiredHere.add(JSON.parse(panel)[0]);
        }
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
        // The two implicit registers have independent lifetimes. Only an
        // unconditional creation statement in the same outer block can
        // supersede one. Calls inside its arguments still see the old ID.
        function lastEscapes(end) {
            let windowEnd=fn.body.end, controlEnd=fn.body.end;
            for (const stmt of original) {
                if (stmt.pos<end) continue;
                const action=expr(stmt), name=call(action);
                if (!name || !available(name) || collisions.has(name) ||
                    umsUIArities.get(name)!==action.arguments.length) continue;
                if (name==="DialogCreate") windowEnd=Math.min(windowEnd,stmt.end);
                if (create.has(name) && windowEnd<stmt.end) controlEnd=Math.min(controlEnd,stmt.end);
                if (controlEnd<fn.body.end) break;
            }
            return [...implicit].some(n=>n.pos>=end &&
                n.end<=(call(n)==="DialogLastCreated" ? windowEnd : controlEnd));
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
        // A replay helper has no access to the caller's stack. Specialize
        // standalone int arguments only when one dominating literal write
        // accounts for every assignment, including nested branches and loops.
        let literalLocals;
        function literalArgument(arg) {
            if (tag(arg)!=="Identifier" || !locals.has(text(arg))) return null;
            if (!literalLocals) {
                literalLocals=new Map();
                const ints=new Set(), rejected=new Set(), stack=[fn.body];
                for (const stmt of original) {
                    if (tag(stmt)==="VariableDeclaration" && text(stmt.type)==="int")
                        ints.add(text(stmt.name));
                }
                while (stack.length) {
                    const node=stack.pop();
                    sdk_utils.forEachChild(node,c=>{stack.push(c);});
                    if (tag(node)!=="Identifier" || !ints.has(text(node))) continue;
                    const id=text(node), parent=node.parent;
                    let rhs;
                    if (tag(parent)==="VariableDeclaration" && parent.name===node) {
                        if (parent.parent!==fn.body) rejected.add(id);
                        if (!parent.initializer) continue;
                        rhs=parent.initializer;
                    } else if (tag(parent)==="BinaryExpression" && parent.left===node &&
                            ["=","+=","-=","*=","/=","%=","&=","|=","^=","<<=",">>="].includes(binary(parent))) {
                        if (binary(parent)!=="=" || parent.parent?.parent!==fn.body ||
                                expr(parent.parent)!==parent) rejected.add(id);
                        rhs=parent.right;
                    } else {
                        if (["PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(parent)) &&
                                ["++","--"].includes(text(parent.operator))) rejected.add(id);
                        continue;
                    }
                    if (literalLocals.has(id)) rejected.add(id);
                    literalLocals.set(id,rhs);
                }
                for (const id of rejected) literalLocals.delete(id);
            }
            const value=literalLocals.get(text(arg));
            return value && value.end<=arg.pos ? constantInteger(value,{left:128},literalLocals) : null;
        }
        const stable=x=>{
            if (tag(x)==="Identifier") return !locals.has(text(x)) && !scalar.has(text(x)) && text(x).startsWith("c_");
            if (tag(x)==="CallExpression") return reads.has(call(x)) && available(call(x)) &&
                !["DialogGetHeight","DialogGetWidth"].includes(call(x)) && x.arguments.every(stable);
            if (tag(x)==="BinaryExpression") return pure(x) && stable(x.left) && stable(x.right);
            if (tag(x)==="PrefixUnaryExpression") return pure(x) && stable(x.operand);
            if (tag(x)==="ParenthesizedExpression") return stable(x.expression);
            return ["NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(x));
        };
        // The editor may set a background or style before writing the new ID.
        // Consume only direct operations on that LastCreated value. Keep the
        // original setter order when rebuilding a child without its parent.
        const position=new Map(original.map((stmt,i)=>[stmt,i]));
        // A pending worker may own the gap between creation and placement.
        // For an already bound child replay only placement with immutable
        // arguments. Keep the original wait entirely in the worker.
        const placements=new Map();
        function placementAfter(start,limit) {
            if (start+2>=limit) return false;
            const binding=expr(block[start+2]);
            if (binary(binding)!=="=" || !last(binding.right,"DialogControlLastCreated")) return false;
            const ctor=expr(block[start]), setter=expr(block[start+1]);
            if (call(ctor)!=="DialogControlCreate" || text(ctor.arguments[0])!==owner ||
                    call(setter)!=="DialogControlSetPosition" || !available(call(setter)) ||
                    setter.arguments.length!==5 || !last(setter.arguments[0],"DialogControlLastCreated") ||
                    !last(setter.arguments[1],"PlayerGroupAll")) return false;
            const gap=position.get(block[start+1])-position.get(block[start]);
            if ((gap!==1 && gap!==2) || position.get(block[start+2])-position.get(block[start+1])!==1)
                return false;
            const args=setter.arguments.slice(2).map(x=>stable(x) ? text(x) : literalArgument(x));
            if (args.some(value=>value===null)) return false;
            placements.set(block[start+1],"DialogControlSetPosition(DialogControlLastCreated(), PlayerGroupAll(), "+
                args.join(", ")+")");
            return true;
        }
        function bindingAfter(start,limit,child) {
            if (child && placementAfter(start,limit)) return start+2;
            const setter=child ? controls : windows;
            const getter=child ? "DialogControlLastCreated" : "DialogLastCreated";
            let j=start+1;
            while (j<limit) {
                const action=expr(block[j]), name=call(action);
                if (!setter.has(name)) break;
                if (name==="DialogControlFadeTransparency" &&
                        (action.arguments.length!==4 || tag(action.arguments[2])!=="NumericLiteral" ||
                         Number(text(action.arguments[2]))!==0)) return -1;
                if (!available(name) ||
                    !last(action.arguments[0],getter) || !action.arguments.slice(1).every(stable)) return -1;
                j++;
            }
            if (j>=limit || (j>start+1 && position.get(block[j])-position.get(block[start])!==j-start)) return -1;
            return j;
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
        // NativeLib label captions are recorded per seat at creation and
        // restored by UMSX_Appearance. Rebuild only the shell when formatting
        // depends on a dead stack frame. Never apply this to anonymous labels.
        const captions=new Set();
        function capturedCaption(n, action) {
            const args=action.arguments;
            if (!stamped || !withChildren || !genericEvents || counter ||
                call(action)!=="libNtve_gf_CreateDialogItemLabel" || args.length!==10 ||
                tag(args[8])!=="FalseKeyword" || !available("StringToText") ||
                call(args[6])!=="TextTimeFormat" || !available("TextTimeFormat") ||
                args[6].arguments.length!==2 || !stable(args[6].arguments[0]) ||
                !fn.parameters.some(p=>text(p.name)===text(args[6].arguments[1])) ||
                !args.every((a,k)=>k===0 || k===6 || pure(a))) return false;
            const start=block.indexOf(n);
            if (start<0 || expr(n)!==action) return false;
            const end=bindingAfter(start,block.length,true);
            if (end<0 || position.get(block[end])-position.get(n)!==end-start) return false;
            const bind=expr(block[end]);
            if (binary(bind)!=="=" || !last(bind.right,"DialogControlLastCreated")) return false;
            const id=text(bind.left);
            if (!bindable(id) || id.includes("[") || locals.has(id.split(".")[0]) || writes.get(id)!==1)
                return false;
            captions.add(args[6]);
            edits.push(args[6]);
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
                if (!args.slice(1).every(pure) && !capturedCaption(n,action)) return false;
                if (create.has(name)) {
                    if (target && declarations.has(target)) values.delete(target);
                    fresh=true;
                    if (target) handles.add(target);
                }
                return true;
            }
            if (name==="libNtve_gf_SetDialogItemAcceptMouse" && (args.length!==3 ||
                !["TrueKeyword","FalseKeyword"].includes(tag(args[1])) ||
                call(args[2])!=="PlayerGroupAll" || args[2].arguments.length || !available("PlayerGroupAll") ||
                !fresh || !last(args[0],"DialogControlLastCreated"))) return false;
            if (!controls.has(name) || !args.slice(1).every(pure)) return false;
            if (!handles.has(path(args[0])) && !(fresh && last(args[0],"DialogControlLastCreated"))) return false;
            // The include projection needs the original call until LastCreated
            // dominance is checked. Its emitter then installs the fade adapter.
            if (!stamped && name==="DialogControlFadeTransparency") edits.push(action.expression);
            return true;
        }
        function loop(n, visit=operation) {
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
                if (!n.statement.statements.every(visit) || values.get(key)!==i || integer(step.right)!==1 || integer(test.right)+(binary(test)==="<="?1:0)!==end) return false;
            }
            values.set(key,end);
            counter="";
            return true;
        }
        if (preset && genericEvents) {
            for(let i=0;i<original.length;i++) {
                const x=expr(original[i]);
                if(!preset.get(x) || collisions.has(call(x)) || [...collisions].some(name=>
                    name.startsWith("c_") || umsUIArities.has(name) || shadow.has(name) ||
                    ["PlayerGroupAll","Color","ColorWithAlpha","StringExternal","StringToText"].includes(name))) continue;
                const unique=id=>presetSlots.has(id) && writes.get(id)===1 && !collisions.has(id.split(".")[0]);
                const family=umsPresetFamily(original,i,preset,text,tag,call,literalArgument,unique);
                if(family) presetFamilies.set(family.owner,family);
            }
        }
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
            const boundAt=direct ? i : bindingAfter(i,block.length,false);
            if (boundAt<0) continue;
            const bind=expr(block[boundAt]);
            if (binary(bind)!=="=" || (!direct && !last(bind.right,"DialogLastCreated"))) continue;
            const key=path(bind.left);
            if (!key || (key.includes("[") && !(stamped && membersAllowed.has(key))) || locals.has(key.split(".")[0])) continue;
            owner=key;
            const before=new Map(values), ready=new Set(initialized);
            let stop=boundAt+1, valid=true;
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
                // Journaled presentation loops are not constructors. Verify
                // every touched slot, then leave the loop to the original
                // worker. Replaying a timed fade would restart its clock.
                if (stamped && fresh && tag(next)==="ForStatement" &&
                    tag(next.statement)==="Block" && next.statement.statements.length &&
                    next.statement.statements.every(stmt=>["DialogControlFadeTransparency",
                        "libNtve_gf_SetDialogItemRotation"].includes(call(expr(stmt))))) {
                    valid=loop(next,stmt=>{
                        const op=expr(stmt), method=call(op), args=op.arguments;
                        return available(method) && args.length===umsUIArities.get(method) &&
                            handles.has(path(args[0])) && args.slice(1).every(pure);
                    });
                    break;
                }
                if (!operation(next)) {
                    const op=call(a)||call(a?.right);
                    if (create.has(op) || tag(next)==="ForStatement") valid=false;
                    break;
                }
                stop++;
            }
            if (valid) {
                const changes=[...new Set(edits)].sort((a,b)=>b.pos-a.pos);
                const body=block.slice(i,stop).map(stmt=>{
                    let value=source.slice(stmt.pos,stmt.end);
                    for (const x of changes) {
                        if (x.pos<stmt.pos || x.end>stmt.end) continue;
                        const replacement=captions.has(x) ? 'StringToText("")' : tag(x)==="ExpressionStatement" ? "" : "UMSX_Fade";
                        value=value.slice(0,x.pos-stmt.pos)+replacement+value.slice(x.end-stmt.pos);
                    }
                    return value.trim();
                }).join("\n    ");
                // A child can disappear independently of the parent. Only
                // clone scalar, single-writer constructors whose arguments
                // are independent of the original handler's stack.
                if (withChildren && genericEvents && bindable(key) && writes.get(key)===1) {
                    const members=[];
                    let closed=scalar.has(key) && !destructive && !aliases.size;
                    bindings.add(bind);
                    for (let j=i+1;j<stop;j++) {
                        const x=expr(block[j]), assigned=binary(x)==="=";
                        const ctor=assigned ? x.right : x;
                        if (tag(block[j])==="ForStatement") closed=false;
                        if (!create.has(call(ctor)) || !available(call(ctor))) continue;
                        const previouslyClosed=closed;
                        closed=false;
                        const childAt=assigned ? j : bindingAfter(j,stop,true);
                        if (childAt<0) continue;
                        const bind=expr(block[childAt]);
                        if (binary(bind)!=="=" || (!assigned && !last(bind.right,"DialogControlLastCreated"))) continue;
                        const id=text(bind.left);
                        if (locals.has(id.split(".")[0]) || !bindable(id) || writes.get(id)!==1) continue;
                        if (text(ctor.arguments[0])!==key && !last(ctor.arguments[0],"DialogLastCreated")) continue;
                        const argsAfterParent=ctor.arguments.slice(1).map(arg=>
                            captions.has(arg) ? 'StringToText("")' : stable(arg) ? text(arg) : literalArgument(arg));
                        if (argsAfterParent.some(value=>value===null)) continue;
                        // A direct LastCreated parent is the same dialog only
                        // while the original constructor sequence cannot yield.
                        const directParent=text(ctor.arguments[0])===key;
                        const sameTurn=last(ctor.arguments[0],"DialogLastCreated") &&
                            !original.some(stmt=>stmt.pos>=block[i].end && stmt.end<=block[j].pos &&
                                call(expr(stmt))==="Wait");
                        if (!stamped && (membersAllowed.has(key) || membersAllowed.has(id)) &&
                            (!directParent && !sameTurn || aliases.size || !membersAllowed.has(id))) continue;
                        if ((directParent || sameTurn) && !members.includes(id)) {
                            bindings.add(bind);
                            bindings.add(ctor);
                            members.push(id);
                            const button=call(ctor)==="libNtve_gf_CreateDialogItemButton" && ctor.arguments.length===9;
                            const label=call(ctor)==="libNtve_gf_CreateDialogItemLabel" &&
                                ctor.arguments.length===10 && text(ctor.arguments[8])==="false";
                            if ((button || label) && ctor.arguments.slice(1).every(stable) &&
                                directSetup && !suspends && position.get(block[childAt])-position.get(block[i])===childAt-i) {
                                standardChildren.set(id,[text(fn.name),key,label ? "label" : "button"]);
                                // bindingAfter proved consecutive, stable setters targeting
                                // this creator. Only static all-seat art is reproducible.
                                if (button) for (const stmt of block.slice(j+1,childAt)) {
                                    const setter=expr(stmt);
                                    if (!artSetters.has(call(setter)) || setter.arguments.length!==3) continue;
                                    const [handle,value,group]=setter.arguments;
                                    if (last(handle,"DialogControlLastCreated") &&
                                        call(group)==="PlayerGroupAll" && !group.arguments.length &&
                                        available("PlayerGroupAll") && stable(value)) initialArt.add(handle);
                                }
                            }
                            closed=previouslyClosed && scalar.has(id);
                        }
                        const args=[key,...argsAfterParent].join(", ");
                        const invoke=call(ctor)+"("+args+");";
                        const setters=block.slice(j+1,childAt).map(stmt=>{
                            const action=expr(stmt);
                            if (!stamped && call(action)==="DialogControlFadeTransparency")
                                return "UMSX_Fade("+action.arguments.map(text).join(", ")+"); ";
                            return (placements.get(stmt) || text(action))+"; ";
                        });
                        children.set(id,[key,assigned ? id+"="+invoke : invoke+" "+setters.join("")+id+"=DialogControlLastCreated();"]);
                    }
                    if (closed && members.length) {
                        // Reject a second LastCreated binding, including one hidden
                        // behind a call that ended the UI-only projection.
                        for (const use of lastReads) {
                            if (use.pos<block[i].pos || use.end>fn.body.end || bindings.has(use)) continue;
                            const nextOwner=block.slice(stop).find(stmt=>{
                                const a=expr(stmt);
                                return call(a)==="DialogCreate" || call(a?.right)==="DialogCreate";
                            });
                            if (!nextOwner || use.pos<nextOwner.pos) { closed=false; break; }
                        }
                        if (closed) {
                            closures.set(key,members);
                            if (ctor.arguments.length===6 && ctor.arguments.every(stable) && !suspends)
                                panels.set(key,text(fn.name));
                        }
                    }
                }
                // Includes need generation stamps on every global written by
                // the projection. Unknown aliases must not receive a new ID.
                if (withChildren && genericEvents && !direct && !aliases.size &&
                    !(suspends && retiredHere.has(key)) &&
                    !block.slice(i,stop).some(s=>tag(s)==="ForStatement") &&
                    position.get(block[stop-1])-position.get(block[i])===stop-i-1) {
                    const outputs=[...handles].filter(h=>!locals.has(h));
                    // path() resolves an index only for a proven nonnegative
                    // integer. Distinct slots must account for every writer.
                    registered.set(key,outputs);
                    if (stamped && outputs.length===1 && !outputs[0].includes("[") &&
                        children.get(outputs[0])?.[0]===key && writes.get(key)===1 &&
                        writes.get(outputs[0])===1 && !retiredHere.has(key)) {
                        const makes=block.slice(boundAt+1,stop).map(expr).filter(a=>
                            create.has(call(a)) || create.has(call(a?.right)));
                        const label=makes[0], args=label?.arguments;
                        if(makes.length===1 && call(label)==="libNtve_gf_CreateDialogItemLabel" &&
                            args.length===10 && (last(args[0],"DialogLastCreated") || path(args[0])===key) &&
                            tag(args[8])==="FalseKeyword" &&
                            call(args[7])==="ColorWithAlpha" && args[7].arguments.length===4 &&
                            args[7].arguments.every(a=>tag(a)==="NumericLiteral" && Number(text(a))===0) &&
                            !lastEscapes(block[stop-1].end) &&
                            !["DialogLastCreated","DialogControlLastCreated","ColorWithAlpha",call(label)].some(n=>
                                shadow.has(n) || collisions.has(n)))
                            singleLabels.set(outputs[0],{owner:key,constructor:label});
                    }
                }
                recipes.set(key,"\n    "+prefix.concat(body.trim()).join("\n    "));
            }
            values.clear(); initialized.clear();
            before.forEach((v,k)=>values.set(k,v)); ready.forEach(k=>initialized.add(k));
            handles.clear(); aliases.clear(); edits.length=0; owner=""; fresh=false; counter="";
        }
    }
    for (const fn of functions) {
        if(text(fn.body).includes("DialogCreate") ||
           (preset && fn.body.statements.some(s=>preset.get(expr(s))))) visit(fn);
    }
    const presets={};
    for (const [id,family] of presetFamilies) {
        if (ambiguous.has(id) || recipes.has(id) || [...family.members.keys()].some(k=>children.has(k))) continue;
        recipes.set(id,family.recipe);
        for(const [key,value] of family.members) children.set(key,value);
        presets[id]=[family.helper,[...family.members.keys()],family.links];
    }
    for (const key of ambiguous) recipes.delete(key);
    const dialogs=Object.fromEntries(recipes);
    if (!withChildren) return JSON.stringify(dialogs);
    for (const [id,[key]] of children) if (!recipes.has(key)) children.delete(id);
    // Only retire a whole tree when every scalar reference is accounted for.
    // Unknown consumers, helper aliases and later resets must stay live.
    const init=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && text(n.name)==="InitGlobals");
    const startup=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && text(n.name)==="InitMap");
    const initCalls=[];
    if (closures.size) {
        const scan=[file];
        while (scan.length) {
            const n=scan.pop();
            if (tag(n)==="Identifier" && text(n)==="InitGlobals" && tag(n.parent)!=="FunctionDeclaration") initCalls.push(n);
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
        }
    }
    const initOnce=init.length===1 && startup.length===1 && initCalls.length===1 &&
        call(initCalls[0].parent)==="InitGlobals" && initCalls[0].parent.parent?.parent===startup[0].body;
    // A write-only copy can be rebound without registering the same widget twice.
    // Require one scalar assignment and account for every reference in the map.
    const copiedControls={};
    function controlCopy(node) {
        const assign=node.parent, dest=text(assign.left);
        if(!allowCopies || stamped || profileOnly || binary(assign)!=="=" || assign.right!==node ||
           tag(assign.left)!=="Identifier" || tag(assign.parent)!=="ExpressionStatement" ||
           !scalar.has(dest) || collisions.has(dest) || collisions.has(text(node)) ||
           writes.get(dest)!==1 || dest===text(node)) return false;
        for(const ref of refs.get(dest)||[]) {
            const p=ref.parent;
            if(ref===assign.left) continue;
            if(tag(p)==="VariableDeclaration" && p.name===ref && p.parent===file &&
               text(p.type)==="int" && !p.initializer) continue;
            if(initOnce && binary(p)==="=" && p.left===ref && text(p.right)==="c_invalidDialogControlId" &&
               p.parent?.parent===init[0].body) continue;
            return false;
        }
        copiedControls[dest]=text(node);
        return true;
    }
    function privateUse(node,isChild) {
        const p=node.parent;
        if (tag(p)==="VariableDeclaration") return p.parent===file && p.name===node && !p.initializer && text(p.type)==="int";
        if (isChild && binary(p)==="=" && p.right===node && controlCopy(node)) return true;
        if (binary(p)==="=" && p.left===node) {
            if (bindings.has(p)) return true;
            const sentinel=isChild?"c_invalidDialogControlId":"c_invalidDialogId";
            if (!initOnce || ![sentinel,"0"].includes(text(p.right))) return false;
            let block=p;
            while (block && tag(block)!=="FunctionDeclaration") block=block.parent;
            return block===init[0];
        }
        if (call(p) && p.arguments[0]===node && !shadow.has(call(p))) {
            return (isChild ? controls : windows).has(call(p)) || (!isChild && bindings.has(p));
        }
        if (["==","!="].includes(binary(p))) {
            const other=p.left===node?p.right:p.left;
            return text(other)==="0" || (tag(other)==="Identifier" && text(other)===text(node)) ||
                (isChild && call(other)==="EventDialogControl" && !shadow.has(call(other)));
        }
        return false;
    }
    for (const [key,members] of closures) {
        if (!recipes.has(key) || !refs.get(key)?.every(n=>privateUse(n,false)) ||
            members.some(id=>children.get(id)?.[0]!==key || !refs.get(id)?.every(n=>privateUse(n,true)))) closures.delete(key);
    }
    // A LastCreated read can alias any live button after another function
    // returns. Only allow proven constructor bindings or plain flag writes.
    const owners=new Map();
    for (const [name,nodes] of references) {
        if (!ownerNames.has(name)) continue;
        const creates=nodes.filter(n=>binary(n.parent)==="=" && n.parent.left===n &&
            call(n.parent.right)==="TriggerCreate" && tag(n.parent.right.arguments[0])==="StringLiteral");
        if (creates.length!==1) continue;
        const callback=text(creates[0].parent.right.arguments[0]).slice(1,-1);
        // Any second registration, indirect escape or explicit activation
        // invalidates the once-only ownership proof.
        if (owners.has(callback) || !nodes.every(n=>n===creates[0] ||
            (tag(n.parent)==="VariableDeclaration" && n.parent.parent===file && n.parent.name===n) ||
            (call(n.parent)==="TriggerAddEventMapInit" && n.parent.arguments[0]===n)))
            owners.set(callback,null);
        else owners.set(callback,name);
    }
    const profileTails=new Map();
    if (profileOnly || (!stamped && source.includes("BankLastCreated"))) {
        const labels=[];
        const setter="libNtve_gf_SetDialogItemText";
        const allowed=new Set(["PlayerGroupActive","PlayerGroupNextPlayer","BankLoad","Wait",
            "BankLastCreated","BankValueGetAsInt",setter,"DialogControlLastCreated","StringExternal","StringToText"]);
        if(![...allowed].some(name=>shadow.has(name) || collisions.has(name)))
        for(const fn of functions) {
            const callback=text(fn.name), trigger=owners.get(callback);
            if(!trigger || activations.get(callback)!==1 ||
               !references.get(callback)?.every(n=>tag(n.parent)==="FunctionDeclaration") ||
               references.get(trigger).filter(n=>call(n.parent)==="TriggerAddEventMapInit").length!==1) continue;
            const body=fn.body.statements;
            for(let i=0;i<body.length;i++) {
                const bind=expr(body[i]);
                if(!bindings.has(bind) || call(bind.right)!=="DialogControlLastCreated") continue;
                const id=text(bind.left), parent=children.get(id)?.[0];
                if(!closures.get(parent)?.includes(id) || collisions.has(id) || writes.get(id)!==1) continue;
                const todo=body.slice(i+1);
                let use=null, valid=true;
                while(todo.length && valid) {
                    const node=todo.pop(), name=call(node);
                    if(name && !allowed.has(name)) valid=false;
                    if(name==="DialogControlLastCreated") {
                        if(use || call(node.parent)!==setter || node.parent.arguments[0]!==node ||
                           node.arguments.length || tag(node.parent.parent)!=="ExpressionStatement") valid=false;
                        use=node;
                    }
                    sdk_utils.forEachChild(node,c=>{todo.push(c);});
                }
                if(valid && use) {
                    labels.push([trigger,id]);
                    // Keep the worker in charge of the loop. The UI recipe ends
                    // at the label binding and must never replay profile reads.
                    const locals=new Set(body.filter(s=>tag(s)==="VariableDeclaration" &&
                        ["int","playergroup"].includes(text(s.type)) && !s.initializer).map(s=>text(s.name)));
                    let loads=0, reads=0, setters=0;
                    const tail=body.slice(i+1);
                    while(tail.length && valid) {
                        const n=tail.pop(), op=binary(n);
                        if(op && !["==","!=","<",">","<=",">="].includes(op) &&
                           !(op==="=" && tag(n.left)==="Identifier" && locals.has(text(n.left)))) valid=false;
                        if(["VariableDeclaration","PostfixUnaryExpression"].includes(tag(n)) ||
                           (tag(n)==="PrefixUnaryExpression" && !["-1","- 1"].includes(text(n)))) valid=false;
                        if(call(n)==="BankLoad") loads++;
                        if(call(n)==="BankValueGetAsInt") reads++;
                        if(call(n)===setter) setters++;
                        sdk_utils.forEachChild(n,c=>{tail.push(c);});
                    }
                    if(valid && loads===1 && reads===1 && setters===1)
                        profileTails.set(fn,{id,end:i+1});
                }
            }
        }
        if(profileOnly) return JSON.stringify(labels);
    }
    const safeImplicit=[...implicit].every(n=>initialArt.has(n) || bindings.has(n.parent) ||
        (n.parent.arguments?.[0]===n && !shadow.has(call(n.parent)) &&
         (call(n)==="DialogControlLastCreated" ? flags.has(call(n.parent)) : windows.has(call(n.parent)))));
    const flagControls={};
    if (safeImplicit) for (const [id,[callback,key,kind]] of standardChildren) {
        if (!closures.get(key)?.includes(id)) continue;
        const setters=refs.get(id).map(n=>n.parent).filter(p=>call(p) && !flags.has(call(p)));
        if (setters.some(p=>kind!=="label" || call(p)!=="libNtve_gf_SetDialogItemText" ||
            p.arguments.length!==3 || call(p.arguments[2])!=="PlayerGroupAll" ||
            p.arguments[2].arguments.length!==0 || shadow.has("PlayerGroupAll"))) continue;
        if (!references.get(callback)?.every(n=>tag(n.parent)==="FunctionDeclaration")) continue;
        if (activations.get(callback)===1 && owners.get(callback)) flagControls[id]=[callback,owners.get(callback),kind,setters.length];
    }
    // A standalone startup callback may yield between creation and binding.
    // Prove the whole body, including every implicit register use. Reads in
    // unrelated threads cannot observe this callback's LastCreated register.
    const stagedImages={};
    for(const fn of functions) {
        const callback=text(fn.name), trigger=owners.get(callback);
        if(!trigger || activations.get(callback)!==1 ||
           !references.get(callback)?.every(n=>tag(n.parent)==="FunctionDeclaration")) continue;
        // A staged family is indivisible. Reject branchy construction, mutable
        // dimensions, helpers with effects and unknown reads of LastCreated.
        const dims=new Set(), ready=new Map(), steps=[];
        const number=n=>tag(n)==="NumericLiteral" || (tag(n)==="Identifier" && ready.has(text(n)));
        const anchor=n=>tag(n)==="Identifier" && /^c_anchor\w+$/.test(text(n));
        const all=n=>call(n)==="PlayerGroupAll" && !n.arguments.length && !shadow.has("PlayerGroupAll");
        const caption=n=>["StringToText","StringExternal"].includes(call(n)) &&
            !shadow.has(call(n)) && n.arguments.length===1 && tag(n.arguments[0])==="StringLiteral";
        const profile=profileTails.get(fn);
        const stmts=fn.body.statements.slice(0,profile?.end);
        let guarded=false, started=false;
        if(!stmts.every((stmt,i)=>{
            if(profile && !guarded && !started && tag(stmt)==="VariableDeclaration" &&
                text(stmt.type)==="playergroup" && !stmt.initializer && !scalar.has(text(stmt.name))) return true;
            if(!guarded && !started && tag(stmt)==="VariableDeclaration" && text(stmt.type)==="int" &&
                !stmt.initializer && !scalar.has(text(stmt.name))) {
                dims.add(text(stmt.name)); return true;
            }
            const x=expr(stmt);
            if(!x) {
                if(i===stmts.length-1 && tag(stmt)==="ReturnStatement")
                    return tag(stmt.expression)==="TrueKeyword";
                const body=stmt.thenStatement?.statements;
                if(guarded || started || tag(stmt)!=="IfStatement" || stmt.elseStatement ||
                    text(stmt.expression)!=="!runActions" || body?.length!==1 ||
                    tag(body[0])!=="ReturnStatement" || tag(body[0].expression)!=="TrueKeyword") return false;
                guarded=true; return true;
            }
            if(!started && !guarded && binary(x)==="=" && dims.has(text(x.left)) &&
                !ready.has(text(x.left)) && constantInteger(x.right,{left:128},ready)!==null) {
                ready.set(text(x.left),x.right); return true;
            }
            started=true;
            if(call(x)==="Wait") return !shadow.has("Wait") && x.arguments.length===2 &&
                tag(x.arguments[0])==="NumericLiteral" && text(x.arguments[1])==="c_timeGame";
            steps.push(x); return true;
        })) continue;
        if(steps.length<4 || call(steps[0])!=="DialogCreate" || steps[0].arguments.length!==6 ||
            !steps[0].arguments.every((n,i)=>["NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n)) ||
                anchor(n) || ((i===3 || i===4) && tag(n)==="PrefixUnaryExpression" &&
                    text(n.operator)==="-" && tag(n.operand)==="NumericLiteral" &&
                    constantInteger(n,{left:2},ready)!==null))) continue;
        const parent=text(steps[1].left), members=closures.get(parent);
        if(!members || !bindings.has(steps[1]) || call(steps[1].right)!=="DialogLastCreated") continue;
        const made=new Map(), constructors=new Set(), results=[];
        function setter(x,id,kind) {
            const name=call(x), args=x.arguments;
            if(!name || shadow.has(name) || text(args[0])!==id) return false;
            if(kind==="label" && name==="libNtve_gf_SetDialogItemStyle")
                return args.length===3 && tag(args[1])==="StringLiteral";
            // The typed observer captures the evaluated text per recipient.
            // Inside the builder only a side-effect-free literal may be replayed.
            if(kind==="label" && name==="libNtve_gf_SetDialogItemText")
                return args.length===3 && (x.pos<fn.pos || x.end>fn.end || caption(args[1]));
            if(name==="DialogControlSetSize" && kind==="image")
                return args.length===4 && args.slice(2).every(v=>tag(v)==="NumericLiteral" ||
                    (v.pos>=fn.pos && v.end<=fn.end && number(v)));
            // Later mutations are journaled after argument evaluation. Never
            // replay a dynamic lookup or player expression in the constructor.
            const later=x.pos<fn.pos || x.end>fn.end;
            if(name==="libNtve_gf_SetDialogItemImage" && kind==="image")
                return args.length===3 && (later || tag(args[1])==="StringLiteral");
            if(name==="DialogControlSetPosition")
                return args.length===5 && (later || (all(args[1]) && anchor(args[2]) &&
                    number(args[3]) && number(args[4])));
            if(name==="DialogControlFadeTransparency")
                return args.length===4 && args.slice(2).every(v=>tag(v)==="NumericLiteral");
            return flags.has(name) && args.length===3;
        }
        let ok=true;
        for(let i=2;i<steps.length;i++) {
            const x=steps[i], name=call(x), args=x.arguments;
            if(!name || shadow.has(name)) {ok=false;break;}
            if(panelWrite(x) && text(args[0])===parent &&
                args.slice(1).every((v,k)=>name==="DialogSetVisible" && k===0 ? all(v) :
                    ["TrueKeyword","FalseKeyword","NumericLiteral"].includes(tag(v)))) continue;
            const key=text(args[0]);
            if(made.has(key) && setter(x,key,made.get(key))) continue;
            if(key!==parent) {ok=false;break;}
            let kind;
            if(name==="DialogControlCreate" && args.length===2 && text(args[1])==="c_triggerControlTypeImage") {
                kind="image";
                const pos=steps[i+1];
                if(call(pos)==="DialogControlSetPosition" && !shadow.has(call(pos))) {
                    const a=pos.arguments;
                    if(a.length!==5 || call(a[0])!=="DialogControlLastCreated" || !all(a[1]) ||
                        !anchor(a[2]) || !number(a[3]) || !number(a[4])) {ok=false;break;}
                    i++;
                }
            } else if(name==="libNtve_gf_CreateDialogItemButton" && args.length===9 &&
                number(args[1]) && number(args[2]) && anchor(args[3]) && number(args[4]) && number(args[5]) &&
                caption(args[6]) && caption(args[7]) && tag(args[8])==="StringLiteral") kind="button";
            else if(name==="libNtve_gf_CreateDialogItemLabel" && args.length===10 &&
                number(args[1]) && number(args[2]) && anchor(args[3]) && number(args[4]) && number(args[5]) &&
                caption(args[6]) && call(args[7])==="Color" && !shadow.has("Color") &&
                args[7].arguments.length===3 && args[7].arguments.every(v=>tag(v)==="NumericLiteral") &&
                tag(args[8])==="FalseKeyword" && tag(args[9])==="NumericLiteral" &&
                Number(text(args[9]))===0) kind="label";
            else {ok=false;break;}
            const bind=steps[++i], id=text(bind?.left);
            if(!bindings.has(bind) || call(bind.right)!=="DialogControlLastCreated" ||
                members[made.size]!==id || made.has(id)) {ok=false;break;}
            made.set(id,kind); constructors.add(x);
        }
        if(!ok || made.size!==members.length ||
           !refs.get(parent).every(n=>!call(n.parent) || constructors.has(n.parent) || panelWrite(n.parent))) continue;
        for(const [id,kind] of made) {
            const sites=refs.get(id).map(n=>n.parent).filter(n=>call(n));
            if(!sites.every(x=>setter(x,id,kind)) || (kind==="image" && !sites.length)) break;
            const moving=sites.some(n=>call(n)==="DialogControlFadeTransparency" && Number(text(n.arguments[2]))>0);
            const placed=sites.some(n=>call(n)==="DialogControlSetPosition");
            results.push([id,[callback,trigger,kind,sites.length,moving,members,placed]]);
        }
        if(profile && (members[members.length-1]!==profile.id || made.get(profile.id)!=="label")) continue;
        if(results.length===members.length) for(const [id,row] of results) {
            if(profile) row.push(profile.id);
            stagedImages[id]=row;
        }
    }
    const flagPanels={};
    const safePanel=[...implicit].every(n=>call(n)!=="DialogLastCreated" ||
        bindings.has(n.parent) || panelWrite(n.parent));
    if (safePanel) for (const [key,callback] of panels) {
        if (!closures.get(key)?.every(id=>flagControls[id]?.[0]===callback)) continue;
        if (!refs.get(key).every(n=>!call(n.parent) || bindings.has(n.parent) || panelWrite(n.parent))) continue;
        flagPanels[key]=closures.get(key);
    }
    const inheritedLabels=umsSingleLabels(file,source,singleLabels,shadow,collisions);
    const startupSlots=destructive || stamped ? {} :
        umsStartupSlots(file,functions,tag,text,call,binary,expr,owners,activations,references,shadow,collisions);
    const localPanels=destructive || stamped ? [] :
        umsLocalPanels(file,functions,tag,text,call,binary,expr,owners,activations,references,shadow,collisions);
    const playerImages=destructive || stamped || !source.includes("PlayerGroupNextPlayer") ? [] :
        umsPlayerImages(file,functions,tag,text,call,binary,expr,owners,activations,references,shadow,collisions);
    return JSON.stringify({playerImages,copiedControls,localPanels,startupSlots,inheritedLabels,presets,stagedImages,flagPanels,flagControls,dialogs,children:Object.fromEntries(children),privateDialogs:Object.fromEntries(closures),registered:Object.fromEntries(registered)});
}

// Only native constructors with immutable arguments may run again in the
// gap before LastCreated is assigned. Arbitrary helpers and expressions
// have no such guarantee, even if they return the same Galaxy type.
function umsPendingUI(text, delay="0") {
    const clock="void Tick(){Wait("+delay+",c_timeGame);}";
    const tick=umsAnalysisFile("tick.galaxy",clock);
    if (tick.parseDiagnostics.length || tick.additionalSyntacticDiagnostics.length ||
        tick.statements.length!==1 || tick.statements[0].body?.statements.length!==1) return null;
    const wait=tick.statements[0].body.statements[0].expression;
    if (wait?.arguments?.length!==2) return null;
    let duration=wait.arguments[0];
    while (sdk_utils.getKindName(duration.kind)==="ParenthesizedExpression") duration=duration.expression;
    if (sdk_utils.getKindName(duration.kind)!=="NumericLiteral" ||
        !/^0(?:[.]0+)?$/.test(clock.slice(duration.pos,duration.end).trim())) return null;
    const file=umsAnalysisFile("pending.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? text.slice(n.pos,n.end).trim() : "";
    const stmts=file.statements[0]?.body?.statements;
    if (!stmts || ![2,3].includes(stmts.length) || !stmts.every(n=>tag(n)==="ExpressionStatement")) return null;
    const ctor=stmts[0].expression, bind=stmts[stmts.length-1].expression;
    if (tag(ctor)!=="CallExpression" || tag(bind)!=="BinaryExpression" ||
        spell(bind.operatorToken)!=="=" ||
        tag(bind.right)!=="CallExpression" || bind.right.arguments.length) return null;
    const fn=spell(ctor.expression);
    const button=fn==="libNtve_gf_CreateDialogItemButton", label=fn==="libNtve_gf_CreateDialogItemLabel";
    const child=fn==="DialogControlCreate" || button || label;
    if (!child && fn!=="DialogCreate") return null;
    if (spell(bind.right.expression)!==(child?"DialogControlLastCreated":"DialogLastCreated")) return null;
    const args=ctor.arguments;
    const constants=[];
    function handle(n) {
        const indices=[];
        while (tag(n)==="ElementAccessExpression") {
            let idx=n.argumentExpression;
            while (tag(idx)==="ParenthesizedExpression") idx=idx.expression;
            if (tag(idx)==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(spell(idx))) {
                indices.unshift([true,spell(idx)]);
            } else if (tag(idx)==="Identifier") {
                indices.unshift([false,spell(idx)]);
            } else return null;
            n=n.expression;
        }
        return tag(n)==="Identifier" ? [spell(n),indices] : null;
    }
    const target=handle(bind.left), parent=child?handle(args[0]):null;
    if (!target || (child && (!parent || target[0]===parent[0]))) return null;
    function literal(n) {
        if (tag(n)==="ParenthesizedExpression") return literal(n.expression);
        if (tag(n)==="PrefixUnaryExpression") return spell(n.operator)==="-" && literal(n.operand);
        if (tag(n)==="Identifier") { constants.push(spell(n)); return true; }
        return tag(n)==="NumericLiteral";
    }
    function textArgument(n) {
        return tag(n)==="CallExpression" && ["StringExternal","StringToText"].includes(spell(n.expression))
            && n.arguments.length===1 && tag(n.arguments[0])==="StringLiteral";
    }
    // Evaluate a computed caption once on the original path. Never read a
    // price or counter again on resume, even if its owning global changed.
    let caption=null;
    function captionTerm(n) {
        if (tag(n)==="ParenthesizedExpression") return captionTerm(n.expression);
        if (tag(n)==="BinaryExpression" && spell(n.operatorToken)==="+")
            return captionTerm(n.left) && captionTerm(n.right);
        if (textArgument(n)) return true;
        if (tag(n)!=="CallExpression" || spell(n.expression)!=="IntToText" || n.arguments.length!==1)
            return false;
        const value=n.arguments[0];
        return tag(value)==="Identifier" || (tag(value)==="ElementAccessExpression" &&
            tag(value.expression)==="Identifier" && tag(value.argumentExpression)==="NumericLiteral");
    }
    function colorArgument(n) {
        if (tag(n)!=="CallExpression") return false;
        const name=spell(n.expression);
        return (name==="Color" && n.arguments.length===3 || name==="ColorWithAlpha" && n.arguments.length===4)
            && n.arguments.every(literal);
    }
    if (child) {
        if (button || label) {
            if (args.length!==(button?9:10) || !args.slice(1,6).every(literal)) return null;
            if (!textArgument(args[6])) {
                if (!captionTerm(args[6])) return null;
                caption=args[6];
            }
            if (button && (!textArgument(args[7]) || tag(args[8])!=="StringLiteral")) return null;
            if (label && (!colorArgument(args[7]) || !["false","true"].includes(spell(args[8])) || !literal(args[9]))) return null;
        } else if (args.length!==2 || !literal(args[1])) return null;
    } else if (args.length!==6 || !args.slice(0,5).every(literal) || !["true","false"].includes(spell(args[5]))) return null;
    let setup="";
    if (stmts.length===3) {
        const call=stmts[1].expression;
        if (!child || tag(call)!=="CallExpression" || spell(call.expression)!=="DialogControlSetPosition" ||
            call.arguments.length!==5) return null;
        const [getter,group,...coords]=call.arguments;
        if (tag(group)!=="CallExpression" || spell(group.expression)!=="PlayerGroupAll" ||
            group.arguments.length || !coords.every(literal)) return null;
        if (tag(getter)==="CallExpression" && spell(getter.expression)==="DialogControlLastCreated" &&
            !getter.arguments.length) {
            setup=text.slice(call.pos,getter.pos)+"uwHandoffNew"+text.slice(getter.end,call.end)+";";
        } else if (tag(getter)==="Identifier" && spell(getter)===spell(bind.left)) {
            // The assignment follows the setter. The author is targeting
            // the old slot, even if it is still empty on the first run.
            setup=spell(call)+";";
        } else return null;
    }
    const recipe=caption ? text.slice(ctor.pos,caption.pos).trimStart()+"uwHandoffText"+
        text.slice(caption.end,ctor.end) : spell(ctor);
    return JSON.stringify([child,spell(bind.left),[target,parent].filter(Boolean),recipe,constants,setup,spell(caption)]);
}

// Guard the projected creation statement itself, before any use of LastCreated.
// Never touch an author's handler or evaluate the constructor arguments again.
function umsGuardDialogRecipe(body, identity, names, releasePair=false) {
    const source="void Project(){"+body+"\n}";
    const file=umsAnalysisFile("projection.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const constructors=new Set(JSON.parse(names));
    const owner="umsPair"+identity;
    let cleanup=0;
    const edits=[], nodes=[file];
    while (nodes.length) {
        const node=nodes.pop();
        sdk_utils.forEachChild(node,child=>{nodes.push(child);});
        if (tag(node)!=="ExpressionStatement") continue;
        const expr=node.expression;
        const assigns=tag(expr)==="BinaryExpression" && text(expr.operatorToken)==="=";
        const invoke=assigns ? expr.right : expr;
        if (tag(invoke)!=="CallExpression" || !constructors.has(text(invoke.expression))) continue;
        const message='"Widget constructor failed '+identity+' '+text(invoke.expression)+'"';
        const fail='DataTableSetString(true,"UMS.VerifyError",'+message+'); return;';
        let value="if ("+text(invoke)+"<=0) { "+fail+" }";
        if (releasePair && !assigns && ["libNtve_gf_CreateDialogItemImage","UMSX_libNtve_gf_CreateDialogItemImage"].includes(text(invoke.expression))) {
            // The projected pair has not been published yet. Never leave a
            // newly created, visible window behind on child allocation failure.
            value=owner+"=DialogLastCreated();\n    if ("+text(invoke)+"<=0) { UMSX_DialogDestroy("+owner+"); "+fail+" }";
            cleanup++;
        }
        if (assigns) {
            // Projection allows constant array offsets and simple local cursors.
            // Avoid re-evaluating an arbitrary lvalue even if future recipes widen.
            const stack=[expr.left];
            while (stack.length) {
                const child=stack.pop();
                if (["CallExpression","PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(child))) return null;
                sdk_utils.forEachChild(child,x=>{stack.push(x);});
            }
            value="{ "+text(node)+" if ("+text(expr.left)+"<=0) { "+fail+" } }";
        }
        edits.push([node.pos,node.end,value]);
    }
    let out=source;
    for (const [start,end,edit] of edits.sort((a,b)=>b[0]-a[0]))
        out=out.slice(0,start)+edit+out.slice(end);
    if (releasePair && (cleanup!==1 || body.includes(owner))) return null;
    return (releasePair ? "\n    int "+owner+";" : "")+out.slice("void Project(){".length,-2);
}

// A saved selection references an array slot, never a later control ID.
// Account for every writer including declaration initializers and nested
// assignments. Unknown origins and shadowing invalidate the proof.
function umsControlOrigins(source, dimensions, external) {
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const rank=new Map(JSON.parse(dimensions)), unsafe=new Set(JSON.parse(external));
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const declared=new Set(), origins=new Map(), mixed=new Set();
    function unwrap(n) {
        while (tag(n)==="ParenthesizedExpression") n=n.expression;
        return n;
    }
    function slot(n) {
        let count=0;
        n=unwrap(n);
        while (tag(n)==="ElementAccessExpression") {
            count++;
            n=unwrap(n.expression);
        }
        if (tag(n)!=="Identifier" || !rank.has(text(n))) return "";
        const name=text(n);
        if (rank.get(name)!==count) unsafe.add(name);
        return name;
    }
    function write(dest,rhs) {
        if (!dest) return;
        rhs=unwrap(rhs);
        if (tag(rhs)==="NumericLiteral" && text(rhs)==="0") return;
        if (tag(rhs)==="Identifier" && text(rhs)==="c_invalidDialogControlId") return;
        let src=slot(rhs);
        if (!rank.get(dest) && tag(rhs)==="CallExpression" && !rhs.arguments.length &&
            tag(rhs.expression)==="Identifier" && text(rhs.expression)==="EventDialogControl") src="EventDialogControl";
        if (!src || src===dest || (origins.has(dest) && origins.get(dest)!==src)) mixed.add(dest);
        else origins.set(dest,src);
    }
    const todo=[file];
    while (todo.length) {
        const node=todo.pop(), kind=tag(node);
        sdk_utils.forEachChild(node,c=>{todo.push(c);});
        if (["VariableDeclaration","Parameter","ParameterDeclaration","FunctionDeclaration"].includes(kind) && node.name) {
            const name=text(node.name);
            if (name==="EventDialogControl" || name==="c_invalidDialogControlId") unsafe.add(name);
            if (!rank.has(name)) continue;
            if (kind!=="VariableDeclaration" || node.parent!==file || declared.has(name)) unsafe.add(name);
            else {
                declared.add(name);
                if (node.initializer) write(name,node.initializer);
            }
        }
        if (kind==="BinaryExpression") {
            const op=text(node.operatorToken);
            if (op==="=") write(slot(node.left),node.right);
            else if (["+=","-=","*=","/=","%=","&=","|=","^=","<<=",">>="].includes(op)) {
                const name=slot(node.left);
                if (name) unsafe.add(name);
            }
        }
        if (["PrefixUnaryExpression","PostfixUnaryExpression"].includes(kind) && node.operand &&
            node.operator && ["++","--"].includes(text(node.operator))) unsafe.add(slot(node.operand));
    }
    if (unsafe.has("c_invalidDialogControlId")) return "[]";
    return JSON.stringify([...origins].filter(([dest,src])=>
        declared.has(dest) && !mixed.has(dest) && !unsafe.has(dest) && !unsafe.has(src) &&
        (src==="EventDialogControl" || (declared.has(src) && rank.get(src)>0 && !origins.has(src)))));
}

// Specialize a UI-only helper at a literal call site. Only direct statements
// from one block may consume the two LastCreated results.
function umsImageBuilders(source, withOwnership=false, hideControl=false) {
    const pairSites=new Map();
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" ? text(n.expression) : "";
    const assignment=n=>tag(n)==="BinaryExpression" && text(n.operatorToken)==="=";
    const expr=n=>tag(n)==="ExpressionStatement" ? n.expression : null;
    const functions=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body);
    const shadow=new Set(functions.map(f=>text(f.name)));
    const globals=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration").map(n=>text(n.name)));
    const image="libNtve_gf_CreateDialogItemImage";
    const actions=new Set(["DialogCreate","DialogSetVisible","DialogSetImageVisible",image]);
    const pure=new Set(["DialogLastCreated","PlayerGroupAll","StringToText","Color","ColorWithAlpha"]);
    if ([...actions,...pure,"DialogControlLastCreated"].some(name=>shadow.has(name))) return "{}";
    const recipes=new Map(), candidates=new Map(), used=new Map();
    function literal(n) {
        return ["NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))
            || (tag(n)==="PrefixUnaryExpression" && text(n.operator)==="-" && tag(n.operand)==="NumericLiteral");
    }
    function render(n,params,locals) {
        if (literal(n)) return text(n);
        if (tag(n)==="Identifier") {
            if (params.has(text(n))) return params.get(text(n));
            if (text(n).startsWith("c_") && !locals.has(text(n))) return text(n);
        }
        if (pure.has(call(n))) {
            const args=n.arguments.map(a=>render(a,params,locals));
            if (args.every(Boolean)) return call(n)+"("+args.join(", ")+")";
        }
        return null;
    }
    function project(fn,params) {
        const statements=fn.body.statements, locals=new Set(), lines=[];
        let created=false, child=false;
        for (const stmt of statements) {
            if (tag(stmt)==="VariableDeclaration" && text(stmt.type)==="int" && !stmt.initializer) {
                locals.add(text(stmt.name));
                continue;
            }
            if (tag(stmt)==="ReturnStatement" && stmt===statements.at(-1) &&
                    (!stmt.expression || locals.has(text(stmt.expression)))) continue;
            const n=expr(stmt);
            if (assignment(n) && locals.has(text(n.left)) && tag(n.right)==="Identifier" &&
                    text(n.right).startsWith("c_")) continue;
            const name=call(n);
            if (!actions.has(name)) return null;
            if (name==="DialogCreate") {
                if (created) return null;
                created=true;
            } else if (!created || call(n.arguments[0])!=="DialogLastCreated") return null;
            if (name===image) {
                if (child) return null;
                child=true;
            }
            const args=n.arguments.map(a=>render(a,params,locals));
            if (!args.every(Boolean)) return null;
            lines.push(name+"("+args.join(", ")+");");
        }
        return child ? lines : null;
    }
    for (const fn of functions) {
        if (!fn.body.statements.some(s=>call(expr(s))===image)) continue;
        if (!fn.parameters.every(p=>["int","fixed","string","bool"].includes(text(p.type)))) continue;
        const key=text(fn.name);
        recipes.set(key,recipes.has(key) ? null : fn);
    }
    if (!recipes.size) return "{}";
    function target(stmt,getter,locals) {
        const n=expr(stmt);
        if (!assignment(n) || call(n.right)!==getter || n.right.arguments.length) return null;
        let key=n.left, suffix="", index="";
        while (tag(key)==="PropertyAccessExpression" || tag(key)==="ElementAccessExpression") {
            if (tag(key)==="PropertyAccessExpression") suffix="."+text(key.name)+suffix;
            else {
                if (index || tag(key.argumentExpression)!=="Identifier") return null;
                index=text(key.argumentExpression);
                if (!locals.has(index)) return null;
                suffix="[i0]"+suffix;
            }
            key=key.expression;
        }
        if (tag(key)!=="Identifier" || !globals.has(text(key)) || locals.has(text(key))) return null;
        return [text(key)+suffix,index];
    }
    for (const fn of functions) {
        const locals=new Set(fn.parameters.map(p=>text(p.name))), blocks=[];
        const stack=[fn.body];
        while (stack.length) {
            const n=stack.pop();
            if (tag(n)==="VariableDeclaration") locals.add(text(n.name));
            if (tag(n)==="Block") blocks.push(n);
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        for (const block of blocks) {
            const list=block.statements;
            for (let i=1;i<list.length;i++) {
                const dialog=target(list[i],"DialogLastCreated",locals);
                if (!dialog) continue;
                const id=dialog[0];
                used.set(id,(used.get(id)||0)+1);
                const control=target(list[i+1],"DialogControlLastCreated",locals);
                const site=expr(list[i-1]), helper=recipes.get(call(site));
                if (!helper || !control || dialog[1]!==control[1] || id===control[0] ||
                    helper.parameters.length!==site.arguments.length || locals.has(call(site))) continue;
                if (!site.arguments.every(a=>literal(a) ||
                    (tag(a)==="Identifier" && text(a).startsWith("c_") && !locals.has(text(a))))) continue;
                const params=new Map(helper.parameters.map((p,j)=>[text(p.name),text(site.arguments[j])]));
                const lines=project(helper,params);
                if (!lines) continue;
                lines.push(id+"=DialogLastCreated();",control[0]+"=DialogControlLastCreated();");
                candidates.set(id,"\n    "+lines.join("\n    ")+"\n");
                if(withOwnership) {
                    const panelWrite=expr(list[i]).left, childWrite=expr(list[i+1]).left;
                    const imageCall=helper.body.statements.map(expr).find(x=>call(x)===image);
                    const incomplete=imageCall.arguments.length!==umsUIArities.get(image) ||
                        treeUsesImplicitAfter(fn, list[i+1].end);
                    pairSites.set(id,{child:control[0],panelWrite,childWrite,incomplete});
                }
            }
        }
    }
    function treeUsesImplicitAfter(fn, end) {
        const stack=[fn.body];
        while(stack.length) {
            const node=stack.pop();
            if(node.end<=end) continue;
            if(["DialogLastCreated","DialogControlLastCreated"].includes(call(node))) return true;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        return false;
    }
    const builders=Object.fromEntries([...candidates].filter(([key])=>used.get(key)===1));
    if(!withOwnership) return JSON.stringify(builders);
    const guards=functions.filter(fn=>text(fn.name)==="UMSL47_HideDialogControl");
    const hidden=guards.length===1 && text(guards[0])===hideControl;
    return JSON.stringify({builders,owned:umsOwnedImages(file,builders,pairSites,text,tag,call,shadow,hidden)});
}

// Retirements affect the handle inventory, not string literals or prototypes.
// Keep private runtime windows out of the author's ownership graph.
function umsDialogRetirements(source) {
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const names=new Set(["DialogDestroy","DialogControlDestroy","DialogDestroyAll","DialogControlDestroyAll"]);
    for (const fn of file.statements) {
        if (tag(fn)==="FunctionDeclaration" && fn.body) names.delete(text(fn.name));
    }
    const result={script:false,global:false,allControls:false};
    const stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (tag(node)!=="CallExpression" || tag(node.expression)!=="Identifier") continue;
        const name=text(node.expression);
        if (!names.has(name)) continue;
        let arg=node.arguments[0];
        while (tag(arg)==="ParenthesizedExpression") arg=arg.expression;
        if (tag(arg)==="Identifier" && node.arguments.length===1 &&
            (text(arg)==="uwFilmDialog" || text(arg).startsWith("libA55E0401_gv_ums_"))) continue;
        result.script=true;
        if (name==="DialogControlDestroyAll") result.allControls=true;
        if (!arg || name==="DialogDestroyAll" || name==="DialogControlDestroyAll") result.global=true;
        const pending=arg?[arg]:[];
        while (pending.length) {
            const part=pending.pop();
            if (tag(part)==="Identifier" && (text(part).startsWith("gv_") ||
                ["EventDialogControl","DialogLastCreated","DialogControlLastCreated"].includes(text(part)))) {
                result.global=true;
                break;
            }
            sdk_utils.forEachChild(part,c=>{pending.push(c);});
        }
    }
    return JSON.stringify(result);
}

// A shared family is a contiguous sequence of literal constructors, setup
// calls and certified PlayerGroupAll loops. Stop at any other operation.
// Pass explicit result IDs to every setter, including the child's parent.
function umsSharedFactories(loops,unsafe,shadowed,tag,spell,singles,captionGlobals) {
    const groups=new Set(), result=[];
    for(const loop of loops.keys()) groups.add(loop.parent);
    const op=x=>tag(x)==="CallExpression" && tag(x.expression)==="Identifier" &&
        !shadowed.has(spell(x.expression)) ? spell(x.expression) : "";
    const is=(x,name,count)=>op(x)===name && x.arguments.length===count;
    const number=x=>tag(x)==="NumericLiteral" ||
        (tag(x)==="PrefixUnaryExpression" && spell(x).startsWith("-") && tag(x.operand)==="NumericLiteral");
    const flag=x=>["TrueKeyword","FalseKeyword"].includes(tag(x));
    const defined=(x,pat)=>tag(x)==="Identifier" && !shadowed.has(spell(x)) && pat.test(spell(x));
    const anchor=x=>defined(x,/^c_anchor(Top|Bottom|Left|Right|Center|TopLeft|TopRight|BottomLeft|BottomRight)$/);
    const text=x=>(is(x,"StringExternal",1)||is(x,"StringToText",1)) &&
        tag(x.arguments[0])==="StringLiteral";
    const tint=x=>(is(x,"ColorWithAlpha",4)||is(x,"Color",3)) && x.arguments.every(number);
    const all=x=>is(x,"PlayerGroupAll",0);
    const raw={
        libNtve_gf_CreateDialogItemImage:[number,number,anchor,number,number,text,x=>tag(x)==="StringLiteral",
            x=>defined(x,/^c_triggerImageTypeNormal$/),flag,tint,x=>defined(x,/^c_triggerBlendModeNormal$/)],
        DialogCreate:[number,number,anchor,number,number,flag],
        DialogControlCreate:[x=>defined(x,/^c_triggerControlType(Button|Label|CheckBox|EditBox|Image|Panel|Pulldown|ListBox)$/)],
        libNtve_gf_CreateDialogItemLabel:[number,number,anchor,number,number,text,tint,x=>tag(x)==="FalseKeyword",number],
        libNtve_gf_CreateDialogItemButton:[number,number,anchor,number,number,text,text,x=>tag(x)==="StringLiteral"]
    };
    const setup={
        DialogSetFullscreen:[flag],DialogSetImageVisible:[flag],DialogSetVisible:[all,flag],
        DialogControlSetPosition:[all,anchor,number,number],
        DialogControlSetSize:[all,number,number],libNtve_gf_SetDialogItemText:[text,all],
        libNtve_gf_SetDialogItemColor:[tint,all],libNtve_gf_SetDialogItemTooltip:[text,all],
        libNtve_gf_SetDialogItemStyle:[x=>tag(x)==="StringLiteral",all],
        DialogControlSetVisible:[all,flag],DialogControlSetEnabled:[all,flag],DialogControlSetFullDialog:[all,flag],
        DialogControlFadeTransparency:[all,x=>number(x) && Number(spell(x))===0,number],
        DialogControlAddItem:[all,text],DialogControlSelectItem:[all,number]
    };
    function args(x,rule,skip) {
        const a=x.arguments.slice(skip);
        return a.length===rule.length && a.every((v,i)=>rule[i](v));
    }
    for(const block of groups) {
        let parent="", pending=null, bound=false, labels=[];
        let anonymous=null;
        function commitAnonymous() {
            if(anonymous && bound && anonymous.members.some(([id,info])=>!info.single)) {
                const key="#"+(anonymous.window.field || anonymous.members.find(([id,info])=>!info.single)[0]);
                result.push([key,anonymous.window]);
                for(const [id,info] of anonymous.members) {
                    info.parent=key;
                    result.push([id,info]);
                }
            }
            anonymous=null;
        }
        const list=block.statements;
        for(let i=0;i<list.length;i++) {
            const [id,kind,visible]=loops.get(list[i+2]) || [];
            if(id && pending && !bound && !unsafe.has(id) && kind===(pending.parent?"Control":"Dialog")) {
                if(!pending.parent) {
                    parent=id;
                    // Every seat is visited once with a constant final value.
                    if(visible!==null) pending.setters.push(["DialogSetVisible",["PlayerGroupAll()",visible]]);
                }
                if(labels.length) pending.before=labels;
                labels=[];
                if(anonymous) anonymous.members.push([id,pending]);
                else result.push([id,pending]);
                bound=true;
                i+=2;
                continue;
            }
            const x=tag(list[i])==="ExpressionStatement" && list[i].expression;
            const name=op(x);
            const child=name!=="DialogCreate";
            if(pending && !bound && !pending.parent && singles.has(list[i]) && is(x.right,"DialogLastCreated",0)) {
                pending.field=singles.get(list[i]);
                pending.single=true;
                anonymous={window:pending,members:[]};
                parent="#";
                bound=true;
                continue;
            }
            if(anonymous && pending && !bound && pending.parent && singles.has(list[i]) &&
               is(x.right,"DialogControlLastCreated",0)) {
                if(labels.length) pending.before=labels;
                labels=[];
                pending.single=true;
                anonymous.members.push([singles.get(list[i]),pending]);
                bound=true;
                continue;
            }
            if(pending && !bound && !pending.parent && child && Object.hasOwn(raw,name) &&
               is(x.arguments[0],"DialogLastCreated",0)) {
                anonymous={window:pending,members:[]};
                parent="#";
                bound=true;
            }
            // The journal holds the evaluated text per seat. Never evaluate
            // mutable globals again when rebuilding a saved caption.
            const caption=anonymous && name==="libNtve_gf_CreateDialogItemLabel" &&
                x.arguments.length===10 && tag(x.arguments[6])==="Identifier" && captionGlobals.has(spell(x.arguments[6])) && singles.has(list[i+1]) &&
                !shadowed.has("StringToText") &&
                args(x,raw[name].map((check,i)=>i===5?()=>true:check),1);
            if(Object.hasOwn(raw,name) && umsUIArities.get(name)===x.arguments.length && (!child || (parent && is(x.arguments[0],"DialogLastCreated",0))) &&
               (caption || args(x,raw[name],child?1:0))) {
                if(!child) { commitAnonymous(); parent=""; labels=[]; }
                else if(pending && !bound) {
                    // A standalone label belongs to the new window. It has no
                    // slot in the bank. Emit it once, before the next sibling.
                    if(pending.create!=="libNtve_gf_CreateDialogItemLabel" || pending.setters.length) {
                        anonymous=null; pending=null; parent=""; labels=[]; continue;
                    }
                    labels.push(pending.arguments);
                }
                bound=false;
                pending={parent:parent,create:name,arguments:x.arguments.slice(child?1:0).map(spell),setters:[]};
                if(caption) {
                    pending.arguments[5]='StringToText("")';
                    pending.caption=true;
                }
                continue;
            }
            if(pending && Object.hasOwn(setup,name) && umsUIArities.get(name)===x.arguments.length &&
               Boolean(pending.parent)===(name.startsWith("DialogControl") || name.startsWith("libNtve_")) &&
               is(x.arguments[0],pending.parent?"DialogControlLastCreated":"DialogLastCreated",0) &&
               (!["DialogControlAddItem","DialogControlSelectItem"].includes(name) ||
                    ["c_triggerControlTypePulldown","c_triggerControlTypeListBox"].includes(pending.arguments[0])) &&
               args(x,setup[name],1)) {
                pending.setters.push([name,x.arguments.slice(1).map(spell)]);
                continue;
            }
            anonymous=null;
            parent=""; labels=[]; bound=false;
            pending=null;
        }
        commitAnonymous();
    }
    return result;
}

// Prove a fixed family of standard controls on an anonymous startup dialog.
// A stable native ID is NOT assumed across games. Rebind by the original array
// slots, checking their types and common owner before the first write.
function umsStartupSlots(file,functions,tag,text,call,binary,expr,owners,activations,references,shadow,collisions) {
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
            if(text(n)==="InitGlobals" && tag(n.parent)!=="FunctionDeclaration") initCalls.push(n);
        }
        if(["DialogControlGetDialog","DialogDestroy","DialogControlDestroy","DialogDestroyAll","DialogControlDestroyAll"].includes(call(n))) return {};
        if(call(n)==="EventDialogControl" && !["==","!="].includes(binary(n.parent))) return {};
        sdk_utils.forEachChild(n,c=>{scan.push(c);});
    }
    const init=functions.filter(n=>text(n.name)==="InitGlobals");
    const start=functions.filter(n=>text(n.name)==="InitMap");
    if(init.length!==1 || start.length!==1 || initCalls.length!==1 ||
       call(initCalls[0].parent)!=="InitGlobals" || initCalls[0].parent.parent?.parent!==start[0].body) return {};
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
            if(text(node)==="InitGlobals" && tag(node.parent)!=="FunctionDeclaration") initCalls.push(node);
        }
        sdk_utils.forEachChild(node,c=>{scan.push(c);});
    }
    const init=functions.filter(n=>text(n.name)==="InitGlobals");
    const start=functions.filter(n=>text(n.name)==="InitMap");
    if(init.length!==1 || start.length!==1 || initCalls.length!==1 ||
       call(initCalls[0].parent)!=="InitGlobals" || initCalls[0].parent.parent?.parent!==start[0].body) return [];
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
                return !!owner && text(owner.name)==="InitGlobals";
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
function umsPlayerImages(file,functions,tag,text,call,binary,expr,owners,activations,references,shadow,collisions) {
    const arrays=new Map(), unsafe=new Set([...shadow,...collisions]);
    for(const n of file.statements) if(tag(n)==="VariableDeclaration") {
        unsafe.add(text(n.name));
        if(!n.initializer && tag(n.type)==="ArrayType" && /^int\s*\[\s*\d+\s*\]$/.test(text(n.type)))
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
            if(text(n)==="InitGlobals" && tag(n.parent)!=="FunctionDeclaration") initCalls.push(n);
        }
        sdk_utils.forEachChild(n,c=>{scan.push(c);});
    }
    const init=functions.filter(n=>text(n.name)==="InitGlobals");
    const start=functions.filter(n=>text(n.name)==="InitMap");
    const once=init.length===1 && start.length===1 && initCalls.length===1 &&
        call(initCalls[0].parent)==="InitGlobals" && initCalls[0].parent.parent?.parent===start[0].body;
    const windows=new Set(["DialogSetVisible","DialogSetImageVisible"]);
    const controls=new Set(["DialogControlSetVisible","DialogControlSetEnabled","DialogControlSetSize",
        "DialogControlFadeTransparency","libNtve_gf_SetDialogItemImage"]);
    function exclusive(key,binding,child,create) {
        return arrays.get(key)?.every(n=>{
            const ref=n.parent;
            if(tag(ref)==="VariableDeclaration") return ref.parent===file && ref.name===n;
            if(tag(ref)!=="ElementAccessExpression" || ref.expression!==n) return false;
            const p=ref.parent;
            if(p===binding && ref===binding.left) return true;
            if(binary(p)==="=" && ref===p.left && once &&
               text(p.right)===(child?"c_invalidDialogControlId":"c_invalidDialogId")) {
                let owner=p;
                while(owner && tag(owner)!=="FunctionDeclaration") owner=owner.parent;
                return owner===init[0];
            }
            return p.arguments?.[0]===ref && (p===create ||
                ((child?controls:windows).has(call(p)) && !unsafe.has(call(p))));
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
        const guard=body[body.length-5];
        if(tag(guard)!=="IfStatement" || text(guard.expression)!=="!runActions" || guard.elseStatement ||
           guard.thenStatement.statements.length!==1 || tag(guard.thenStatement.statements[0])!=="ReturnStatement" ||
           text(guard.thenStatement.statements[0].expression)!=="true" ||
           !body.slice(0,-5).every(s=>tag(s)==="VariableDeclaration" && !s.initializer)) continue;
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
            tag(n.left)==="ElementAccessExpression" && text(n.left.argumentExpression)===seat;
        if(!binding(bind,"DialogLastCreated") || !binding(link,"DialogControlLastCreated") ||
           text(create.arguments[0])!==text(bind.left)) continue;
        const parent=text(bind.left.expression),child=text(link.left.expression);
        if(parent===child || collisions.has(parent) || collisions.has(child) ||
           !exclusive(parent,bind,false,create) || !exclusive(child,link,true,null)) continue;
        if(!steps.slice(4).every(n=>(controls.has(call(n)) || windows.has(call(n))) &&
            !unsafe.has(call(n)) && text(n.arguments[0])===text(controls.has(call(n))?link.left:bind.left))) continue;
        // Setters may read a player array but must not run a nested constructor,
        // mutate the cursor or invoke an opaque helper during evaluation.
        const params=steps.slice(4).flatMap(n=>n.arguments.slice(1));
        while(params.length && valid) {
            const n=params.pop();
            if(tag(n)==="ElementAccessExpression" && tag(n.expression)==="Identifier" &&
               text(n.argumentExpression)===seat) continue;
            if(["StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))) continue;
            if(call(n)==="PlayerGroupAll" && !unsafe.has(call(n)) && !n.arguments.length) continue;
            valid=false;
        }
        if(valid) out.push([trigger,callback,seat,parent,child,make.arguments.map(text),g]);
    }
    return out;
}
