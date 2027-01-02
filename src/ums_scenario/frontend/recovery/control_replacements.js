// A retained menu can hide its previous button before storing a new ID.
// Prove this from the helper body, never from a name or the map's identity.
function umsControlReplacements({tag,spell,call,sdkUI,defs,visibilityOnly,localIndices,stableArguments}) {
    const hides=new Set();
    for (const name of visibilityOnly) {
        const guard=defs.get(name).body.statements[0];
        const setter=guard.thenStatement.statements[0].expression;
        if (call(setter)==="DialogControlSetVisible" && sdkUI(setter) &&
            tag(setter.arguments[2])==="FalseKeyword") hides.add(name);
    }
    function hidden(expr) {
        if (!hides.has(call(expr)) || expr.arguments.length!==1) return null;
        const target=expr.arguments[0];
        return localIndices(target)?.length ? spell(target) : null;
    }
    function replacement(list,creator,lhs) {
        const index=list.indexOf(creator.parent);
        if (index<=0 || !sdkUI(creator) || !stableArguments(creator)) return false;
        // Only local cursor reads in the destination. A computed getter,
        // mutation, intervening branch or yield invalidates this pairing.
        const axes=localIndices(lhs);
        if (!axes?.length) return false;
        let fn=creator;
        while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if (!fn?.body) return false;
        const locals=[...fn.parameters,...fn.body.statements.filter(s=>tag(s)==="VariableDeclaration")];
        if (!axes.every(id=>locals.some(v=>spell(v.type)==="int" && spell(v.name)===id))) return false;
        for (let i=index-1;i>=0;i--) {
            if (tag(list[i])!=="ExpressionStatement") return false;
            const target=hidden(list[i].expression);
            if (!target) return false;
            if (target===spell(lhs)) return true;
        }
        return false;
    }
    return {hidden,replacement,hides};
}

// A local and a global cell can receive the same newly created control.
// Resolve the local only in the same straight-line block, before any cursor
// change. This is placement evidence, not a rewrite of either assignment.
function umsPlacementHost(host,{tag,spell,call,sdkUI}) {
    if (tag(host)!=="Identifier") return host;
    const setter=host.parent.parent, list=setter.parent?.statements;
    if (!list) return host;
    let fn=setter;
    while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
    if (!fn?.body.statements.some(s=>tag(s)==="VariableDeclaration" &&
            spell(s.type)==="int" && spell(s.name)===spell(host))) return host;
    const claim=expr=>tag(expr)==="BinaryExpression" && tag(expr.operatorToken)==="EqualsToken" &&
        call(expr.right)==="DialogControlLastCreated" && sdkUI(expr.right);
    for(let i=list.indexOf(setter)-1;i>=1;i--) {
        const stmt=list[i], expr=stmt.expression;
        if (tag(stmt)!=="ExpressionStatement") break;
        if (claim(expr)) {
            const previous=list[i-1].expression;
            if (tag(list[i-1])==="ExpressionStatement" && claim(previous) &&
                spell(previous.left)===spell(host)) return expr.left;
            if (tag(expr.left)!=="ElementAccessExpression") break;
        } else if (!call(expr)) break;
        // A nested mutation could change the local or one of its indices.
        const stack=[expr];
        while(stack.length) {
            const n=stack.pop();
            if ((tag(n)==="BinaryExpression" && n!==expr && spell(n.operatorToken).includes("=")) ||
                (["PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(n)) &&
                    (!n.operator || ["++","--"].includes(spell(n.operator))))) return host;
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
    }
    return host;
}

// Prove a value expression is independent of the current handle. This
// is deliberately narrower than a call-graph boundary. Mutating a loop
// index, calling a wrapper or even reading LastCreated would invalidate it.
function umsControlValue(expr,{tag,spell,call,defs,hiddenCalls,reads=umsControlArguments}) {
    const stack=[expr];
    while(stack.length) {
        const node=stack.pop();
        switch(tag(node)) {
            case "Identifier": case "TrueKeyword": case "FalseKeyword":
            case "NumericLiteral": case "StringLiteral": break;
            case "ParenthesizedExpression": stack.push(node.expression); break;
            case "ElementAccessExpression": stack.push(node.expression,node.argumentExpression); break;
            case "PrefixUnaryExpression":
                if(tag(node.operand)!=="NumericLiteral" || !/^[-+]\d/.test(spell(node))) return false;
                break;
            case "BinaryExpression":
                if(!["+","-","*"].includes(spell(node.operatorToken)) &&
                    !(spell(node.operatorToken)==="/" && tag(node.right)==="NumericLiteral" &&
                      /^[1-9][0-9]{0,8}(?:\.0+)?$/.test(spell(node.right)))) return false;
                stack.push(node.left,node.right);
                break;
            case "CallExpression": {
                const id=call(node);
                if(!id || defs.has(id) || hiddenCalls.has(id) || id==="DialogControlLastCreated" ||
                    reads.get(id)!==node.arguments.length) return false;
                stack.push(...node.arguments);
                break;
            }
            default: return false;
        }
    }
    return true;
}

function umsControlClaimTail({tag,spell,call,sdkUI,defs,hiddenCalls,shadowedConstants,
                              path,claimIndices,localIndices,journalOnly}) {
    // Only the post-assignment scan may consume these setters. Do not
    // broaden journalOnly, which also proves pre-assignment handoffs.
    const axes=node=>claimIndices(node) ?? localIndices(node);
    const textures=new Set(["libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemImage2",
        "libNtve_gf_SetDialogItemStyle"]);
    // Constant color arithmetic cannot change LastCreated. Avoid evaluating
    // Galaxy arithmetic in JavaScript and require literal nonzero divisors.
    function channel(node) {
        if(tag(node)==="NumericLiteral") return true;
        if(tag(node)==="ParenthesizedExpression") return channel(node.expression);
        if(tag(node)!=="BinaryExpression") return false;
        const op=spell(node.operatorToken);
        if(op==="/") return channel(node.left) && tag(node.right)==="NumericLiteral" &&
            /^[1-9][0-9]{0,8}$/.test(spell(node.right));
        return ["+","-","*"].includes(op) && channel(node.left) && channel(node.right);
    }
    function afterClaim(expr,lhs,anchors,advanced) {
        if (!advanced && journalOnly(expr)) return true;
        if (!sdkUI(expr)) return false;
        const name=call(expr);
        // The text belongs to this constructor, including per-player
        // names and localized values. Never re-evaluate it during load.
        if (!advanced && name==="libNtve_gf_SetDialogItemText") {
            const [item,caption,players]=expr.arguments;
            // A fixed named cell can be styled through the stock cursor
            // immediately afterwards. Never cross an index computation,
            // a branch, a helper, or a cursor read in the caption itself.
            const fixed=tag(item)==="ElementAccessExpression" && spell(item)===spell(lhs) &&
                claimIndices(item)?.every(axis=>/^(0|[1-9][0-9]{0,8})$/.test(axis));
            return (fixed || (call(item)==="DialogControlLastCreated" && sdkUI(item))) &&
                call(players)==="PlayerGroupAll" &&
                [caption,players].every(v=>umsControlValue(v,{tag,spell,call,defs,hiddenCalls}));
        }
        if (!advanced && (name==="DialogSetPositionRelative" || name==="DialogSetFullscreen"))
            return expr.arguments.every(v=>axes(v) || ["NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(v))
                || (tag(v)==="PrefixUnaryExpression" && tag(v.operand)==="NumericLiteral")
                || (call(v)==="DialogLastCreated" && sdkUI(v)));
        // A fade on the named scalar just assigned cannot read the
        // engine cursor. Keep this out of the pre-assignment proof.
        if (!advanced && name==="DialogControlFadeTransparency") {
            const [target, group, duration, opacity]=expr.arguments;
            return axes(target) && axes(lhs) &&
                spell(target)===spell(lhs) && call(group)==="PlayerGroupAll" &&
                !group.arguments.length && !defs.has("PlayerGroupAll") && !hiddenCalls.has("PlayerGroupAll") &&
                tag(duration)==="NumericLiteral" && tag(opacity)==="NumericLiteral";
        }
        // Range and tint writes may follow the handle assignment. Reject
        // computed indices or helper calls that can replace LastCreated.
        if (!advanced && ["libNtve_gf_SetDialogItemMinimumValue","libNtve_gf_SetDialogItemMaximumValue",
                          "libNtve_gf_SetDialogItemCurrentValue","libNtve_gf_SetDialogItemFillColor"].includes(name)) {
            const [target,value,group]=expr.arguments;
            if (expr.arguments.length!==3 || !axes(target) || spell(target)!==spell(lhs) ||
                call(group)!=="PlayerGroupAll" || group.arguments.length ||
                defs.has("PlayerGroupAll") || hiddenCalls.has("PlayerGroupAll")) return false;
            if (name.endsWith("FillColor")) {
                const ctor=call(value);
                return ["Color","ColorWithAlpha"].includes(ctor) && !defs.has(ctor) && !hiddenCalls.has(ctor)
                    && value.arguments.length===(ctor==="Color"?3:4) && value.arguments.every(channel);
            }
            return channel(value) || !!claimIndices(value);
        }
        if (!textures.has(name) && !["libNtve_gf_SetDialogItemRenderPriority","libNtve_gf_SetDialogItemColor","libNtve_gf_SetDialogItemDesaturationColor","libNtve_gf_SetDialogItemImageType","libNtve_gf_SetDialogItemDesaturated",
              "DialogControlSetPositionRelative"].includes(name)) return false;
        const [item,second,third,host,relative,x,y]=expr.arguments;
        const all=g=>call(g)==="PlayerGroupAll" && !g.arguments.length &&
            !defs.has("PlayerGroupAll") && !hiddenCalls.has("PlayerGroupAll");
        const numeric=v=>tag(v)==="NumericLiteral" || tag(v)==="Identifier" ||
            (tag(v)==="PrefixUnaryExpression" && tag(v.operand)==="NumericLiteral");
        if (!(call(item)==="DialogControlLastCreated" && sdkUI(item)) &&
            !(axes(item) && spell(item)===spell(lhs))) return false;
        if (name==="libNtve_gf_SetDialogItemColor" || name==="libNtve_gf_SetDialogItemDesaturationColor") {
            // The color adapter records the tint. A computed channel could
            // run another constructor and invalidate the LastCreated cursor.
            const ctor=call(second);
            return all(third) && ["Color","ColorWithAlpha"].includes(ctor) &&
                !defs.has(ctor) && !hiddenCalls.has(ctor) &&
                second.arguments.length===(ctor==="Color"?3:4) &&
                second.arguments.every(channel);
        }
        if (name==="libNtve_gf_SetDialogItemRenderPriority")
            return !advanced && all(third) && numeric(second);
        if (textures.has(name))
            return tag(second)==="StringLiteral" && all(third);
        if (name==="libNtve_gf_SetDialogItemImageType")
            return all(third) && (tag(second)==="NumericLiteral" ||
                (tag(second)==="Identifier" && umsUIConstants.has(spell(second)) &&
                 !shadowedConstants.has(spell(second))));
        if (name==="libNtve_gf_SetDialogItemDesaturated")
            return ["TrueKeyword","FalseKeyword"].includes(tag(second)) && all(third);
        if (name!=="DialogControlSetPositionRelative" || !all(second) ||
                ![third,relative,x,y].every(numeric)) return false;
        const reference=umsPlacementHost(host,{tag,spell,call,sdkUI});
        const selector=node=>{
            if(tag(node)==="ElementAccessExpression") {
                const cursor=node.argumentExpression, getter=call(cursor);
                if (["IntLoopCurrent","IntLoopCurrentDeprecated"].includes(getter) &&
                    !cursor.arguments.length && !hiddenCalls.has(getter) && !defs.has(getter) &&
                    umsDialogNeutral.get(getter)===0 && axes(node.expression)?.length===0) return [getter+"()"];
            }
            return axes(node);
        };
        const indices=selector(lhs), targets=selector(reference);
        if (!indices || !targets || path(reference)===path(lhs)) return false;
        // A literal host never advances. The ownership pass must still
        // match its exact creation cell before admitting this link.
        const fixed=indices.length===0 && targets.length===1 && /^(0|[1-9]\d{0,5})$/.test(targets[0]);
        if (!fixed && (indices.length!==targets.length || indices.some((v,i)=>v!==targets[i]))) return false;
        anchors.add(reference);
        return true;
    }
    // Local spacing counters may be interleaved with styling. Once a
    // selector changes, even identical source text can name a different
    // control. In that case only a terminal counter sequence is safe.
    // GUI layouts compute offsets from earlier integer counters. These
    // expressions cannot publish a handle or invoke another constructor.
    // Unknown nodes (including calls, increments and indexing) stop proof.
    function localArithmetic(expr, locals) {
        const stack=[expr];
        while (stack.length) {
            const node=stack.pop();
            switch (tag(node)) {
                case "NumericLiteral": break;
                case "Identifier":
                    if (!locals.has(spell(node))) return false;
                    break;
                case "ParenthesizedExpression": stack.push(node.expression); break;
                case "BinaryExpression":
                    if (!["+","-","*"].includes(spell(node.operatorToken))) return false;
                    stack.push(node.left,node.right);
                    break;
                default: return false;
            }
        }
        return true;
    }
    return function claimTail(list, at, lhs, anchors) {
        const selectors=axes(lhs);
        let advanced=false, moved=false;
        let locals;
        while (at<list.length && tag(list[at])==="ExpressionStatement") {
            const expr=list[at].expression;
            if (!moved && afterClaim(expr,lhs,anchors,advanced)) {
                at++;
                continue;
            }
            if (tag(expr)!=="BinaryExpression" || tag(expr.left)!=="Identifier" ||
                !["=","+=","-="].includes(spell(expr.operatorToken))) break;
            if (!locals) {
                let fn=expr;
                while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
                if (!fn?.body) break;
                locals=new Set(fn.body.statements.filter(s=>tag(s)==="VariableDeclaration" &&
                    spell(s.type)==="int" && s.pos<expr.pos).map(s=>spell(s.name)));
            }
            const counter=spell(expr.left);
            if (!locals.has(counter)) break;
            if (tag(expr.right)!=="Identifier" && !localArithmetic(expr.right,locals)) break;
            advanced=true;
            if (!selectors || selectors.includes(counter)) moved=true;
            at++;
        }
        if (at===list.length-1 && tag(list[at])==="ReturnStatement") {
            const result=list[at].expression;
            if (!result || ["TrueKeyword","FalseKeyword"].includes(tag(result))) at++;
        }
        return at;
    };
}

// Arguments of the next constructor can still read the previous handle.
// Walk source bodies iteratively. A cycle or unresolved call cannot prove
// a boundary. A completed body is reusable, its arguments are checked anew.
function umsControlBoundary({tag,call,defs,hiddenCalls}, catalog=umsControlArguments) {
    const proven=new Set();
    return function independent(args) {
        const active=new Set(), stack=[...args];
        while (stack.length) {
            const node=stack.pop();
            if (typeof node==="string") {
                active.delete(node);
                proven.add(node);
                continue;
            }
            if (tag(node)==="CallExpression") {
                const name=call(node);
                if (!name || name==="DialogControlLastCreated" || hiddenCalls.has(name)) return false;
                // Arguments are separate from the function body. Nested
                // calls of the same helper are not recursive definitions.
                stack.push(...node.arguments);
                if (defs.has(name)) {
                    const fn=defs.get(name);
                    if (!fn || fn.parameters.length!==node.arguments.length || active.has(name)) return false;
                    if (!proven.has(name)) {
                        active.add(name);
                        stack.push(name,fn.body);
                    }
                } else if (catalog.get(name)!==node.arguments.length) return false;
            } else sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        return true;
    };
}

// Prove that a following GUI grid cannot borrow the previous control.
// A loop might never run. Never carry a constructor out of a loop or
// into the next iteration. Only accept an immediate same-block handoff.
function umsIndependentGrid(tail,{tag,spell,call,sdkUI,stockType,hiddenCalls,defs}) {
    const stack=[...tail];
    let paired=false;
    while(stack.length) {
        const node=stack.pop();
        if(tag(node)==="CallExpression") {
            const name=call(node);
            if(!name || hiddenCalls.has(name) || defs.has(name)) return false;
            if(name==="DialogControlLastCreated" && sdkUI(node)) {
                const assign=node.parent, stmt=assign.parent, list=stmt.parent?.statements;
                if(tag(assign)!=="BinaryExpression" || spell(assign.operatorToken)!=="=" ||
                    assign.right!==node || tag(assign.left)!=="ElementAccessExpression" ||
                    tag(stmt)!=="ExpressionStatement" || !list) return false;
                const prev=list[list.indexOf(stmt)-1];
                if(!prev || tag(prev)!=="ExpressionStatement" ||
                    tag(prev.expression)!=="CallExpression" || !stockType(prev.expression)) return false;
                paired=true;
            } else if(umsControlArguments.get(name)!==node.arguments.length) {
                if(tag(node.parent)!=="ExpressionStatement" || !sdkUI(node) ||
                    !(stockType(node) || /^(DialogControlSet|libNtve_gf_SetDialogItem)/.test(name) ||
                      name==="DialogControlFadeTransparency")) return false;
            }
        }
        sdk_utils.forEachChild(node,child=>{stack.push(child);});
    }
    return paired;
}

// A second LastCreated copy is safe only when every read of the local
// resolves back to the same named cell as a placement argument. Escapes,
// shadowing and aliases used by another constructor remain unproven.
function umsPlacementScratch(assign,{tag,spell,call,sdkUI}) {
    const stmt=assign.parent, list=stmt.parent?.statements;
    if(!list) return null;
    const previous=list[list.indexOf(stmt)-1]?.expression;
    if(tag(previous)!=="BinaryExpression" || spell(previous.operatorToken)!=="=" ||
       tag(previous.left)!=="Identifier" || call(previous.right)!=="DialogControlLastCreated" ||
       !sdkUI(previous.right)) return null;
    let fn=stmt;
    while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
    if(!fn) return null;
    const name=spell(previous.left);
    const decl=fn.body.statements.find(s=>tag(s)==="VariableDeclaration" &&
        spell(s.type)==="int" && spell(s.name)===name && s.pos<previous.pos);
    if(!decl) return null;
    // A later unconditional write in the function body kills the alias,
    // even when the previous placement ran inside a loop.
    const overwrite=fn.body.statements.find(s=>s.pos>assign.end && tag(s)==="ExpressionStatement" &&
        tag(s.expression)==="BinaryExpression" && spell(s.expression.operatorToken)==="=" &&
        tag(s.expression.left)==="Identifier" && spell(s.expression.left)===name &&
        call(s.expression.right)==="DialogControlLastCreated" && sdkUI(s.expression.right));
    let reads=0;
    // A direct assignment in the function body dominates every later use.
    // Inside a branch or loop the previous value can still reach a join.
    const direct=stmt.parent===fn.body;
    const pending=fn.body.statements.filter(s=>
        (!direct || s.pos>=stmt.pos) && (!overwrite || s.pos<overwrite.pos));
    while(pending.length) {
        const node=pending.pop();
        if(tag(node)==="Identifier" && spell(node)===name && node!==decl.name && node!==previous.left) {
            const parent=node.parent;
            if(tag(parent)==="BinaryExpression" && parent.left===node && spell(parent.operatorToken)==="=" &&
               spell(parent.right)==="c_invalidDialogControlId" && parent.pos<previous.pos) continue;
            if(call(parent)!=="DialogControlSetPositionRelative" || !sdkUI(parent) ||
               parent.arguments[3]!==node || umsPlacementHost(node,{tag,spell,call,sdkUI})!==assign.left)
                return null;
            reads++;
        }
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
    }
    return reads ? previous : null;
}

// A step can change a sibling field but must not mutate the claim itself,
// its selector variables or the engine cursor via a computed subexpression.
function umsSiblingStep(step,target,{tag,spell,claimIndices}) {
    if(tag(step)!=="BinaryExpression" || !["+=","-="].includes(spell(step.operatorToken))) return false;
    function member(n) {
        while(tag(n)==="ElementAccessExpression") n=n.expression;
        if(tag(n)!=="PropertyAccessExpression" || tag(n.expression)!=="Identifier") return null;
        return [spell(n.expression),spell(n.name)];
    }
    const a=member(target), b=member(step.left), c=member(step.right);
    const indices=claimIndices(target), selectors=claimIndices(step.left);
    return !!(a && b && c && a[0]===b[0] && b[0]===c[0] && a[1]!==b[1] && a[1]!==c[1] &&
        tag(step.right)==="PropertyAccessExpression" && indices && selectors &&
        selectors.length<indices.length && selectors.every((name,i)=>name===indices[i]));
}


// Prove the suffix cannot consume the implicit control cursor. A constructor
// inside a conditional or loop never establishes a barrier on other paths.
// Any reuse of a dynamic subscript after the handoff needs a separate proof.
function umsCursorExit({tag,spell,call,defs,hiddenCalls,scalarGlobals,localNames,sdkUI,stockType,safeArguments,claimIndices,path,shadowedConstants}) {
    const neutral=new Map(umsControlArguments);
    // Only the two read-only player queries from the tail catalog are
    // valid in a guard. Bank mutations and waits stay outside this proof.
    for(const name of ["PlayerStatus","PlayerType"])
        if(umsControlTail.has(name)) neutral.set(name,umsControlTail.get(name));
    // A user helper may update an explicit handle after a handoff. Its
    // arguments and every nested call must still avoid LastCreated. Keep
    // these effects out of the replay and constructor-argument catalogs.
    for(const [name,count] of umsDimensionReads) neutral.set(name,count);
    for(const name of ["libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemStyle",
                       "libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemColor"])
        if(umsControlArities.get(name)===3) neutral.set(name,3);
    const independent=umsControlBoundary({tag,call,defs,hiddenCalls},neutral);
    const knownWindow=new Set(["DialogCreate","DialogSetVisible","DialogSetImageVisible",
        "DialogSetFullscreen","DialogSetSize","DialogSetPosition","DialogSetPositionRelative","DialogSetRenderPriority"]);
    function transparent(root,axes,animation) {
        const stack=[root];
        while(stack.length) {
            const node=stack.pop();
            if(tag(node)==="Identifier" && axes.includes(spell(node))) return false;
            if(tag(node)==="CallExpression") {
                const name=call(node);
                if(!name || hiddenCalls.has(name) || name==="DialogControlLastCreated") return false;
                if(defs.has(name)) {
                    if(!independent([node])) return false;
                    continue;
                }
                // These operations do not consume the implicit control. Walk
                // every operand and the resumed suffix, including zero-trip loops.
                const fade = name==="DialogControlFadeTransparency" && sdkUI(node);
                // An unresolved scalar can be a borrowed handle from an
                // include. Its identity cannot be checked in this scope.
                if(fade && tag(node.arguments[0])==="Identifier" &&
                   !hiddenCalls.has(spell(node.arguments[0]))) return false;
                if(fade && animation && path(node.arguments[0])===animation.target)
                    animation.observed=true;
                // A gameplay loop may follow the last control. Inspect all
                // nested operands without admitting its calls in constructors.
                const gameplay=animation && (umsUnitCursorTail.get(name)===node.arguments.length ||
                    umsDispatchCursorTail.get(name)===node.arguments.length);
                if(!fade && !gameplay && neutral.get(name)!==node.arguments.length && !(sdkUI(node) &&
                   (knownWindow.has(name) || stockType(node) ||
                    /^(DialogControlSet|libNtve_gf_SetDialogItem)/.test(name)))) return false;
            }
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
        }
        return true;
    }
    function timedMotion(block,lhs) {
        if(tag(block)!=="Block" || tag(lhs)!=="Identifier" || !hiddenCalls.has(spell(lhs))) return false;
        // Only a named target survives a suspension. Check every nested
        // operand and keep walking the outer suffix for the zero-trip path.
        let moved=false, ticks=0;
        for(const stmt of block.statements) {
            if(tag(stmt)!=="ExpressionStatement") return false;
            const e=stmt.expression, name=call(e);
            if(name==="Wait") {
                if(!moved || defs.has(name) || hiddenCalls.has(name) || e.arguments.length!==2 ||
                   tag(e.arguments[0])!=="NumericLiteral" || spell(e.arguments[1])!=="c_timeGame" ||
                   shadowedConstants.has("c_timeGame")) return false;
                ticks++;
                moved=false;
                continue;
            }
            if(name==="libNtve_gf_SetDialogItemRotation" && sdkUI(e) &&
               spell(e.arguments[0])===spell(lhs) && safeArguments(e.arguments.slice(1))) {
                moved=true;
                continue;
            }
            if(tag(e)!=="BinaryExpression" || !["+=","-="].includes(spell(e.operatorToken)) ||
               tag(e.left)!=="Identifier" || spell(e.left)===spell(lhs) ||
               tag(e.right)!=="NumericLiteral") return false;
        }
        return ticks>0 && !moved;
    }
    // Check paths that may still observe the incoming control. A break
    // leaves the cursor intact, so the caller always scans the loop exit.
    // Once an unconditional constructor executes, later reads in that
    // iteration refer to the new item. Never treat a conditional as such
    // a barrier for the statements following it.
    function loopBody(block,depth=0) {
        if(depth>32 || tag(block)!=="Block") return false;
        for(const stmt of block.statements) {
            if(tag(stmt)==="BreakStatement" || tag(stmt)==="ContinueStatement") return true;
            if(tag(stmt)==="IfStatement") {
                if(!independent([stmt.expression]) || !loopBody(stmt.thenStatement,depth+1) ||
                   (stmt.elseStatement && !loopBody(stmt.elseStatement,depth+1))) return false;
                continue;
            }
            if(tag(stmt)!=="ExpressionStatement") return false;
            const expr=stmt.expression;
            if(stockType(expr)) return safeArguments(expr.arguments);
            if(!transparent(expr,[])) return false;
        }
        return true;
    }
    // A void helper may consume LastCreated after its own allocation.
    // 0 leaves at least one path open; 1 overwrites on every path. A
    // return, loop or opaque call on any open path prevents this proof.
    function throughBlock(block,depth) {
        if(depth>32 || tag(block)!=="Block") return -1;
        for(const stmt of block.statements) {
            if(tag(stmt)==="VariableDeclaration" && !stmt.initializer) continue;
            if(tag(stmt)==="IfStatement") {
                if(!independent([stmt.expression])) return -1;
                const left=throughBlock(stmt.thenStatement,depth+1);
                const right=stmt.elseStatement ? throughBlock(stmt.elseStatement,depth+1) : 0;
                if(left<0 || right<0) return -1;
                if(left && right) return 1;
                continue;
            }
            if(tag(stmt)!=="ExpressionStatement") return -1;
            const node=stmt.expression;
            if(stockType(node)) return safeArguments(node.arguments) ? 1 : -1;
            if(!independent([node])) return -1;
        }
        return 0;
    }
    const summaries=new Map();
    function helperExit(node) {
        const name=call(node), fn=defs.get(name);
        if(!name || !fn?.body || spell(fn.type)!=="void" || hiddenCalls.has(name) ||
           fn.parameters.length!==node.arguments.length || !safeArguments(node.arguments)) return -1;
        if(!summaries.has(name)) summaries.set(name,throughBlock(fn.body,0));
        return summaries.get(name);
    }
    // A branch-local allocation can escape through the enclosing suffix.
    // Follow only structured if joins. Loops need a separate back-edge proof.
    function joinedTail(list,start) {
        const suffix=list.slice(start);
        let scope=list[start]?.parent;
        while(tag(scope)==="Block" && tag(scope.parent)==="IfStatement") {
            const branch=scope.parent;
            scope=branch.parent;
            if(tag(scope)!=="Block") return null;
            const at=scope.statements.indexOf(branch);
            if(at<0) return null;
            suffix.push(...scope.statements.slice(at+1));
        }
        return tag(scope?.parent)==="FunctionDeclaration" ? suffix : null;
    }
    // A literal pause is justified by one explicit transition on this
    // path. Never carry the credit from one arm of a conditional to another.
    function transitionTail(items,lhs,observed,depth=0) {
        if(depth>32) return false;
        for(const stmt of items) {
            if(tag(stmt)==="ReturnStatement")
                return ["TrueKeyword","FalseKeyword"].includes(tag(stmt.expression));
            if(tag(stmt)==="IfStatement") {
                if(!independent([stmt.expression])) return false;
                for(const arm of [stmt.thenStatement,stmt.elseStatement].filter(Boolean))
                    if(tag(arm)!=="Block" || !transitionTail(arm.statements,lhs,observed,depth+1)) return false;
                observed=false;
                continue;
            }
            if(tag(stmt)!=="ExpressionStatement") return false;
            const expr=stmt.expression, name=call(expr);
            if(stockType(expr)) return safeArguments(expr.arguments);
            if(!name || hiddenCalls.has(name) || defs.has(name)) return false;
            const args=expr.arguments;
            if(name==="Wait" && observed && args.length===2 && tag(args[0])==="NumericLiteral" &&
               spell(args[1])==="c_timeGame" && !shadowedConstants.has("c_timeGame")) {
                observed=false;
            } else if(name==="TriggerEnable" && args.length===2 && tag(args[0])==="Identifier" &&
                      ["TrueKeyword","FalseKeyword"].includes(tag(args[1]))) {
                continue;
            } else if(name==="DialogControlFadeTransparency" && sdkUI(expr) &&
                      spell(args[0])===spell(lhs) && safeArguments(args.slice(1))) {
                observed=true;
            } else return false;
        }
        return true;
    }
    return function closed(list,start,lhs,top,publication) {
        const animation={target:path(lhs),observed:false};
        if(!top) {
            // The assignment has already executed in this arm. Check its
            // suffix and every enclosing join, never an alternative arm.
            const scalar=tag(lhs)==="Identifier" && scalarGlobals.has(spell(lhs)) && !localNames.has(spell(lhs));
            if(!scalar && (tag(lhs)!=="PropertyAccessExpression" || animation.target.includes("[") ||
               animation.target.includes("?"))) return false;
            const joined=joinedTail(list,start);
            if(!joined) return false;
            list=joined;
            start=0;
            top=true;
        } else if(publication!==undefined && tag(lhs)==="PropertyAccessExpression" &&
                  !animation.target.includes("[") && !animation.target.includes("?") &&
                  list.slice(publication+1,start).some(stmt=>{
                      const e=stmt.expression;
                      return call(e)==="DialogControlFadeTransparency" && sdkUI(e) &&
                          spell(e.arguments[0])===spell(lhs);
                  }) && transitionTail(list.slice(start),lhs,true)) return true;
        const axes=claimIndices(lhs);
        if(!axes) {
            while(tag(lhs)==="PropertyAccessExpression") lhs=lhs.expression;
            if(tag(lhs)!=="Identifier") return false;
        }
        for(let i=start;i<list.length;i++) {
            const stmt=list[i];
            if(tag(stmt)==="ExpressionStatement" && stockType(stmt.expression))
                return safeArguments(stmt.expression.arguments);
            if(!axes?.length && tag(stmt)==="ExpressionStatement" && defs.has(call(stmt.expression))) {
                const state=helperExit(stmt.expression);
                if(state>0) return true;
                if(state===0) continue;
            }
            // The body sees the old cursor only up to the first constructor.
            // A zero-trip loop leaves it live, so keep checking the suffix.
            if(tag(stmt)==="ForStatement" && !stmt.initializer && stmt.condition &&
               tag(stmt.statement)==="Block" && transparent(stmt.condition,axes||[]) &&
               (!stmt.incrementor || transparent(stmt.incrementor,[]))) {
                const first=stmt.statement.statements[0];
                if(tag(first)==="ExpressionStatement" && stockType(first.expression) &&
                   safeArguments(first.expression.arguments)) continue;
                if(!axes?.length && loopBody(stmt.statement)) continue;
            }
            if(!axes?.length && tag(stmt)==="WhileStatement" &&
               independent([stmt.expression]) && (loopBody(stmt.statement) || timedMotion(stmt.statement,lhs))) continue;
            // A plain suspension is not evidence that the cursor is safe.
            // Admit only the literal game-time step of an observed fade.
            const wait=stmt.expression;
            if(tag(stmt)==="ExpressionStatement" && call(wait)==="Wait") {
                if(!animation.observed || !animation.target || animation.target.includes("?") ||
                   defs.has("Wait") || hiddenCalls.has("Wait") || wait.arguments.length!==2 ||
                   tag(wait.arguments[0])!=="NumericLiteral" || spell(wait.arguments[1])!=="c_timeGame" ||
                   shadowedConstants.has("c_timeGame")) return false;
                animation.observed=false;
                continue;
            }
            if(!transparent(stmt,axes||[],animation)) return false;
            if(tag(stmt)==="ReturnStatement") return true;
        }
        return top;
    };
}

// A final trigger dispatch can run synchronously. Prove that the callback
// either returns without consuming the cursor or creates its own first.
function umsDispatchTail(file,{tag,spell,call,defs,hiddenCalls,stockType,safeArguments}) {
    const cache=new Map();
    const literal=n=>["TrueKeyword","FalseKeyword"].includes(tag(n));
    const native=(node,name,size)=>call(node)===name && node.arguments.length===size &&
        !defs.has(name) && !hiddenCalls.has(name);
    // A worker can animate windows before allocating its own first control.
    // Inspect nested arguments and loop bodies too. Never execute this prefix
    // during reconstruction or assume that a scheduled worker ran first.
    const motion=new Map([["DialogSetPosition",4],["DialogSetVisible",3],
        ["DialogSetImageVisible",2],["DialogCreate",6],["DialogLastCreated",0],
        ["Wait",2],["PlayerGroupAll",0],["SoundLink",2],["SoundPlay",4],
        ["SoundLastPlayed",0],["DialogControlFadeTransparency",4],
        ["libNtve_gf_SetDialogItemRotation",3]]);
    function independentMotion(root) {
        const stack=[root];
        while(stack.length) {
            const n=stack.pop();
            if(tag(n)==="CallExpression" && (!motion.has(call(n)) ||
               !native(n,call(n),motion.get(call(n))))) return false;
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        return true;
    }
    // Build the reference lists once, even when many controls dispatch
    // to different workers. Retain all uses, including local shadows.
    let references;
    function triggerUses(id) {
        if(!references) {
            references=new Map();
            for(const stmt of file.statements) {
                if(tag(stmt)==="VariableDeclaration" && spell(stmt.type)==="trigger")
                    references.set(spell(stmt.name),[]);
            }
            const stack=[file];
            while(stack.length) {
                const n=stack.pop();
                if(tag(n)==="Identifier") references.get(spell(n))?.push(n);
                sdk_utils.forEachChild(n,c=>{stack.push(c);});
            }
        }
        return references.get(id) || [];
    }
    const motionTargets=new Map();
    function target(id,animated=false) {
        const targets=animated ? motionTargets : cache;
        if(targets.has(id)) return targets.get(id);
        targets.set(id,null);
        let global=false, callback=null;
        for(const n of triggerUses(id)) {
            const p=n.parent;
            if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
               spell(p.type)==="trigger" && !p.initializer && !global){global=true;continue;}
            if(tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=" &&
               !callback && native(p.right,"TriggerCreate",1) && tag(p.right.arguments[0])==="StringLiteral"){
                callback=spell(p.right.arguments[0]).slice(1,-1);
                continue;
            }
            if(tag(p)!=="CallExpression" || p.arguments[0]!==n ||
               !(native(p,"TriggerEnable",2) || native(p,"TriggerExecute",3))) return null;
        }
        const fn=defs.get(callback);
        if(!global || !fn?.body?.statements || fn.parameters.length!==2 || hiddenCalls.has(callback)) return null;
        for(const stmt of fn.body.statements){
            if(tag(stmt)==="ExpressionStatement" && stockType(stmt.expression)){
                if(!safeArguments(stmt.expression.arguments)) return null;
                targets.set(id,callback);
                return callback;
            }
            if(animated && independentMotion(stmt) &&
               ["VariableDeclaration","ExpressionStatement","IfStatement","ForStatement","WhileStatement"].includes(tag(stmt))) continue;
            if(!safeArguments([stmt])) return null;
            if(!["VariableDeclaration","ExpressionStatement","IfStatement"].includes(tag(stmt))) return null;
        }
        return null;
    }
    function sequence(list,start) {
        const dependencies=new Set();
        for(let i=start;i<list.length;i++) {
            const stmt=list[i], e=stmt.expression;
            const terminal=tag(stmt)==="ReturnStatement" && i===list.length-1 && literal(e);
            if(terminal || (tag(stmt)==="ExpressionStatement" && stockType(e) && safeArguments(e.arguments)))
                return dependencies.size ? [...dependencies] : null;
            if(tag(stmt)!=="ExpressionStatement") return null;
            if(native(e,"TriggerExecute",3)) {
                const [ref,check,wait]=e.arguments;
                if(tag(ref)!=="Identifier" || !literal(check) || !literal(wait)) return null;
                const id=spell(ref), callback=target(id,true);
                if(!callback) return null;
                dependencies.add(id);
                dependencies.add(callback);
            } else if(!independentMotion(e)) return null;
        }
        return null;
    }
    const workerExit=umsWorkerExit(file,{tag,spell,call,defs,hiddenCalls,stockType,native,triggerUses,target});
    return function proof(list,start,scalar,member,fixedCell=false){
        if(member || scalar) {
            const proof=workerExit(list,start);
            if(proof) return proof;
        }
        if(scalar || fixedCell) {
            const symbols=sequence(list,start);
            if(symbols) return symbols;
        }
        const tail=list.slice(start);
        const ret=tail.pop(), dispatch=tail.pop();
        if(tag(ret)!=="ReturnStatement" || !literal(ret.expression) ||
           tag(dispatch)!=="ExpressionStatement" || !native(dispatch.expression,"TriggerExecute",3)) return null;
        const [ref,check,wait]=dispatch.expression.arguments;
        if(tag(ref)!=="Identifier" || !literal(check) || !literal(wait)) return null;
        for(const stmt of tail){
            if(tag(stmt)!=="ExpressionStatement") return null;
            const e=stmt.expression;
            if(native(e,"TriggerEnable",2) && tag(e.arguments[0])==="Identifier" && literal(e.arguments[1])) continue;
            if(native(e,"DialogControlFadeTransparency",4) && safeArguments(e.arguments)) continue;
            return null;
        }
        const id=spell(ref), callback=target(id);
        return callback ? [id,callback] : null;
    };
}
