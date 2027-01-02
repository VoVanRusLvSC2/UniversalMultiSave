// Project a straight-line window constructor. Never replay a handler prefix,
// an arbitrary helper, or a setter on a handle from another window.
function umsDialogBuilders(source, withChildren=false, recordFields=null, stamped=recordFields!==null, presetScalars="[]", profileOnly=false, allowCopies=false, relativeFields="[]", externalNames="[]", listClaims="{}", scrollClaims="{}", listCells="{}") {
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
    const listSiblings=new Map(Object.entries(JSON.parse(listCells)));
    const imports=new Set(JSON.parse(externalNames));
    const anchors=new Set(JSON.parse(relativeFields)), deferredWindows=[];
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
        controls.add("libNtve_gf_SetDialogItemRotation");
        controls.add("libNtve_gf_SetDialogItemEditorValue");
        controls.add("libNtve_gf_SetDialogItemStyle");
        controls.add("libNtve_gf_SetDialogItemRenderPriority");
        controls.add("libNtve_gf_SetDialogItemAcceptMouse");
    }
    const reads=new Set(["Color","ColorWithAlpha","StringExternal","StringToText","IntToText",
        "PlayerGroupAll","PlayerGroupActive","PlayerGroupSingle","PlayerGroupCount","DialogGetWidth","DialogGetHeight"]);
    const splitChildren={};
    const loopFamilies=new Map(), loopChildren=[], detachedRows=[], journalRows=[], layerRows=[];
    const recipes=new Map(), seen=new Set(), ambiguous=new Set(), registered=new Map();
    const children=new Map(), writes=new Map(), closures=new Map(), bindings=new Set();
    const refs=new Map(), standardChildren=new Map(), implicit=new Set(), references=new Map();
    const ownerNames=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        text(n.type)==="trigger").map(n=>text(n.name)));
    const relevant=new Set([...ownerNames,...shadow]);
    const activations=new Map(), panels=new Map();
    const repeated=umsRepeatedWindows({text,tag,expr,call,binary,create,windows,controls,writes,scalar});
    const panelFlags=new Set(["DialogSetVisible","DialogSetImageVisible","DialogSetEnabled",
        "DialogSetRenderPriority","DialogSetChannel","DialogSetOffscreen","DialogSetTransparency"]);
    const panelWrite=n=>panelFlags.has(call(n)) && !shadow.has(call(n)) &&
        n.arguments.length===(call(n)==="DialogSetVisible"?3:2);
    // Graph-backed windows check title payload presence and read back
    // the texture. Flag-only panels do not have those guarantees.
    const graphWrite=n=>panelWrite(n) ||
        (["DialogSetTitle","DialogSetImage"].includes(call(n)) &&
         !shadow.has(call(n)) && !collisions.has(call(n)) && n.arguments.length===2);
    const flags=new Set(["DialogControlSetVisible","DialogControlSetEnabled"]);
    const initialArt=new Set();
    const artSetters=new Set(["libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemImageType"]);
    let destructive=false, rawDestroy=false;
    const destroys=[];
    let obtainsParent=false;
    const journalCaptions=new Set(), labelSetup=new Set(), pendingLabels=new Map();
    const captionInputs=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        text(n.type)==="int" && !imports.has(text(n.name))).map(n=>text(n.name)));
    const eventReads=[], segmentSites=new Map(), conditionalSites=new Map(), retainedSites=new Map();
    let genericEvents=true;
    const lastReads=new Set();
    // Only map-side typed leaves have the whole-record escape proof.
    // Index every use by its AST path, including whitespace around dots.
    const recordUses=new Set();
    function recordLeaf(n) {
        if(stamped || !membersAllowed.size || tag(n)!=="PropertyAccessExpression") return;
        const parts=[];
        while(tag(n)==="PropertyAccessExpression") {
            parts.push(text(n.name));
            n=n.expression;
        }
        if(tag(n)!=="Identifier") return;
        parts.push(text(n));
        const key=parts.reverse().join(".");
        if(membersAllowed.has(key)) return key;
    }
    function privateField(key) {
        return scalar.has(key) || (recordUses.has(key) && !collisions.has(key.split(".")[0]));
    }
    // A caller can extend the helper's layout through either native cursor.
    // Index the final read once, including reads nested in branches.
    const cursorEnds=new Map();
    function enclosingFunction(n) {
        while(n && tag(n)!=="FunctionDeclaration") n=n.parent;
        return n;
    }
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
        if (name==="DialogControlLastCreated" || name==="DialogLastCreated") {
            implicit.add(n);
            const caller=enclosingFunction(n);
            cursorEnds.set(caller,Math.max(cursorEnds.get(caller)||0,n.end));
        }
        if (name==="EventDialogControl" && !["==","!="].includes(binary(n.parent))) {
            destructive=true;
            eventReads.push(n);
        }
        if (name==="DialogLastCreated" || name==="DialogControlLastCreated") {
            if (!(n.parent.arguments?.[0]===n && (controls.has(call(n.parent)) || windows.has(call(n.parent))))) {
                lastReads.add(n.parent);
            }
        }
        const leaf=recordLeaf(n);
        if (leaf || (tag(n)==="Identifier" && scalar.has(text(n)))) {
            const key=leaf || text(n);
            if(leaf) recordUses.add(leaf);
            if (!refs.has(key)) refs.set(key,[]);
            refs.get(key).push(n);
        }
        if (name==="DialogControlGetDialog") obtainsParent=true;
        if (["DialogDestroy","DialogControlDestroy","DialogDestroyAll","DialogControlDestroyAll"].includes(call(n))) {
            destructive=rawDestroy=true;
            destroys.push(n);
        }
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
    const loopConstants=new Map(), seenGlobals=new Set();
    for (const n of file.statements) {
        if (tag(n)!=="VariableDeclaration") continue;
        const id=text(n.name);
        if (!stamped) { seenGlobals.add(id); continue; }
        if (seenGlobals.has(id)) loopConstants.delete(id);
        else if (text(n.type)==="int" && n.modifiers?.some(t=>tag(t)==="ConstKeyword") &&
                 tag(n.initializer)==="NumericLiteral" && /^\d{1,3}$/.test(text(n.initializer)))
            loopConstants.set(id,Number(text(n.initializer)));
        seenGlobals.add(id);
    }
    const listPrefixes=new Map(Object.entries(JSON.parse(listClaims)));
    const windowInputs=new Map();
    const artSites=new Map(), publishedArt=new Map(), parkedCaptions=new Set();
    const external=new Set(JSON.parse(externalNames));
    const refreshLoop=umsRefreshLoop(functions,external,{tag,text,call,expr,binary});
    function visit(fn,branch=null) {
        const input=branch || fn.body.statements, locals=new Set(fn.parameters.map(p=>text(p.name)));
        for (const n of fn.body.statements) if (tag(n)==="VariableDeclaration") locals.add(text(n.name));
        // Preserve actual suspension gaps while removing only journal rows
        // certified by the ownership pass from this reconstruction view.
        const original=listPrefixes.size ?
            umsOmitListRows(input,listPrefixes,{tag,text,call,binary,expr}) : input;
        const block=branch ? original : umsWindowStatements(original,expr,call,tag,text,locals,shadow);
        const refresh=!stamped && !branch && withChildren && refreshLoop(original,locals);
        const setup=refresh ? new Set([...controls,"libNtve_gf_SetDialogItemTintColor",
            "libNtve_gf_SetDialogItemRenderPriority"]) : withChildren && !stamped && !branch ?
            new Set([...controls,"libNtve_gf_SetDialogItemRenderPriority",
                "libNtve_gf_SetDialogItemEditorValue"]) : controls;
        const declarations=new Set(), values=new Map(), initialized=new Set();
        // The wait compiler rebuilds temporary panels at the recorded
        // phase, before it resumes companion workers. A second owner here
        // would invalidate the local IDs and restore later visual phases.
        const retiredHere=new Set();
        let transient="";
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
            if (panel) { transient=JSON.parse(panel)[0]; retiredHere.add(transient); }
        }
        const prefix=[], handles=new Set(), edits=[], aliases=new Set();
        const inputs=withChildren && !branch && !stamped && !suspends &&
            umsWindowInputs(fn,{tag,text,expr,call,binary,references,external,collisions,cursorEnds,enclosingFunction,
                                shadow,activations,globals:seenGlobals});
        if(inputs) for(const [id,value] of inputs) {
            initialized.add(id);
            prefix.push("int "+id+"="+value+";");
        }
        let owner="", fresh=false, counter="";
        function integer(n) {
            switch(tag(n)) {
            case "Identifier": return locals.has(text(n)) ? values.get(text(n)) : loopConstants.get(text(n));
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
        const stable=umsStableArgument({tag,text,locals,scalar,reads,call,available,pure});
        // Only the caption is a replay input. Its journal is keyed by seat and
        // window generation. Never substitute the live price on reconstruction.
        function savedCaption(ctor) {
            if (stamped || !withChildren || call(ctor)!=="libNtve_gf_CreateDialogItemLabel" ||
                ctor.arguments.length!==10 || tag(ctor.arguments[8])!=="FalseKeyword" ||
                !["StringExternal","StringToText","IntToText"].every(name=>available(name) && !imports.has(name) && !collisions.has(name))) return null;
            const caption=ctor.arguments[6];
            if (!umsCaptionTerm(caption,tag,text) || stable(caption)) return null;
            return umsEveryNode(caption,n=>call(n)!=="IntToText" ||
                (tag(n.arguments[0])==="Identifier" && !locals.has(text(n.arguments[0])) &&
                 !collisions.has(text(n.arguments[0])) && captionInputs.has(text(n.arguments[0])))) ? caption : null;
        }

        if(stamped && withChildren && genericEvents && !branch && !profileOnly)
            journalRows.push(...umsJournalRows(original,{tag,text,expr,call,binary,last,stable,locals,
                available,collisions,constants:loopConstants,layerRows}));
        if(stamped && withChildren && genericEvents && !branch)
            detachedRows.push(...umsDetachedRows(original,{tag,text,expr,call,binary,last,stable,locals,available,collisions}));
        // The editor may set a background or style before writing the new ID.
        // Consume only direct operations on that LastCreated value. Keep the
        // original setter order when rebuilding a child without its parent.
        const position=new Map(original.map((stmt,i)=>[stmt,i]));
        // A pending worker may own the gap between creation and placement.
        // For an already bound child replay only placement with immutable
        // arguments. Keep the original wait entirely in the worker.
        const placements=new Map(), priorWrites=new Set();
        // A setter on the destination before LastCreated updates the OLD
        // handle. Keep it in the worker, never copy it into either factory.
        function priorPlacement(start) {
            if(!withChildren || stamped || start+2>=block.length) return false;
            const ctor=expr(block[start]), setter=expr(block[start+1]), bind=expr(block[start+2]);
            if(call(ctor)!=="DialogControlCreate" || ctor.arguments.length!==2 || text(ctor.arguments[0])!==owner ||
               text(ctor.arguments[1])!=="c_triggerControlTypeImage" ||
               call(setter)!=="DialogControlSetPosition" || !available(call(setter)) ||
               setter.arguments.length!==5 || !last(setter.arguments[1],"PlayerGroupAll") ||
               !setter.arguments.slice(2).every(arg=>["Identifier","NumericLiteral"].includes(tag(arg))) ||
               binary(bind)!=="=" || !last(bind.right,"DialogControlLastCreated") ||
               tag(bind.left)!=="Identifier" || text(bind.left)!==text(setter.arguments[0]) ||
               !scalar.has(text(bind.left)) || locals.has(text(bind.left)) || collisions.has(text(bind.left)) ||
               writes.get(text(bind.left))!==1) return false;
            const i=position.get(block[start]);
            const wait=expr(original[i+1]);
            return position.get(block[start+1])===i+2 && position.get(block[start+2])===i+3 &&
                call(wait)==="Wait" && available("Wait") && wait.arguments.length===2 &&
                tag(wait.arguments[0])==="NumericLiteral" && Number(text(wait.arguments[0]))===0 &&
                text(wait.arguments[1])==="c_timeGame";
        }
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
            if (child && start+2<limit && priorWrites.has(block[start+1])) return start+2;
            if (child && placementAfter(start,limit)) return start+2;
            const setter=child ? setup : windows;
            const getter=child ? "DialogControlLastCreated" : "DialogLastCreated";
            let j=start+1;
            while (j<limit) {
                const action=expr(block[j]), name=call(action);
                // Replay window placement through LinkEnd, after both IDs
                // have been rebound. Never replay the original parent ID.
                if (stamped && !child && name==="DialogSetPositionRelative" && available(name) &&
                    action.arguments.length===6 && last(action.arguments[0],getter) &&
                    anchors.has(text(action.arguments[2])) &&
                    action.arguments.every((arg,k)=>k===0 || k===2 || stable(arg))) {
                    j++;
                    continue;
                }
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
        // A staged label has two distinct lifetimes. Before publication
        // the worker owns the evaluated text. Once published the stock
        // journal owns it. A replay factory must never consult today's price.
        function parkedCaption(n,action) {
            if (stamped || !withChildren || branch || !suspends || counter ||
                call(action)!=="libNtve_gf_CreateDialogItemLabel" || action.arguments.length!==10 ||
                tag(action.arguments[8])!=="FalseKeyword" ||
                !["StringToText","StringExternal","IntToText","Wait"].every(available)) return false;
            const arg=action.arguments[6];
            if (["StringExternal","StringToText"].includes(call(arg)) || !umsCaptionTerm(arg,tag,text)) return false;
            const at=position.get(n), bind=expr(original[at+2]), wait=expr(original[at+1]);
            if (call(wait)!=="Wait" || wait.arguments.length!==2 ||
                tag(wait.arguments[0])!=="NumericLiteral" || Number(text(wait.arguments[0]))!==0 ||
                text(wait.arguments[1])!=="c_timeGame" || binary(bind)!=="=" ||
                !last(bind.right,"DialogControlLastCreated") || tag(bind.left)!=="Identifier" ||
                !bindable(text(bind.left)) || locals.has(text(bind.left)) ||
                writes.get(text(bind.left))!==1 || text(action.arguments[0])!==owner ||
                !action.arguments.every((a,k)=>k===0 || k===6 || pure(a))) return false;
            parkedCaptions.add(arg);
            captions.add(arg);
            edits.push(arg);
            return true;
        }
        function capturedCaption(n, action) {
            const args=action.arguments;
            if (!withChildren || !genericEvents || counter ||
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
            // A direct record factory has no caller stack on load. The
            // evaluated caption is already saved by the named stock label.
            if (!stamped && (!membersAllowed.has(owner) || !membersAllowed.has(id) ||
                !last(args[0],"DialogLastCreated") || branch || suspends || aliases.size ||
                tag(args[6].arguments[1])!=="Identifier" ||
                !fn.parameters.some(p=>text(p.name)===text(args[6].arguments[1]) && text(p.type)==="int")))
                return false;
            captions.add(args[6]);
            edits.push(args[6]);
            return true;
        }
        // The loop worker saves this local handle through the control
        // registry. Stop the constructor before the local copy. Replaying a
        // timed scroll would both suspend loading and reset the saved offset.
        function scrollBoundary(at, expected=null) {
            const alias=expr(block[at]), loop=block[at+1];
            if (binary(alias)!=="=" || tag(alias.left)!=="Identifier" ||
                !declarations.has(text(alias.left)) || !handles.has(path(alias.right)) ||
                (expected!==null && path(alias.right)!==expected) ||
                !["ForStatement","WhileStatement"].includes(tag(loop)) ||
                tag(loop.statement)!=="Block" || loop.statement.statements.length!==2) return false;
            const [move,wait]=loop.statement.statements.map(expr);
            if (call(move)!=="DialogControlSetPosition" || !available(call(move)) ||
                move.arguments.length!==5 || text(move.arguments[0])!==text(alias.left) ||
                call(wait)!=="Wait" || !available("Wait") || wait.arguments.length!==2) return false;
            const pending=[loop];
            while (pending.length) {
                const node=pending.pop();
                if (tag(node)==="CallExpression" && node!==move && node!==wait &&
                    !last(node,"PlayerGroupAll")) return false;
                sdk_utils.forEachChild(node,child=>{pending.push(child);});
            }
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
                if (!parkedCaption(n,action) && !args.slice(1).every(pure) && !capturedCaption(n,action)) return false;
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
            if (name==="libNtve_gf_SetDialogItemRotation" &&
                (args.length!==3 || !args.slice(1).every(stable) || !handles.has(path(args[0])))) return false;
            // A direct edit box needs an explicit initial value. Require
            // the constructor itself immediately before the cursor write.
            if (!stamped && name==="libNtve_gf_SetDialogItemEditorValue") {
                const index=block.indexOf(n), make=index>0 && expr(block[index-1]);
                if (!make || call(make)!=="DialogControlCreate" || make.arguments.length!==2 ||
                    text(make.arguments[1])!=="c_triggerControlTypeEditBox" ||
                    position.get(n)!==position.get(block[index-1])+1 ||
                    !last(make.arguments[0],"DialogLastCreated") || !membersAllowed.has(owner) ||
                    args.length!==3 || tag(args[1])!=="StringLiteral" ||
                    !last(args[0],"DialogControlLastCreated") || !last(args[2],"PlayerGroupAll")) return false;
            }
            if (!setup.has(name) || !args.slice(1).every(pure)) return false;
            if (!controls.has(name) && (args.length!==3 || !fresh || !last(args[0],"DialogControlLastCreated") ||
                !last(args[2],"PlayerGroupAll") || !stable(args[1]))) return false;
            if (!handles.has(path(args[0])) && !(fresh && last(args[0],"DialogControlLastCreated"))) return false;
            // The include projection needs the original call until LastCreated
            // dominance is checked. Its emitter then installs the fade adapter.
            if (!stamped && name==="DialogControlFadeTransparency") edits.push(action.expression);
            return true;
        }
        // The recipe retains the original bounded loop. Record one AST
        // writer per array and prove its concrete footprint separately.
        const footprints=new Map();
        const seatVisibility=new Set();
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
            const freshSlots=new Set(handles);
            counter=key;
            for (let i=begin;i<end;i++) {
                values.set(key,i);
                if (!n.statement.statements.every(visit) || values.get(key)!==i || integer(step.right)!==1 || integer(test.right)+(binary(test)==="<="?1:0)!==end) return false;
            }
            // Only admit the exact loop that operation() already proved
            // finite, side-effect free apart from the dialog, and nonempty.
            // A setter on a peer or a hidden allocation cannot keep ownership.
            if (visit===operation && !stamped && begin>=1 && end<=17 &&
                n.statement.statements.length===1 && !n.initializer) {
                const show=expr(n.statement.statements[0]);
                const seed=expr(original[original.indexOf(n)-1]);
                if (binary(seed)==="=" && tag(seed.left)==="Identifier" && text(seed.left)===key &&
                    tag(seed.right)==="NumericLiteral" && Number(text(seed.right))===begin &&
                    call(show)==="DialogSetVisible" && show.arguments.length===3 &&
                    last(show.arguments[0],"DialogLastCreated") &&
                    call(show.arguments[1])==="PlayerGroupSingle" && available("PlayerGroupSingle") &&
                    show.arguments[1].arguments.length===1 && text(show.arguments[1].arguments[0])===key &&
                    ["TrueKeyword","FalseKeyword"].includes(tag(show.arguments[2]))) seatVisibility.add(n);
            }
            if (visit===operation && stamped) {
                const axes=[];
                let created=false, published=false;
                for (const stmt of n.statement.statements) {
                    const x=expr(stmt);
                    if (binary(x)==="=" && last(x.right,"DialogControlLastCreated") &&
                        tag(x.left)==="ElementAccessExpression" && text(x.left.argumentExpression)===key) {
                        if (!created || published) return false;
                        published=true;
                        const field=path(x.left.expression);
                        if (!field || field.includes("[") || locals.has(field.split(".")[0]) || axes.includes(field)) return false;
                        axes.push(field);
                    } else if (create.has(call(x))) {
                        if (created && !published) return false;
                        created=true;
                        published=false;
                    } else if (!created || !controls.has(call(x)) ||
                               !last(x.arguments[0],"DialogControlLastCreated")) return false;
                }
                if (!published || !axes.length || handles.size!==freshSlots.size+axes.length*(end-begin)) return false;
                for (const field of axes) for (let j=begin;j<end;j++)
                    if (!handles.has(field+"["+j+"]")) return false;
                footprints.set(n,[axes,begin,end]);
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
        if (!branch) find(fn.body);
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
            if (!direct && !branch && withChildren && !stamped && genericEvents) {
                const context={tag,text,expr,call,binary,available,stable,collisions,bindable,writes,lastEscapes,locals,external};
                repeated.images(original,position.get(n),context);
                const art=umsDecoratedPrefix(original,position.get(n),context);
                if(!art) {
                    const candidate=umsPublishedArtwork(original,position.get(n),context);
                    if(candidate && !retiredHere.has(candidate[0])) {
                        publishedArt.set(candidate[0],candidate);
                        artSites.set(candidate[0],candidate[2]);
                    }
                }
                if (art && !retiredHere.has(art[0])) {
                    recipes.set(art[0],art[1]);
                    artSites.set(art[0],art[2]);
                    continue;
                }
            }
            let boundAt=direct ? i : bindingAfter(i,block.length,false);
            if (boundAt<0) continue;
            // A stock image changes the control cursor only. Keep the
            // authored order and require a named image on this exact window
            // before accepting a deferred window assignment.
            const firstImage=boundAt;
            if (!direct && !stamped && withChildren && !branch && genericEvents) {
                while (call(expr(block[boundAt]))==="libNtve_gf_CreateDialogItemImage") {
                    const image=expr(block[boundAt]), child=expr(block[boundAt+1]);
                    if (image.arguments.length!==12 || !last(image.arguments[0],"DialogLastCreated") ||
                        !image.arguments.slice(1).every(stable) || binary(child)!=="=" ||
                        !last(child.right,"DialogControlLastCreated") || tag(child.left)!=="Identifier" ||
                        !scalar.has(text(child.left)) || writes.get(text(child.left))!==1 ||
                        locals.has(text(child.left)) || collisions.has(text(child.left))) break;
                    boundAt+=2;
                    const full=expr(block[boundAt]);
                    if (call(full)==="DialogControlSetFullDialog" && full.arguments.length===3 &&
                        last(full.arguments[0],"DialogControlLastCreated") && last(full.arguments[1],"PlayerGroupAll") &&
                        ["TrueKeyword","FalseKeyword"].includes(tag(full.arguments[2]))) boundAt++;
                }
            }
            const bind=expr(block[boundAt]);
            if (binary(bind)!=="=" || (!direct && !last(bind.right,"DialogLastCreated"))) continue;
            const key=path(bind.left);
            if (!key || (key.includes("[") && !(stamped && membersAllowed.has(key))) || locals.has(key.split(".")[0])) continue;
            if (firstImage!==boundAt && (!scalar.has(key) || writes.get(key)!==1 || collisions.has(key) ||
                position.get(block[boundAt])-position.get(block[i])!==boundAt-i)) continue;
            // The deferred edge proof is scalar. Never silently omit a
            // setter from a literal slot of an indexed window family.
            if (key.includes("[") && block.slice(i+1,boundAt).some(stmt=>
                call(expr(stmt))==="DialogSetPositionRelative")) continue;
            owner=key;
            if (firstImage!==boundAt && !block.slice(firstImage,boundAt).every(n=>operation(n))) continue;
            for (let j=i+1;j<boundAt;j++) {
                const action=expr(block[j]);
                if (call(action)==="DialogSetPositionRelative") {
                    deferredWindows.push([key,text(action.arguments[2])]);
                    edits.push(block[j]);
                }
            }
            const before=new Map(values), ready=new Set(initialized);
            let stop=boundAt+1, valid=true, gameplay=null;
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
                if (fresh && scrollBoundary(stop)) break;
                // A draw for gameplay between two controls runs only in the
                // original handler. Never spend another random number on
                // restore. The next label and the entire recipe must be
                // independent of its destination.
                if (!gameplay && !profileOnly && !stamped && withChildren && !branch && fresh &&
                    binary(a)==="=" && tag(a.left)==="Identifier" &&
                    call(a.right)==="RandomInt" && available("RandomInt") &&
                    !external.has("RandomInt") &&
                    a.right.arguments.length===2 && a.right.arguments.every(x=>
                        tag(x)==="NumericLiteral" && /^\d+$/.test(text(x))) &&
                    Number(text(a.right.arguments[0]))<=Number(text(a.right.arguments[1])) &&
                    stop+1<block.length && call(expr(block[stop+1]))==="libNtve_gf_CreateDialogItemLabel") {
                    const target=text(a.left);
                    if(!locals.has(target) && !external.has(target) && !shadow.has(target) &&
                       !collisions.has(target) && !handles.has(target) && target!==key &&
                       file.statements.some(n=>tag(n)==="VariableDeclaration" &&
                           text(n.name)===target && text(n.type)==="int" && !n.modifiers?.length)) {
                        gameplay=target;
                        edits.push(next);
                        stop++;
                        continue;
                    }
                }
                if (fresh && priorPlacement(stop-1)) {
                    priorWrites.add(next);
                    edits.push(next);
                    stop++;
                    continue;
                }
                if (refresh && next===refresh.loop && [...refresh.fields].every(id=>handles.has(id))) break;
                if (!operation(next)) {
                    const op=call(a)||call(a?.right);
                    if (create.has(op) || tag(next)==="ForStatement") valid=false;
                    break;
                }
                stop++;
            }
            // Conditional families must be complete, including the last
            // registered child. Never emit a truncated branch prefix.
            if (valid && ((!branch && !inputs) || stop===block.length)) {
                const changes=[...new Set(edits)].sort((a,b)=>b.pos-a.pos);
                const parts=block.slice(i,stop).map(stmt=>{
                    let value=source.slice(stmt.pos,stmt.end);
                    for (const x of changes) {
                        if (x.pos<stmt.pos || x.end>stmt.end) continue;
                        const replacement=captions.has(x) ? 'StringToText("")' : tag(x)==="ExpressionStatement" ? "" : "UMSX_Fade";
                        value=value.slice(0,x.pos-stmt.pos)+replacement+value.slice(x.end-stmt.pos);
                    }
                    return value.trim();
                });
                const body=parts.join("\n    ");
                if(gameplay && (body.includes(gameplay) || prefix.some(s=>s.includes(gameplay)))) continue;
                const dimension=stamped && !branch && !direct && !suspends && !changes.length &&
                    position.get(block[stop-1])-position.get(block[i])===stop-1-i ?
                    umsOwnerDimensions(ctor,block.slice(i+1,stop),
                        {tag,text,call,binary,last,available,locals,constants:loopConstants}):()=>null;
                // A child can disappear independently of the parent. Only
                // clone scalar, single-writer constructors whose arguments
                // are independent of the original handler's stack.
                if (withChildren && genericEvents && bindable(key) && writes.get(key)===1) {
                    const members=[];
                    let closed=privateField(key) && !rawDestroy && !aliases.size;
                    bindings.add(bind);
                    for (let j=i+1;j<stop;j++) {
                        const x=expr(block[j]), assigned=binary(x)==="=";
                        const ctor=assigned ? x.right : x;
                        if (tag(block[j])==="ForStatement" && !seatVisibility.has(block[j])) closed=false;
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
                        const stored=!suspends && !aliases.size && !assigned && !branch &&
                            scalar.has(key) && scalar.has(id) && savedCaption(ctor);
                        const prior=block[j-1];
                        const exit=stamped && position.get(prior)+1===position.get(block[j]) && footprints.get(prior);
                        const argsAfterParent=ctor.arguments.slice(1).map(arg=>
                            captions.has(arg) || stored===arg ? 'StringToText("")' : stable(arg) ? text(arg) :
                            dimension(arg) ?? literalArgument(arg) ?? umsLoopCoordinate(arg,prior,exit,original,locals,loopConstants,{tag,text,binary}));
                        if (argsAfterParent.some(value=>value===null)) continue;
                        // A direct LastCreated parent is the same dialog only
                        // while the original constructor sequence cannot yield.
                        const directParent=text(ctor.arguments[0])===key;
                        const sameTurn=last(ctor.arguments[0],"DialogLastCreated") &&
                            !original.some(stmt=>stmt.pos>=block[i].end && stmt.end<=block[j].pos &&
                                call(expr(stmt))==="Wait");
                        if (!stamped && (membersAllowed.has(key) || membersAllowed.has(id))) {
                            if ((!directParent && !sameTurn) || aliases.size) continue;
                            // An independent scalar label may belong to a record window
                            // when its sole publication feeds the local scroll frame.
                            // The ordinary record route still requires two member paths.
                            if (!membersAllowed.has(id) && !(scalar.has(id) &&
                                call(ctor)==="libNtve_gf_CreateDialogItemLabel" &&
                                ctor.arguments.length===10 && tag(ctor.arguments[8])==="FalseKeyword" &&
                                position.get(block[childAt])-position.get(block[i])===childAt-i &&
                                (scrollBoundary(stop,id) || (stop===childAt+1 &&
                                    call(expr(block[stop]))==="DialogSetVisible" &&
                                    binary(expr(block[stop+1]))==="=" &&
                                    tag(expr(block[stop+1]).right)==="NumericLiteral" &&
                                    scrollBoundary(stop+2,id))))) continue;
                        }
                        if ((directParent || sameTurn) && !members.includes(id)) {
                            bindings.add(bind);
                            bindings.add(ctor);
                            members.push(id);
                            if (stored) journalCaptions.add(stored);
                            if (call(ctor)==="libNtve_gf_CreateDialogItemLabel" && !assigned) {
                                // bindingAfter checked the cursor and consecutive stable arguments.
                                for (const stmt of block.slice(j+1,childAt)) {
                                    const action=expr(stmt), name=call(action);
                                    if (!["libNtve_gf_SetDialogItemStyle","DialogControlSetEnabled",
                                          "libNtve_gf_SetDialogItemBackgroundVisible"].includes(name) ||
                                        action.arguments.length!==3 || imports.has(name) || collisions.has(name)) continue;
                                    const group=action.arguments[name==="DialogControlSetEnabled" ? 1 : 2];
                                    if (call(group)==="PlayerGroupAll" && !group.arguments.length &&
                                        available("PlayerGroupAll") && !imports.has("PlayerGroupAll")) labelSetup.add(action);
                                }
                            }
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
                            closed=!stored && previouslyClosed && privateField(id);
                        }
                        const args=[key,...argsAfterParent].join(", ");
                        const invoke=call(ctor)+"("+args+");";
                        const setters=block.slice(j+1,childAt).filter(stmt=>!priorWrites.has(stmt)).map(stmt=>{
                            const action=expr(stmt);
                            if (!stamped && call(action)==="DialogControlFadeTransparency")
                                return "UMSX_Fade("+action.arguments.map(text).join(", ")+"); ";
                            return (placements.get(stmt) || text(action))+"; ";
                        });
                        (stored ? pendingLabels : children).set(id,[key,assigned ? id+"="+invoke : invoke+" "+setters.join("")+id+"=DialogControlLastCreated();"]);
                    }
                    // Retention is different from single-shot construction.
                    // Preserve the actual publication order for reverse cleanup.
                    if(!stamped && !aliases.size && members.length &&
                       position.get(block[stop-1])-position.get(block[i])===stop-1-i &&
                       members.every(id=>(children.get(id) ?? pendingLabels.get(id))?.[0]===key)) {
                        const family=block.slice(i,stop);
                        const bars=refresh && block[stop]===refresh.loop &&
                            umsMeterFamily(family,members,refresh,stable,locals,{tag,text,call,expr,binary,last,available});
                        if(!suspends && (bars || family.every(s=>tag(s)==="ExpressionStatement")))
                            retainedSites.set(key,[fn,members,family,stable,bars]);
                        else if(!bars && !branch && family.some(s=>seatVisibility.has(s)) &&
                            !imports.has("PlayerGroupSingle") && !imports.has("DialogSetVisible") &&
                            !collisions.has("PlayerGroupSingle") && !collisions.has("DialogSetVisible") &&
                            (!suspends || umsEveryNode(fn.body,n=>n.pos>=family.at(-1).end || call(n)!=="Wait")) &&
                            umsSegmentBody(fn,block,i,stop,members,stable,
                                {tag,text,expr,call,binary,create,shadow,collisions,graphWrite,imports,seatVisibility})) {
                            // Keep the entire loop in the replay helper. Only the
                            // ownership scan skips the proved seat writes and seeds.
                            retainedSites.set(key,[fn,members,family,stable,null,seatVisibility]);
                        }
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
                        if(closed && destructive && !stamped && !branch && genericEvents &&
                           members.every(id=>children.get(id)?.[0]===key) &&
                           umsStartupSegment(fn,block,i,stop,members,stable,
                               {tag,text,expr,call,binary,create,shadow,collisions,graphWrite,
                                functions,references,activations,imports,seatVisibility,file,artSetters}))
                            segmentSites.set(key,[text(fn.name),members]);
                        // Only the segment proof above understands the loop seed.
                        if (block.slice(i,stop).some(s=>seatVisibility.has(s))) closed=false;
                        if (closed && destructive && !stamped && !suspends &&
                            ctor.arguments.length===6 && ctor.arguments.every(stable) &&
                            original.includes(block[i]) && position.get(block[stop-1])-position.get(block[i])===stop-1-i &&
                            original[original.length-2]===block[stop-1] && tag(original[original.length-1])==="ReturnStatement") {
                            conditionalSites.set(key,[text(fn.name),members]);
                        }
                        if (closed && !destructive) {
                            closures.set(key,members);
                            if (ctor.arguments.length===6 && ctor.arguments.every(stable) && !suspends)
                                panels.set(key,text(fn.name));
                        }
                    }
                }
                // Includes need generation stamps on every global written by
                // the projection. Unknown aliases must not receive a new ID.
                if (withChildren && genericEvents && !direct && !aliases.size &&
                    block.slice(i,stop).every(s=>tag(s)!=="ForStatement" || footprints.has(s)) &&
                    position.get(block[stop-1])-position.get(block[i])===stop-i-1) {
                    const outputs=[...handles].filter(h=>!locals.has(h));
                    // path() resolves an index only for a proven nonnegative
                    // integer. Distinct slots must account for every writer.
                    const retiring=suspends && retiredHere.has(key);
                    const loops=block.slice(i,stop).filter(s=>footprints.has(s));
                    if (!retiring && !loops.length) registered.set(key,outputs);
                    if (!retiring && loops.length>0 && !changes.length && !key.includes("[")) {
                        // Keep source execution order. Each axis is owned by one loop
                        // and must retain its own half-open range for capacity checks.
                        const groups=loops.map(stmt=>footprints.get(stmt));
                        const count=groups.reduce((n,[fields,lo,hi])=>n+fields.length*(hi-lo),0);
                        const axes=groups.flatMap(group=>group[0]);
                        const scalarOutputs=outputs.filter(s=>!s.includes("["));
                        if (new Set(axes).size===axes.length &&
                            scalarOutputs.length+count===outputs.length) {
                            loopFamilies.set(key,[groups,scalarOutputs]);
                            for(const loop of loops)
                                loopChildren.push(...umsLoopChildren(loop,footprints.get(loop),key,
                                    {tag,text,binary,expr,call,last,stable,create,original,locals,constants:loopConstants,dimension}));
                        }
                    }
                    if (stamped && !changes.length && (!retiring || umsRetiredWindowBoundary(key,fn,block,stop,
                        {expr,call,text,tag,binary,available,stable,scalar,refs,position,transient,implicit,create,outputs,locals})))
                        repeated.collect(key,outputs,block.slice(i,stop),stable);
                    if (!retiring && stamped && outputs.length===1 && !outputs[0].includes("[") &&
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
                if(inputs) windowInputs.set(key,[text(fn.name),inputs]);
                // Projection may stop at an indexed handoff whose subscript
                // belongs to the original stack. Keep an alternative prefix
                // without the dangling constructor. Only use it when the
                // compiler independently certifies every slot of this field.
                // Both Recovery passes use the same masked UTF-16 input.
                // Keep offsets local to this proof, never persist them.
                if (!stamped) splitChildren[key]=[recipes.get(key),block[i].pos,block[stop-1].end];
                const handoff=expr(block[stop]);
                if (!stamped && binary(handoff)==="=" && last(handoff.right,"DialogControlLastCreated")
                    && tag(handoff.left)==="ElementAccessExpression") {
                    let child=handoff.left, suffix="";
                    while (tag(child)==="ElementAccessExpression") {
                        child=child.expression;
                        suffix+="[]";
                    }
                    if (tag(child)==="Identifier" && !locals.has(text(child))) {
                        for (let j=stop-1;j>boundAt;j--) {
                            const op=expr(block[j]);
                            if (controls.has(call(op))) continue;
                            if (!create.has(call(op))) break;
                            if (bindingAfter(j,stop+1,true)!==stop) break;
                            splitChildren[key].push(text(child)+suffix,
                                "\n    "+prefix.concat(parts.slice(0,j-i).join("\n    ").trim()).join("\n    "));
                            break;
                        }
                    }
                }
            }
            values.clear(); initialized.clear();
            before.forEach((v,k)=>values.set(k,v)); ready.forEach(k=>initialized.add(k));
            handles.clear(); aliases.clear(); edits.length=0; owner=""; fresh=false; counter="";
        }
        if (!stamped && withChildren && genericEvents && suspends)
            umsLateImages(fn,{tag,text,expr,call,binary,available,stable,collisions,membersAllowed,writes,recipes,children,retiredHere});
    }
    for (const fn of functions) {
        if(!text(fn.body).includes("DialogCreate") && !(preset && fn.body.statements.some(s=>preset.get(expr(s))))) continue;
        visit(fn);
        if (withChildren && genericEvents && (stamped || (!profileOnly && text(fn.body).includes("DialogControlAddItem"))))
            umsConditionalWindows(fn,visit,{tag,text,call,binary,expr,shadow,collisions,bindable,writes,create,windows,controls,listSiblings},!stamped);
    }
    const presets={};
    for (const [id,family] of presetFamilies) {
        if (ambiguous.has(id) || recipes.has(id) || [...family.members.keys()].some(k=>children.has(k))) continue;
        recipes.set(id,family.recipe);
        for(const [key,value] of family.members) children.set(key,value);
        presets[id]=[family.helper,[...family.members.keys()],family.links];
    }
    for (const key of ambiguous) recipes.delete(key);
    const copies=repeated.result();
    if (!stamped && withChildren && genericEvents)
        repeated.installImages(copies,{ambiguous,refs,recipes,children,shadow,imports});
    const dialogs=Object.fromEntries(recipes);
    if (!withChildren) return JSON.stringify(dialogs);
    for (const [id,[key]] of children) if (!recipes.has(key)) children.delete(id);
    // Only retire a whole tree when every scalar reference is accounted for.
    // Unknown consumers, helper aliases and later resets must stay live.
    const entryNames=umsStartupSymbols(file,tag,text);
    const init=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && text(n.name)===entryNames.globals);
    const startup=file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && text(n.name)===entryNames.entry);
    const initCalls=[];
    if (scrollClaims!=="{}" || closures.size || artSites.size || segmentSites.size || conditionalSites.size || retainedSites.size) {
        const scan=[file];
        while (scan.length) {
            const n=scan.pop();
            if (tag(n)==="Identifier" && text(n)===entryNames.globals && tag(n.parent)!=="FunctionDeclaration") initCalls.push(n);
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
        }
    }
    const initOnce=init.length===1 && startup.length===1 && initCalls.length===1 &&
        call(initCalls[0].parent)===entryNames.globals && initCalls[0].parent.parent?.parent===startup[0].body;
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
    // A selector borrows a button ID. Keep these windows outside the
    // private set until the compiler has verified every selector consumer.
    const selectorWindows={};
    for (const [key,members] of closures) {
        const borrowed=[];
        function allowed(node) {
            if(privateUse(node,true)) return true;
            const p=node.parent;
            if(binary(p)!=="=" || p.right!==node || tag(p.parent)!=="ExpressionStatement") return false;
            let root=p.left, depth=0;
            while(tag(root)==="ElementAccessExpression") {
                if(!["NumericLiteral","Identifier"].includes(tag(root.argumentExpression))) return false;
                depth++;
                root=root.expression;
            }
            if(!depth || tag(root)!=="Identifier") return false;
            borrowed.push([text(node),text(root)+"[]".repeat(depth)]);
            return true;
        }
        const parentRefs=refs.get(key);
        if (!recipes.has(key) || !parentRefs?.every(n=>privateUse(n,false)) ||
            members.some(id=>children.get(id)?.[0]!==key || !refs.get(id)?.every(allowed))) {
            closures.delete(key);
            continue;
        }
        if(!borrowed.length) continue;
        closures.delete(key);
        if(initOnce && parentRefs.every(n=>!call(n.parent) || bindings.has(n.parent) || graphWrite(n.parent)) &&
           parentRefs.filter(n=>binary(n.parent)==="=" && n.parent.left===n &&
            text(n.parent.right)==="c_invalidDialogId" && n.parent.parent?.parent===init[0].body).length===1)
            selectorWindows[key]=[members,borrowed];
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
    // External declarations can hide a NativeLib setter or its SDK constant.
    for(const id of imports) {
        if(id==="libNtve_gf_SetDialogItemBlendMode" || id==="PlayerGroupAll" ||
           id.startsWith("c_triggerBlendMode")) collisions.add(id);
    }
    const stagedImages=umsStagedControls({parkedCaptions,tag,text,call,binary,expr,functions,shadow,collisions,scalar,
        owners,activations,references,profileTails,constantInteger,closures,bindings,flags,panelWrite,refs});
    const retainedWindows=initOnce && retainedSites.size && !obtainsParent && genericEvents &&
        destroys.every(n=>umsLocalDestroy(n,{tag,text,call,binary,expr,shadow,collisions})) ?
        umsRetainedWindows(retainedSites,{tag,text,call,binary,expr,refs,bindings,init:init[0],recipes,
            activations,scalar,collisions,shadow,graphWrite,children,implicit,create,eventReads,functions,
            journalCaptions,labelSetup,pendingLabels}) : {};
    const scrollWindows=scrollClaims!=="{}" && initOnce && !obtainsParent && genericEvents &&
        !collisions.has("c_invalidDialogControlId") && !collisions.has("c_invalidDialogId") ?
        umsStartupScroll(JSON.parse(scrollClaims),{tag,text,call,binary,expr,refs,init:init[0],recipes,
            activations,scalar,collisions,shadow,children,implicit,functions,ownerNames,references,destroys}) : {};
    const conditionalWindows={};
    const borrowed=conditionalSites.size && initOnce && !rawDestroy &&
        umsEventBorrows(eventReads,{tag,text,call,binary,shadow,collisions});
    const segmentBorrows=segmentSites.size && initOnce && !rawDestroy && !obtainsParent &&
        umsRetainedBorrows(eventReads,{tag,text,call,binary,shadow,collisions,functions,imports,splitArms:true});
    const candidates=new Map([...segmentSites,...conditionalSites]);
    for(const [key,[fn,members]] of candidates) {
        const uses=conditionalSites.has(key)?borrowed:segmentBorrows;
        if(!uses) continue;
        const trigger=owners.get(fn);
        if(!trigger || activations.get(fn)!==1 || !references.get(fn)?.every(n=>tag(n.parent)==="FunctionDeclaration") ||
           !recipes.has(key) || !refs.get(key)?.every(n=>privateUse(n,false) &&
              (!call(n.parent) || graphWrite(n.parent) || bindings.has(n.parent)))) continue;
        const names=[key,...members];
        if(!names.every(name=>scalar.has(name) && !collisions.has(name) &&
            refs.get(name)?.filter(n=>binary(n.parent)==="=" && n.parent.left===n &&
                text(n.parent.right)===(name===key?"c_invalidDialogId":"c_invalidDialogControlId") &&
                n.parent.parent?.parent===init[0].body).length===1)) continue;
        if(members.every(id=>children.get(id)?.[0]===key &&
           refs.get(id).every(n=>uses.has(n.parent) ||
               (binary(n.parent)!=="=" || n.parent.right!==n) && privateUse(n,true))))
            conditionalWindows[key]=[fn,trigger,members];
    }
    const closedWindows={};
    for (const [key,members] of closures) {
        const uses=refs.get(key);
        if (!uses.every(n=>!call(n.parent) || bindings.has(n.parent) || graphWrite(n.parent))) continue;
        const initial=uses.filter(n=>binary(n.parent)==="=" && n.parent.left===n &&
            text(n.parent.right)==="c_invalidDialogId" && n.parent.parent?.parent===init[0]?.body);
        if (initial.length===1 && initOnce) closedWindows[key]=members;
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
    const playerHistory=destructive || stamped || !source.includes("PlayerGroupNextPlayer") ? [] :
        umsPlayerImages(file,functions,tag,text,call,binary,expr,owners,activations,references,shadow,collisions,true);
    // Keep the ordinary builder intact if a later escape or a missing
    // startup sentinel prevents proving the full artwork lifetime.
    const artRecipes=new Map(recipes);
    for(const [key,recipe] of publishedArt) if(!ambiguous.has(key)) artRecipes.set(key,recipe[1]);
    const artPrivate=initOnce ? umsDecoratedLifetimes(file,artSites,{
        tag,text,binary,call,init:init[0],recipes:artRecipes,shadow,collisions,publishedArt}) : {};
    for(const key of Object.keys(artPrivate)) {
        if(publishedArt.has(key)) dialogs[key]=artRecipes.get(key);
    }
    return JSON.stringify({journalLabels:Object.fromEntries(pendingLabels),windowInputs:Object.fromEntries(windowInputs),scrollWindows,retainedWindows,conditionalWindows,layerRows,journalRows,detachedRows,selectorWindows,closedWindows,artPrivate,loopChildren,loopFamilies:Object.fromEntries(loopFamilies),repeated:copies,deferredWindows,splitChildren,genericEvents,playerHistory,playerImages,copiedControls,localPanels,startupSlots,inheritedLabels,presets,stagedImages,flagPanels,flagControls,dialogs,children:Object.fromEntries(children),privateDialogs:{...Object.fromEntries(closures),...artPrivate},registered:Object.fromEntries(registered)});
}
