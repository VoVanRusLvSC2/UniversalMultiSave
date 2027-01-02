function umsTriggerFactories(source,clocks,fixedEvents,manifest,variableUnits=false,placedJSON="[]",includeTimers=false) {
    // A reference is permanent only if every use preserves its lifetime.
    // Unknown consumers, aliases and writes through shadowed locals fail closed.
    const stable=typeof fixedEvents==="string";
    const catalog=stable?JSON.parse(fixedEvents):{events:{},constants:{}};
    const events=new Map(Object.entries(catalog.events));
    const borrowedSlots=new Map(Object.entries(catalog.borrowed||{}));
    const immutable=new Map(Object.entries(catalog.constants));
    const constructors=new Map(Object.entries(catalog.constructors||{}));
    const ids=new Map(Object.entries(JSON.parse(manifest||"{}")).map(([k,v])=>[k,new Set(v)]));
    const creators=new Map(), listeners=new Map(), keyInputs=new Set();
    const managed=new Set(JSON.parse(clocks)), bound=new Set();
    const file=umsAnalysisFile("source.galaxy",source);
    const placed = new Map(), subscriptions = new Map();
    if (stable && placedJSON!=="[]") {
        const planned = new Set(JSON.parse(placedJSON).map(row=>JSON.stringify(row)));
        const sites = new Map();
        umsRewindFacts(source,fixedEvents,file,sites,JSON.stringify([...(ids.get("PointFromId") || [])]),
            JSON.stringify([...(ids.get("RegionFromId") || [])]),
            JSON.stringify([...(ids.get("rangeUnits") || [])]));
        for (const [node,row] of sites) {
            if (planned.has(JSON.stringify(row))) placed.set(node,row);
        }
    }
    const timerFields=ids.get("timerFields");
    const order=timerFields?.size && events.has("TriggerAddEventTimer") ? new Map() : null;
    // A replacement must preserve startup execution order, even when
    // helper definitions, event registration and field names order differently.
    const factoryOrder=ids.has("replacementOwners") ? new Map() : null;
    const statementOrder=(factoryOrder || ids.has("unitInputs")) ? order || new Map() : order;
    const startup=new Set(JSON.parse(umsStartupChain(source,"InitMap",file,statementOrder,stable && ids.has("libraryStartup"))));
    if (!startup.size) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const names=new Set(), functions=new Set(), destroyed=new Set(), unsafe=new Set(), writes=new Map();
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration" && n.body) functions.add(spell(n.name));
        if (tag(n)==="VariableDeclaration" && !n.initializer && spell(n.type)==="trigger") names.add(spell(n.name));
    }
    const allowed=new Set(["TriggerDestroy","TriggerEnable","TriggerExecute","TriggerGetExecCount",
        "TriggerGetEvalCount","TriggerIsEnabled","TriggerActiveCount","TriggerStop","TriggerGetFunction"]);
    if (functions.has("TriggerCreate")) return "{}";
    const modes=stable && ids.has("modeGates") ? umsStartupModes(file,tag,spell,functions,constructors,events) : new Map();
    const borrowed=new Set();
    let borrows=null;
    if (stable) {
        const declarations=[];
        for (const v of file.statements) {
            if (tag(v)!=="VariableDeclaration" || v.modifiers?.some(m=>tag(m)==="ConstKeyword")) continue;
            let t=v.type;
            const dims=[];
            while (tag(t)==="ArrayType") { dims.push(spell(t.size)); t=t.elementType; }
            declarations.push([spell(v.name),spell(t),dims]);
        }
        const safe=new Set(allowed);
        safe.delete("TriggerDestroy");
        umsDispatch(file,source,declarations,{safe,local:functions,borrowed});
        borrows=umsBorrowedArguments(file,tag,spell,safe,functions);
    }
    // A native wildcard never identifies an object created in a later session.
    // Reject look-alike constants declared inside the map, including parameters.
    const playerSelectors=new Map(), playerGroups=new Set(), shadowedSelectors=new Set();
    if(ids.get("observePlayers")?.size) {
        for(const n of file.statements) {
            if(tag(n)==="VariableDeclaration" && spell(n.type)==="playergroup") playerGroups.add(spell(n.name));
        }
    }
    const exposed=stable?umsEscapingCallbacks(file,tag,spell,functions,true):new Set();
    if (stable) {
        const declared=new Set(), ambiguous=new Set();
        const scan=[file];
        while (scan.length) {
            const n=scan.pop();
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
            if (n.name && ["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(n))) {
                const name=spell(n.name);
                if (declared.has(name) || immutable.has(name)) ambiguous.add(name);
                declared.add(name);
                borrowedSlots.delete(name);
                shadowedSelectors.add(name);
                immutable.delete(name);
            }
            if (tag(n)==="FunctionDeclaration" && n.name) borrowedSlots.delete(spell(n.name));
            if (tag(n)==="CallExpression" && spell(n.expression)==="TriggerFind") {
                if (tag(n.arguments[0])!=="StringLiteral") return "{}";
                exposed.add(spell(n.arguments[0]).slice(1,-1));
            }
        }
        for(const name of ambiguous) playerGroups.delete(name);
        // Follow immutable aliases in declaration order. Never evaluate map
        // code, infer a type from a name, or accept a shadowed SDK constant.
        for (const n of file.statements) {
            if (tag(n)!=="VariableDeclaration" || !n.initializer ||
                !n.modifiers?.some(t=>tag(t)==="ConstKeyword")) continue;
            const name=spell(n.name), type=spell(n.type);
            if (ambiguous.has(name) || functions.has(name)) continue;
            let value=n.initializer;
            while (tag(value)==="ParenthesizedExpression") value=value.expression;
            if (!value) continue;
            const kind=tag(value), raw=spell(value);
            if ((kind==="Identifier" && immutable.get(raw)===type) ||
                (kind==="NumericLiteral" && (type==="fixed" ||
                    (type==="int" && /^(?:0|[1-9][0-9]*)$/.test(raw) && Number(raw)<=2147483647))) ||
                (kind==="StringLiteral" && type==="string") ||
                (type==="bool" && (raw==="true" || raw==="false"))) immutable.set(name,type);
        }
    }
    const timerOrigins=new Map(), recordSlots=new Map();
    let timerArrays=new Map();
    if (order && !functions.has("TimerCreate") && !functions.has("TriggerAddEventTimer")) {
        const candidates=new Set(), rejected=new Set();
        for (const n of file.statements) {
            if (tag(n)!=="VariableDeclaration" || spell(n.type)!=="timer" || n.initializer) continue;
            const key=spell(n.name);
            if (candidates.has(key)) rejected.add(key);
            if (timerFields.has(key)) candidates.add(key);
        }
        const scan=[file];
        const safeTimer=new Set(["TimerStart","TimerRestart","TimerPause","TimerGetRemaining",
            "TimerGetDuration","TimerGetElapsed","TimerIsPaused","TimerWindowCreate","libNtve_gf_StopTimer"]);
        timerArrays=umsStartupTimerArrays(file,tag,spell,timerFields,order,functions,safeTimer);
        for (const [key,item] of timerArrays) timerOrigins.set(key+"[i0]",item.created);
        const borrowsTimer=umsBorrowedArguments(file,tag,spell,safeTimer,functions,"timer");
        umsRecordTimers(file,tag,spell,timerFields,order,functions,safeTimer,borrowsTimer,timerOrigins,recordSlots);
        while (scan.length && candidates.size) {
            const n=scan.pop();
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
            if (tag(n)!=="Identifier" || !candidates.has(spell(n))) continue;
            const key=spell(n), p=n.parent;
            if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
                spell(p.type)==="timer" && !p.initializer) continue;
            if (tag(p)==="CallExpression") {
                const f=spell(p.expression);
                if (f==="TriggerAddEventTimer" && p.arguments[1]===n) continue;
                if (f==="TimerWindowSetTimer" && !functions.has(f) && p.arguments.length===2 && p.arguments[1]===n) continue;
                if (p.arguments[0]===n && safeTimer.has(f) && !functions.has(f)) continue;
                if (borrowsTimer(p,n)) continue;
            }
            if (tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=" &&
                tag(p.right)==="CallExpression" && spell(p.right.expression)==="TimerCreate" &&
                !p.right.arguments.length && tag(p.parent)==="ExpressionStatement" &&
                order.has(p.parent) && !timerOrigins.has(key)) {
                timerOrigins.set(key,order.get(p.parent));
                continue;
            }
            if (tag(p)==="BinaryExpression" && ["==","!="].includes(spell(p.operatorToken))) {
                const other=p.left===n?p.right:p.left;
                if(tag(other)==="CallExpression" && spell(other.expression)==="EventTimer" &&
                   !other.arguments.length && !functions.has("EventTimer") && !shadowedSelectors.has("EventTimer")) continue;
            }
            rejected.add(key);
        }
        for (const key of rejected) timerOrigins.delete(key);
    }
    const unitPaths=new Map(), rangePoints=new Map();
    // At InitMap the editor creates empty groups before registering listeners.
    // Map-init event callbacks populate them later. Require an unconditional
    // empty constructor, reject competing startup uses and sample the actual
    // selector once at registration (never re-evaluate the group on load).
    const emptyGroups=new Map(), indices=new Map();
    const sampleGroups=ids.has("groupInputs") && source.includes("UnitGroupUnit") &&
       ["UnitGroupUnit","UnitGroupEmpty","UnitRefFromUnit"].every(k=>!functions.has(k) && !shadowedSelectors.has(k));
    if(sampleGroups) {
        const rejected=new Set(), declarations=new Map();
        for(const n of file.statements) {
            if(tag(n)==="VariableDeclaration" && spell(n.type)==="unitgroup" && !n.initializer)
                declarations.set(spell(n.name),n);
            if(tag(n)==="VariableDeclaration" && tag(n.type)==="ArrayType" &&
               spell(n.type.elementType)==="int" && /^[1-9][0-9]*$/.test(spell(n.type.size)))
                indices.set(spell(n.name),n);
        }
        const scan=[file];
        while(scan.length) {
            const node=scan.pop();
            sdk_utils.forEachChild(node,c=>{scan.push(c);});
            if(tag(node)!=="Identifier") continue;
            if(node.parent?.name===node && indices.get(spell(node))!==node.parent)
                indices.delete(spell(node));
            if(!declarations.has(spell(node))) continue;
            const key=spell(node), p=node.parent;
            if(node===declarations.get(key).name) continue;
            if(p.name===node) { rejected.add(key); continue; }
            let fn=p;
            while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
            if(fn && !startup.has(spell(fn.name)) &&
                !fn.body?.statements.some(stmt=>statementOrder.has(stmt))) continue;
            if(tag(p)==="CallExpression" && spell(p.expression)==="UnitGroupUnit" &&
               p.arguments[0]===node) continue;
            if(tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=" &&
               tag(p.right)==="CallExpression" && spell(p.right.expression)==="UnitGroupEmpty" &&
               p.right.arguments.length===0 && tag(p.parent)==="ExpressionStatement" &&
               statementOrder.has(p.parent) && !emptyGroups.has(key)) {
                emptyGroups.set(key,statementOrder.get(p.parent));
            } else rejected.add(key);
        }
        for(const key of rejected) emptyGroups.delete(key);
    }
    function emptyGroupListener(p,fn,types) {
        if(!sampleGroups || !statementOrder.has(p.parent) || functions.has(fn) ||
            shadowedSelectors.has(fn) || types.length+1!==p.arguments.length ||
            constructors.get("UnitRefFromUnit")?.join()!=="unitref,unit") return false;
        const [,ref,filter,radius,enter]=p.arguments;
        if(tag(ref)!=="CallExpression" || spell(ref.expression)!=="UnitRefFromUnit" ||
            ref.arguments.length!==1) return false;
        const pick=ref.arguments[0];
        if(tag(pick)!=="CallExpression" || spell(pick.expression)!=="UnitGroupUnit" ||
            pick.arguments.length!==2) return false;
        // The startup event context is sampled, never reconstructed on load.
        // Preserve the original conversion and index, including zero.
        if(fn==="TriggerAddEventUnitCreated") {
            const [group,index]=pick.arguments, convert="libNtve_gf_ConvertUnitToUnitGroup";
            if(types.join()!=="unitref,string,string" || tag(filter)!=="StringLiteral" ||
               spell(radius)!=="null" || [convert,"EventUnit"].some(k=>functions.has(k)||shadowedSelectors.has(k)) ||
               tag(group)!=="CallExpression" || spell(group.expression)!==convert || group.arguments.length!==1 ||
               tag(index)!=="ElementAccessExpression" || tag(index.expression)!=="Identifier" ||
               tag(index.argumentExpression)!=="NumericLiteral") return false;
            const unit=group.arguments[0], row=indices.get(spell(index.expression)), slot=spell(index.argumentExpression);
            return tag(unit)==="CallExpression" && spell(unit.expression)==="EventUnit" &&
                unit.arguments.length===0 && !!row && /^(0|[1-9][0-9]*)$/.test(slot) &&
                Number(slot)<Number(spell(row.type.size));
        }
        if(tag(pick.arguments[0])!=="Identifier" ||
            tag(pick.arguments[1])!=="NumericLiteral" || !/^[1-9][0-9]*$/.test(spell(pick.arguments[1])) ||
            !(emptyGroups.get(spell(pick.arguments[0])) < statementOrder.get(p.parent))) return false;
        if(fn==="TriggerAddEventUnitDied") return types.join()==="unitref";
        const area=fn==="TriggerAddEventUnitRegion", ctor=area?"RegionFromId":"PointFromId";
        if(area ? types.join()!=="unitref,region,bool" :
            fn!=="TriggerAddEventUnitRangePoint" || types.join()!=="unitref,point,fixed,bool" ||
            tag(radius)!=="NumericLiteral") return false;
        return ["TrueKeyword","FalseKeyword"].includes(tag(area?radius:enter)) &&
            tag(filter)==="CallExpression" && spell(filter.expression)===ctor &&
            !functions.has(ctor) && !shadowedSelectors.has(ctor) && filter.arguments.length===1 &&
            tag(filter.arguments[0])==="NumericLiteral" && ids.get(ctor)?.has(Number(spell(filter.arguments[0])));
    }
    function placedCenter(arg,trigger) {
        const name=spell(arg.expression), args=arg.arguments;
        if (name==="PointWithOffset") {
            if (constructors.get(name)?.join(",")!=="point,point,fixed,fixed" || args.length!==3 ||
                !fixedArgument(args[1],"fixed",trigger) || !fixedArgument(args[2],"fixed",trigger)) return false;
            arg=args[0];
        }
        if (tag(arg)==="CallExpression" && spell(arg.expression)==="PointFromId")
            return fixedArgument(arg,"point",trigger);
        if (!ids.get("rangeUnits")?.size || tag(arg)!=="CallExpression" ||
            spell(arg.expression)!=="UnitGetPosition" || functions.has("UnitGetPosition") ||
            constructors.get("UnitGetPosition")?.join(",")!=="point,unit" || arg.arguments.length!==1) return false;
        const unit=arg.arguments[0];
        if (tag(unit)!=="CallExpression" || spell(unit.expression)!=="UnitFromId" || functions.has("UnitFromId") ||
            constructors.get("UnitFromId")?.join(",")!=="unit,int" || unit.arguments.length!==1 ||
            tag(unit.arguments[0])!=="NumericLiteral") return false;
        const id=spell(unit.arguments[0]);
        if (!/^[1-9][0-9]*$/.test(id) || !ids.get("rangeUnits").has(Number(id))) return false;
        if (!rangePoints.has(trigger)) rangePoints.set(trigger,[]);
        rangePoints.get(trigger).push([arg.pos,id]);
        return true;
    }
    // Anonymous regions are owned by the subscription. Reject even an indirect
    // escape through the event context before proving a persistent listener.
    let isolatedRegions;
    function regionsStayPrivate() {
        if (isolatedRegions!==undefined) return isolatedRegions;
        isolatedRegions=false;
        if (constructors.get("EventUnitRegion")?.join()!=="region" ||
            constructors.get("RegionGetCenter")?.join()!=="point,region" ||
            functions.has("RegionGetCenter") || functions.has("EventUnitRegion")) return false;
        const pending=[file];
        while (pending.length) {
            const n=pending.pop();
            sdk_utils.forEachChild(n,c=>{pending.push(c);});
            if (tag(n)!=="Identifier") continue;
            const key=spell(n);
            if (key==="RegionLastCreated") return false;
            if (key!=="EventUnitRegion") continue;
            const call=n.parent, use=call.parent;
            if (tag(call)!=="CallExpression" || call.expression!==n || call.arguments.length) return false;
            if (tag(use)==="CallExpression" && spell(use.expression)==="RegionGetCenter" &&
                use.arguments.length===1 && use.arguments[0]===call) continue;
            if (tag(use)==="BinaryExpression" && ["==","!="].includes(spell(use.operatorToken))) continue;
            return false;
        }
        return isolatedRegions=true;
    }
    // Only the registration owns this new shape. A bound can move later.
    // Compare the actual registered geometry, never rerun the source getter.
    const sampledAreas=new Map();
    function boundsSite(node,name,args,trigger) {
        if(!ids.get("observeBounds")?.size || sampledAreas.has(trigger) ||
            !ids.get("RegionFromId")?.size || !regionsStayPrivate()) return false;
        const event=node.parent, native="TriggerAddEventUnitRegion";
        if(tag(event)!=="CallExpression" || spell(event.expression)!==native ||
            shadowedSelectors.has(native) || events.get(native)?.join()!=="unitref,region,bool" ||
            event.arguments[2]!==node || tag(event.arguments[1])!=="NullKeyword" ||
            !["TrueKeyword","FalseKeyword"].includes(tag(event.arguments[3]))) return false;
        const matches=(a,names,signature)=>tag(a)==="CallExpression" &&
            names.includes(spell(a.expression)) && a.arguments.length===signature.length-1 &&
            constructors.get(spell(a.expression))?.join()===signature.join() &&
            !functions.has(spell(a.expression)) && !shadowedSelectors.has(spell(a.expression));
        function anchor(a) {
            if(!matches(a,["RegionGetBoundsMin","RegionGetBoundsMax"],["point","region"])) return null;
            const r=a.arguments[0];
            if(!matches(r,["RegionFromId"],["region","int"]) ||
                !fixedArgument(r,"region",trigger)) return null;
            return spell(a.expression)+"(RegionFromId("+spell(r.arguments[0])+"))";
        }
        let shape;
        if(name==="RegionCircle" && matches(node,[name],["region","point","fixed"])) {
            const center=anchor(args[0]);
            if(!center || tag(args[1])!=="NumericLiteral" || !/^[0-9]+(?:\.[0-9]+)?$/.test(spell(args[1])) ||
                !(Number(spell(args[1]))>0 && Number(spell(args[1]))<524288)) return false;
            shape=name+"("+center+","+spell(args[1])+")";
        } else if(name==="RegionRect" && matches(node,[name],["region","fixed","fixed","fixed","fixed"])) {
            const coords=[];
            for(const a of args) {
                if(!matches(a,["PointGetX","PointGetY"],["fixed","point"])) return false;
                const point=anchor(a.arguments[0]);
                if(!point) return false;
                coords.push(spell(a.expression)+"("+point+")");
            }
            shape=name+"("+coords.join(",")+")";
        } else return false;
        sampledAreas.set(trigger,[shape,spell(event.arguments[3])]);
        return true;
    }
    function literalRegion(node,name,args) {
        const owner=node.parent;
        if (tag(owner)!=="CallExpression" || spell(owner.expression)!=="TriggerAddEventUnitRegion" ||
            owner.arguments[2]!==node || !regionsStayPrivate()) return false;
        const fixed=n=>tag(n)==="NumericLiteral" && /^(0|[1-9][0-9]*)(\.[0-9]+)?$/.test(spell(n)) &&
            Number(spell(n))<524288;
        if (name==="RegionRect") return args.length===4 && args.every(fixed);
        const [center,radius]=args;
        return args.length===2 && fixed(radius) && Number(spell(radius))>0 &&
            tag(center)==="CallExpression" && spell(center.expression)==="Point" &&
            !functions.has("Point") && constructors.get("Point")?.join()==="point,fixed,fixed" &&
            center.arguments.length===2 && center.arguments.every(fixed);
    }
    // Only the player parameter is dynamic. Store the integer returned at
    // registration, never re-evaluate a mutable player group at checkpoint time.
    function samplePlayer(event,node,key) {
        // An event-context read can return a specific player or a wildcard.
        // Preserve the result of the original evaluation, never guess which.
        if(ids.has("observeEventPlayer") && tag(node)==="CallExpression" &&
           spell(node.expression)==="EventPlayer" && !node.arguments.length) {
            const name=spell(event.expression);
            if(functions.has("EventPlayer") || shadowedSelectors.has("EventPlayer") ||
               constructors.get("EventPlayer")?.join()!=="int" || shadowedSelectors.has(name)) return false;
            const signature=events.get(name)?.join();
            if(!((name==="TriggerAddEventKeyPressed" && signature==="int,int,bool,int,int,int") ||
                 (name==="TriggerAddEventPlayerPropChange" && signature==="int,int") ||
                 (name==="TriggerAddEventPlayerEffectUsed" && signature==="int,string"))) return false;
            const tail=event.arguments.slice(2);
            if(!tail.every(arg=>["Identifier","StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(arg))
                && !/[,;|\t\r\n]/.test(spell(arg)))) return false;
            // fixedArgument still checks every remaining argument against
            // the SDK and the unshadowed immutable declarations.
            if(!playerSelectors.has(key)) playerSelectors.set(key,[]);
            playerSelectors.get(key).push([event.pos,name,"EventPlayer()",tail.map(spell).join("|")]);
            return true;
        }
        if(!ids.get("observePlayers")?.size || tag(node)!=="CallExpression" ||
           spell(node.expression)!=="PlayerGroupPlayer" || node.arguments.length!==2 ||
           functions.has("PlayerGroupPlayer") || shadowedSelectors.has("PlayerGroupPlayer") ||
           constructors.get("PlayerGroupPlayer")?.join()!=="int,playergroup,int") return false;
        const name=spell(event.expression);
        if(shadowedSelectors.has(name)) return false;
        if(name==="TriggerAddEventDialogControl") {
            if(events.get(name)?.join()!=="int,int,int" || spell(event.arguments[2])!=="c_invalidDialogControlId" ||
               immutable.get("c_invalidDialogControlId")!=="int") return false;
        } else if(name!=="TriggerAddEventPlayerPropChange" || events.get(name)?.join()!=="int,int") return false;
        const [group,index]=node.arguments;
        if(tag(index)!=="NumericLiteral" || !/^[1-9][0-9]*$/.test(spell(index)) ||
           Number(spell(index))>2147483647) return false;
        if(tag(group)==="Identifier") {
            if(!playerGroups.has(spell(group))) return false;
        } else if(tag(group)!=="CallExpression" || spell(group.expression)!=="PlayerGroupActive" ||
                  group.arguments.length || functions.has("PlayerGroupActive") || shadowedSelectors.has("PlayerGroupActive") ||
                  constructors.get("PlayerGroupActive")?.join()!=="playergroup") return false;
        if(!playerSelectors.has(key)) playerSelectors.set(key,[]);
        playerSelectors.get(key).push([event.pos,name,tag(group)==="Identifier" ? spell(group) : "PlayerGroupActive()",spell(index)]);
        return true;
    }
    // A literal null timer registration has no concrete handle to rebind.
    // Keep the original subscription, but prove every direct comparison
    // uses a timer whose identity survives the checkpoint.
    const filteredTimers=new Map();
    function timerComparisons(callback) {
        if(functions.has("EventTimer") || shadowedSelectors.has("EventTimer")) return null;
        const bodies=file.statements.filter(n=>tag(n)==="FunctionDeclaration" &&
            n.body && spell(n.name)===callback);
        if(bodies.length!==1) return null;
        const body=bodies[0].body, todo=[body], targets=new Set();
        // The editor lowers a timer switch to a local capture followed by
        // comparisons. Only a single unconditional store may dominate them.
        const captures=new Map(), names=[], tests=[];
        while(todo.length) {
            const node=todo.pop();
            sdk_utils.forEachChild(node,c=>{todo.push(c);});
            if(tag(node)==="Identifier") names.push(node);
            if(tag(node)!=="CallExpression" || spell(node.expression)!=="EventTimer") continue;
            const test=node.parent;
            if(node.arguments.length || tag(test)!=="BinaryExpression") return null;
            if(spell(test.operatorToken)==="=" && test.right===node &&
                tag(test.left)==="Identifier" && tag(test.parent)==="ExpressionStatement" &&
                test.parent.parent===body) {
                const key=spell(test.left);
                const decl=body.statements.filter(s=>tag(s)==="VariableDeclaration" &&
                    spell(s.name)===key && spell(s.type)==="timer" && !s.initializer && s.end<=test.pos);
                if(decl.length!==1 || captures.has(key)) return null;
                captures.set(key,{decl:decl[0].name,store:test,reads:0});
            } else tests.push(node);
        }
        for(const node of names) {
            const capture=captures.get(spell(node));
            if(!capture || node===capture.decl || node===capture.store.left) continue;
            if(node.pos<capture.store.end) return null;
            capture.reads++;
            tests.push(node);
        }
        for(const capture of captures.values()) if(!capture.reads) return null;
        for(const node of tests) {
            const test=node.parent;
            if(tag(test)!=="BinaryExpression" ||
               !["==","!="].includes(spell(test.operatorToken))) return null;
            let item=test.left===node?test.right:test.left, suffix="", indexed=false;
            if(captures.size && tag(item)==="ElementAccessExpression") {
                const array=timerArrays.get(spell(item.expression)), slot=spell(item.argumentExpression);
                if(!array || tag(item.argumentExpression)!=="NumericLiteral" ||
                    !/^(0|[1-9][0-9]*)$/.test(slot) || Number(slot)>=array.size) return null;
            }
            while(["PropertyAccessExpression","ElementAccessExpression"].includes(tag(item))) {
                if(tag(item)==="PropertyAccessExpression") suffix="."+spell(item.name)+suffix;
                else {
                    if(indexed || !["Identifier","NumericLiteral"].includes(tag(item.argumentExpression))) return null;
                    indexed=true;
                    suffix="[i0]"+suffix;
                }
                item=item.expression;
            }
            if(tag(item)!=="Identifier") return null;
            const path=spell(item)+suffix;
            if(!timerOrigins.has(path)) return null;
            targets.add(path);
        }
        return targets.size?[...targets].sort():null;
    }
    function fixedArgument(arg,type,trigger) {
        const kind=tag(arg), raw=spell(arg);
        if (type==="timer") {
            const stmt=arg.parent?.parent;
            if(kind==="NullKeyword" && ids.has("timerFilters") && !shadowedSelectors.has("TriggerAddEventTimer") &&
               spell(arg.parent.expression)==="TriggerAddEventTimer" &&
               events.get("TriggerAddEventTimer")?.join()==="timer") {
                filteredTimers.set(trigger,null);
                return true;
            }
            if (kind==="ElementAccessExpression" && tag(arg.expression)==="Identifier") {
                const item=timerArrays.get(spell(arg.expression));
                const slot=spell(arg.argumentExpression);
                return !!item && order.has(stmt) && order.get(stmt)>item.created &&
                    tag(arg.argumentExpression)==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(slot) &&
                    Number(slot)<item.size;
            }
            if (recordSlots.size && order.has(stmt)) {
                let current=arg, path="", index=null;
                while (tag(current)==="PropertyAccessExpression" || tag(current)==="ElementAccessExpression") {
                    if (tag(current)==="PropertyAccessExpression") path="."+spell(current.name)+path;
                    else {
                        const slot=current.argumentExpression;
                        if (index!==null || tag(slot)!=="NumericLiteral" || !/^(0|[1-9][0-9]*)$/.test(spell(slot)))
                            return false;
                        index=Number(spell(slot));
                        path="[i0]"+path;
                    }
                    current=current.expression;
                }
                if (index!==null && tag(current)==="Identifier") {
                    path=spell(current)+path;
                    return recordSlots.has(path) && index<recordSlots.get(path) &&
                        order.get(stmt)>timerOrigins.get(path);
                }
            }
            return (kind==="Identifier" || kind==="PropertyAccessExpression") && timerOrigins.has(raw) && order.has(stmt) &&
                order.get(stmt)>timerOrigins.get(raw);
        }
        if (raw==="null") return !["int","bool","fixed"].includes(type);
        if (type==="bool" && (raw==="true" || raw==="false")) return true;
        if (kind==="NumericLiteral") return type==="int" || type==="fixed";
        if (kind==="StringLiteral") return type==="string";
        if (kind==="Identifier") return immutable.has(raw) && immutable.get(raw)===type;
        if (kind!=="CallExpression") return false;
        const name=spell(arg.expression), args=arg.arguments;
        if (functions.has(name)) return false;
        if (name==="RegionEntireMap") return type==="region" && !args.length;
        const signature=constructors.get(name);
        if (!signature || signature[0]!==type || args.length+1!==signature.length) return false;
        if (!args.length || name==="UnitFromId") return false;
        if (name==="UnitGetPosition" || name==="PointWithOffset") {
            const event=arg.parent;
            return type==="point" && tag(event)==="CallExpression" &&
                spell(event.expression)==="TriggerAddEventUnitRangePoint" && event.arguments[2]===arg &&
                (tag(event.arguments[1])==="NullKeyword" || unitPaths.has(trigger)) && placedCenter(arg,trigger);
        }
        if (name==="UnitRefToUnit") return false;
        if (name==="UnitRefFromVariable") {
            if (!variableUnits || type!=="unitref" || signature[1]!=="string" ||
                functions.has("UnitRefToUnit") || constructors.get("UnitRefToUnit")?.join(",")!=="unit,unitref" ||
                tag(args[0])!=="StringLiteral") return false;
            const path=spell(args[0]).slice(1,-1);
            // The caller must also prove a serialized unit field and all index bounds.
            if (!/^[A-Za-z_]\w*(?:\.[A-Za-z_]\w*|\[(?:0|[1-9][0-9]*)\])*$/.test(path)) return false;
            if (!unitPaths.has(trigger)) unitPaths.set(trigger,new Set());
            unitPaths.get(trigger).add(path);
            return true;
        }
        if (name==="RegionRect" || name==="RegionCircle") return literalRegion(arg,name,args) || boundsSite(arg,name,args,trigger);
        if (name==="RegionFromName") {
            if (tag(args[0])!=="StringLiteral") return false;
            const key=spell(args[0]).slice(1,-1);
            return !key.includes("\\") && ids.get(name)?.has(key)===true;
        }
        if (name==="AbilityCommand") {
            return tag(args[0])==="StringLiteral" && tag(args[1])==="NumericLiteral" &&
                /^(0|[1-9][0-9]*)$/.test(spell(args[1])) && Number(spell(args[1]))<=2147483647;
        }
        return tag(args[0])==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(spell(args[0])) &&
            ids.get(name)?.has(Number(spell(args[0])))===true;
    }
    // A runtime event owns its circle. Capture the point when the event is
    // registered. The point expression can depend on live map variables.
    const replacement=ids.has("replacementOwners");
    const replay=ids.has("dynamicCircles"), circles=new Map(), retains=new Set();
    function dynamicCircle(event,key) {
        if (!replay || tag(event.parent)!=="ExpressionStatement" ||
            events.get("TriggerAddEventUnitRegion")?.join()!=="unitref,region,bool" ||
            event.arguments.length!==4 || tag(event.arguments[1])!=="NullKeyword" ||
            !["TrueKeyword","FalseKeyword"].includes(tag(event.arguments[3])) ||
            !regionsStayPrivate()) return false;
        const area=event.arguments[2];
        if (tag(area)!=="CallExpression" || spell(area.expression)!=="RegionCircle" ||
            constructors.get("RegionCircle")?.join()!=="region,point,fixed" || area.arguments.length!==2 ||
            ["TriggerAddEventUnitRegion","RegionCircle","TriggerCreate","TriggerDestroy","Point","PointGetX","PointGetY"]
                .some(name=>functions.has(name) || shadowedSelectors.has(name))) return false;
        const [point,radius]=area.arguments;
        if (!["Identifier","ElementAccessExpression","PropertyAccessExpression"].includes(tag(point)) ||
            tag(radius)!=="NumericLiteral" || !/^[0-9]+(?:\.[0-9]+)?$/.test(spell(radius)) ||
            !(Number(spell(radius))>0 && Number(spell(radius))<524288)) return false;
        const site=[event.pos,spell(point),spell(radius),spell(event.arguments[3])];
        if (!circles.has(key)) circles.set(key,[]);
        circles.get(key).push(site);
        return true;
    }
    const stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (tag(node)!=="Identifier" || !names.has(spell(node))) continue;
        const key=spell(node), p=node.parent;
        if (tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) continue;
        if (modes.get(key)?.expr===p) continue;
        if ((replay || replacement) && tag(p)==="CallExpression" && (borrowedSlots.has(spell(p.expression)) ||
            spell(p.expression)==="TriggerWaitForTrigger")) retains.add(key);
        // A callback passed to a screen button normally escapes. A generated
        // action without any invocation cannot publish it. Keep assignments,
        // event registration, destroy and every other use under normal checks.
        if (stable && (ids.get("unusedActions")?.size || ids.get("screenCallbacks")?.has(key)) && tag(p)==="CallExpression" &&
            spell(p.expression)==="libNtve_gf_DisplayScreenButton" &&
            p.arguments.length===8 && p.arguments[7]===node) {
            let owner=p.parent;
            while(owner && tag(owner)!=="FunctionDeclaration") owner=owner.parent;
            if(owner && ids.get("unusedActions")?.has(spell(owner.name))) continue;
            // Only the wait compiler can attest a unique replayable slot.
            if(owner && ids.get("screenCallbacks")?.has(key)) continue;
        }
        if (borrowed.has(node) || (borrows && tag(p)==="CallExpression" && borrows(p,node))) continue;
        // The skip scope is serialized in the caller frame. Its callback is
        // a borrowed global, never an event binding on the target trigger.
        if (stable && tag(p)==="CallExpression" && tag(p.expression)==="Identifier") {
            const fn=spell(p.expression), slot=borrowedSlots.get(fn);
            if (slot && !functions.has(fn) &&
                p.arguments.length===slot[0] && p.arguments[slot[1]]===node) continue;
        }
        if (tag(p)==="CallExpression" && p.arguments[0]===node) {
            const fn=spell(p.expression);
            const clock=fn==="TriggerAddEventTimePeriodic" || fn==="TriggerAddEventTimeElapsed";
            // SC2 dispatches literal zero every game tick. Keep the native
            // subscription and suspend only its private listener during IO.
            const tick=stable && fn==="TriggerAddEventTimePeriodic" && !managed.has(key) &&
                p.arguments.length===3 && tag(p.arguments[1])==="NumericLiteral" &&
                /^0(?:\.0+)?$/.test(spell(p.arguments[1])) && tag(p.arguments[2])==="Identifier" &&
                spell(p.arguments[2])==="c_timeGame" && immutable.get("c_timeGame")==="int";
            if (stable && !functions.has(fn) && (events.has(fn) || tick || (clock && managed.has(key)))) {
                if (fn==="TriggerAddEventUnitRegion" && dynamicCircle(p,key)) continue;
                const stmt=p.parent, block=stmt.parent, init=block?.parent;
                if (tag(stmt)!=="ExpressionStatement" || tag(init)!=="FunctionDeclaration" ||
                        init.body!==block || !startup.has(spell(init.name))) {
                    unsafe.add(key);
                    continue;
                }
                if (!listeners.has(key)) listeners.set(key,[]);
                listeners.get(key).push([fn,init,p.pos]);
                if (placed.has(p)) {
                    const row=placed.get(p);
                    if (row[4] && row[3].startsWith("UnitRefFromVariable(") &&
                        !fixedArgument(p.arguments[1],"unitref",key)) unsafe.add(key);
                    if (row[0]==="UnitRangePoint" && row[3].startsWith(", UMSX_RangeOrigin(") &&
                        (!placedCenter(p.arguments[2],key) || rangePoints.get(key)?.length!==1)) unsafe.add(key);
                    if (!subscriptions.has(key)) subscriptions.set(key,new Set());
                    const signatures=subscriptions.get(key);
                    if (signatures.has(JSON.stringify(row))) unsafe.add(key);
                    signatures.add(JSON.stringify(row));
                    continue;
                }
                if (tick && !bound.has(key)) {
                    bound.add(key);
                    continue;
                }
                if (!clock) {
                    const types=events.get(fn);
                    if(types && emptyGroupListener(p,fn,types)) {
                        keyInputs.add(key);
                        continue;
                    }
                    // An event-context selector cannot be folded into a constant.
                    // Expose it only to the pass that records its evaluated value.
                    // A unit selector is not a literal wildcard. Allow only the
                    // guarded startup observer to certify its null context.
                    if (ids.has("unitInputs") && fn==="TriggerAddEventUnitDamaged" &&
                        types.join()==="unitref,int,int,string" && p.arguments.length===5 &&
                        tag(p.arguments[1])==="NullKeyword" && fixedArgument(p.arguments[2],"int",key) &&
                        fixedArgument(p.arguments[3],"int",key) && !shadowedSelectors.has(fn) &&
                        constructors.get("EventUnitDamageEffect")?.join()==="string" &&
                        !functions.has("EventUnitDamageEffect") && !shadowedSelectors.has("EventUnitDamageEffect") &&
                        tag(p.arguments[4])==="CallExpression" && !p.arguments[4].arguments.length &&
                        spell(p.arguments[4].expression)==="EventUnitDamageEffect") {
                        keyInputs.add(key);
                        continue;
                    }
                    if (ids.has("unitInputs") && ((fn==="TriggerAddEventUnitRegion" &&
                        types.join()==="unitref,region,bool" && p.arguments.length===4) ||
                        (fn==="TriggerAddEventUnitGainLevel" && types.join()==="unitref" && p.arguments.length===2)) &&
                        [fn,"EventUnit","UnitRefFromUnit","RegionFromId"].every(n=>
                            !functions.has(n) && !shadowedSelectors.has(n)) &&
                        constructors.get("UnitRefFromUnit")?.join()==="unitref,unit" &&
                        constructors.get("EventUnit")?.join()==="unit") {
                        const [,ref,region,direction]=p.arguments, event=ref.arguments?.[0];
                        if(tag(ref)==="CallExpression" && spell(ref.expression)==="UnitRefFromUnit" &&
                           ref.arguments.length===1 && tag(event)==="CallExpression" &&
                           spell(event.expression)==="EventUnit" && event.arguments.length===0 &&
                           (!region || (tag(region)==="CallExpression" && spell(region.expression)==="RegionFromId" &&
                           fixedArgument(region,"region",key) && ["TrueKeyword","FalseKeyword"].includes(tag(direction))))) {
                            keyInputs.add(key);
                            continue;
                        }
                    }
                    if (ids.has("keyInputs") && fn==="TriggerAddEventKeyPressed" &&
                        types.join()==="int,int,bool,int,int,int" && p.arguments.length===7 &&
                        !shadowedSelectors.has(fn) && !functions.has("EventKeyPressed") &&
                        !shadowedSelectors.has("EventKeyPressed") &&
                        constructors.get("EventKeyPressed")?.join()==="int" &&
                        tag(p.arguments[2])==="CallExpression" && !p.arguments[2].arguments.length &&
                        spell(p.arguments[2].expression)==="EventKeyPressed" &&
                        p.arguments.slice(1).every((arg,i)=>i===1 || fixedArgument(arg,types[i],key))) {
                        keyInputs.add(key);
                        continue;
                    }
                    if (types.length+1!==p.arguments.length ||
                            !p.arguments.slice(1).every((arg,i)=>fixedArgument(arg,types[i],key) ||
                                (i===0 && samplePlayer(p,arg,key)))) unsafe.add(key);
                    continue;
                }
            }
            if (clock && !functions.has(fn) && managed.has(key) && !bound.has(key)) {
                bound.add(key);
                continue;
            }
            // The waiting caller retains its own continuation. The target
            // trigger itself is only borrowed for the native subscription.
            if (stable && fn==="TriggerWaitForTrigger" && !functions.has(fn) &&
                    p.arguments.length===2 && ["TrueKeyword","FalseKeyword"].includes(tag(p.arguments[1]))) continue;
            if (allowed.has(fn) && !functions.has(fn)) {
                if (fn==="TriggerDestroy") destroyed.add(key);
                continue;
            }
        }
        if (tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=") {
            const expr=p.right, stmt=p.parent, block=stmt.parent, fn=block?.parent;
            if (tag(expr)==="CallExpression" && spell(expr.expression)==="TriggerCreate" &&
                expr.arguments.length===1 && tag(expr.arguments[0])==="StringLiteral" &&
                tag(stmt)==="ExpressionStatement" && tag(fn)==="FunctionDeclaration" &&
                fn.body===block && startup.has(spell(fn.name)) && !writes.has(key)) {
                const name=spell(expr.arguments[0]).slice(1,-1);
                if (functions.has(name)) {
                    writes.set(key,name);
                    creators.set(key,[fn,p.pos]);
                    if(factoryOrder && statementOrder.has(stmt)) factoryOrder.set(key,statementOrder.get(stmt));
                    continue;
                }
            }
        }
        unsafe.add(key);
    }
    if (stable) {
        const result=Object.create(null);
        for (const [key,callback] of writes) {
            if (exposed.has(callback) || unsafe.has(key) || destroyed.has(key) || !/^[a-zA-Z_]\w*$/.test(callback)) continue;
            const [owner,start]=creators.get(key);
            const uses=listeners.get(key)||[];
            if (replacement && (retains.has(key) || uses.length || managed.has(key) ||
                    [...writes.values()].filter(x=>x===callback).length!==1)) continue;
            if (replay) {
                if (!circles.has(key) || uses.length || retains.has(key) || managed.has(key) ||
                    [...writes.values()].filter(x=>x===callback).length!==1) continue;
                const rows=circles.get(key).sort((a,b)=>a[0]-b[0]).map(r=>r.slice(1));
                if (rows.some(r=>r[1]!==rows[0][1] || r[2]!==rows[0][2])) continue;
                result[key]=[callback,rows];
                continue;
            }
            if (modes.has(key) && modes.get(key).fn!==owner) continue;
            if (uses.some(([,fn,pos])=>fn!==owner || pos<=start)) continue;
            if (bound.has(key) && !managed.has(key) && uses.length!==1) continue;
            if (rangePoints.has(key) && (uses.length!==rangePoints.get(key).length ||
                [...writes.values()].filter(x=>x===callback).length!==1)) continue;
            if (sampledAreas.has(key) && (uses.length!==1 ||
                [...writes.values()].filter(x=>x===callback).length!==1)) continue;
            if (playerSelectors.has(key) && (uses.length!==playerSelectors.get(key).length ||
                [...writes.values()].filter(x=>x===callback).length!==1)) continue;
            if(filteredTimers.has(key)) {
                if(uses.length!==1 || [...writes.values()].filter(x=>x===callback).length!==1) continue;
                const targets=timerComparisons(callback);
                if(!targets) continue;
                filteredTimers.set(key,targets);
            }
            result[key]=[callback,uses.map(([name])=>name)];
            if (subscriptions.has(key) || unitPaths.has(key)) result[key].push([...(unitPaths.get(key)||[])].sort());
            if (subscriptions.has(key)) result[key].push([...subscriptions.get(key)].map(s=>JSON.parse(s)));
        }
        if (factoryOrder) {
            // Only admit factories whose original create statement is
            // reachable through the unique, unconditional startup chain.
            return JSON.stringify(Object.fromEntries(Object.entries(result)
                .filter(([id])=>factoryOrder.has(id))
                .sort(([a],[b])=>factoryOrder.get(a)-factoryOrder.get(b))));
        }
        if (ids.has("keyInputs") || ids.has("unitInputs")) return JSON.stringify(Object.fromEntries(
            [...keyInputs].filter(key=>result[key] && result[key][1].length===1 &&
                [...writes.values()].filter(cb=>cb===result[key][0]).length===1)
                .map(key=>[key,result[key][0]])));
        if (ids.has("modeGates")) return JSON.stringify([result,
            Object.fromEntries([...modes].filter(([key])=>result[key]).map(([key,v])=>[key,v.predicate]))]);
        return JSON.stringify(includeTimers ? [result,[...timerOrigins.keys()].sort(),Object.fromEntries([...rangePoints].map(([key,rows])=>[key,rows.sort((a,b)=>a[0]-b[0]).map(r=>r[1])])),
            Object.fromEntries([...playerSelectors].map(([key,rows])=>[key,rows.sort((a,b)=>a[0]-b[0]).map(r=>r.slice(1))])),Object.fromEntries(sampledAreas),Object.fromEntries(filteredTimers)] : result);
    }
    return JSON.stringify(Object.fromEntries([...writes].filter(([key])=>destroyed.has(key) && !unsafe.has(key))));
}

// A local include can own the trigger while expanded workers own all
// subscriptions. Inspect the rewritten include for residual registrations.
// The combined source has already passed the exclusive-use proof above.
function umsCircleOwner(source,key,callback) {
    const file=umsAnalysisFile("source.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return false;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    let declarations=0, factories=0, bodies=0;
    for (const n of file.statements) {
        if (tag(n)==="VariableDeclaration" && tag(n.type)==="TriggerKeyword" && spell(n.name)===key)
            declarations++;
        if (tag(n)==="FunctionDeclaration" && n.body && spell(n.name)===callback) bodies++;
    }
    return declarations===1 && bodies===1 && umsEveryNode(file,n=>{
        if (tag(n)==="CallExpression" && n.arguments.length &&
            ["TriggerAddEventUnitRegion","UMSX_TriggerAddEventUnitRegion"].includes(spell(n.expression))
            && spell(n.arguments[0])===key) return false;
        if (tag(n)!=="BinaryExpression" || spell(n.left)!==key) return true;
        const make=n.right;
        if (spell(n.operatorToken)!=="=" || tag(make)!=="CallExpression" ||
            spell(make.expression)!=="TriggerCreate" || make.arguments.length!==1 ||
            spell(make.arguments[0])!==JSON.stringify(callback)) return false;
        factories++;
        return true;
    }) && factories===1;
}
