// Repeated sites can share a repair function, never a runtime generation.
// Consume only complete, contiguous, previously validated registered bodies.
function umsRepeatedWindows({text,tag,expr,call,binary,create,windows,controls,writes,scalar}) {
    const groups=new Map();
    function collect(owner,outputs,block,stable) {
        const count=writes.get(owner);
        if (!(count>1) || !outputs.length || new Set(outputs).size!==outputs.length ||
            ![owner,...outputs].every(id=>scalar.has(id) && writes.get(id)===count)) return;
        const lines=[], members=[];
        let pending="DialogLastCreated", first=0, target=owner;
        for (const stmt of block) {
            const node=expr(stmt);
            if (!node) return;
            if (binary(node)==="=") {
                if (!pending || text(node.left)!==target || call(node.right)!==pending ||
                    node.right.arguments.length) return;
                lines.push(text(node)+";");
                if (target!==owner) members.push([target,lines.slice(first).join("\n")]);
                pending="";
                continue;
            }
            const method=call(node);
            if (!method || umsUIArities.get(method)!==node.arguments.length) return;
            if (lines.length===0) {
                if (method!=="DialogCreate" || !node.arguments.every(stable)) return;
            } else {
                if (pending) return;
                const [id,...args]=node.arguments;
                if (!args.every(stable)) return;
                if (create.has(method)) {
                    if (text(id)!==owner || members.length>=outputs.length) return;
                    target=outputs[members.length];
                    first=lines.length;
                    pending="DialogControlLastCreated";
                } else if (windows.has(method)) {
                    if (text(id)!==owner) return;
                } else if (!controls.has(method) || !outputs.slice(0,members.length).includes(text(id))) return;
            }
            // Never project a player roster that can differ in a new game.
            const stack=[node];
            while (stack.length) {
                const child=stack.pop();
                if (tag(child)==="CallExpression" && child!==node &&
                    !["Color","ColorWithAlpha","StringExternal","StringToText","PlayerGroupAll"].includes(call(child))) return;
                sdk_utils.forEachChild(child,c=>{stack.push(c);});
            }
            lines.push(text(node)+";");
        }
        if (pending || members.length!==outputs.length) return;
        if (!groups.has(owner)) groups.set(owner,new Map());
        groups.get(owner).set(block[0].pos,JSON.stringify([lines.join("\n"),members]));
    }
    function result() {
        const accepted=[];
        for (const [owner,sites] of groups) {
            const values=new Set(sites.values());
            if (sites.size===writes.get(owner) && values.size===1)
                accepted.push([owner,sites.size,...JSON.parse(values.values().next().value)]);
        }
        return accepted;
    }
    return {collect,result};
}
