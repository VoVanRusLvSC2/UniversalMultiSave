// Intraprocedural control flow. Endpoints are AST IDs. -1 is function exit.
function umsFlow(file) {
    const kind = n=>sdk_utils.getKindName(n.kind);
    const entries = [], edges = [];
    function edge(n,to,label) {
        edges.push([n.umsId,to,label]);
        return n.umsId;
    }
    function condition(n,yes,no) {
        if (kind(n)==='ParenthesizedExpression') return condition(n.expression,yes,no);
        if (kind(n)==='BinaryExpression') {
            const op = sdk_scanner.tokenToString(n.operatorToken.kind);
            if (op==='&&') return condition(n.left,condition(n.right,yes,no),no);
            if (op==='||') return condition(n.left,yes,condition(n.right,yes,no));
        }
        edge(n,yes,'true');
        return edge(n,no,'false');
    }
    function build(n,next,brk,cont) {
        if (!n) return next;
        switch (kind(n)) {
            case 'Block':
                for (let i=n.statements.length-1;i>=0;i--)
                    next = build(n.statements[i],next,brk,cont);
                return next;
            case 'IfStatement':
                return condition(n.expression,build(n.thenStatement,next,brk,cont),
                    build(n.elseStatement,next,brk,cont));
            case 'DoStatement':
            case 'WhileStatement':
            case 'ForStatement': {
                const head = n.umsId;
                const step = n.incrementor ? edge(n.incrementor,head,'step') : head;
                const body = build(n.statement,step,next,step);
                const test = n.condition || n.expression;
                edge(n,test ? condition(test,body,next) : body,'loop');
                if (kind(n)==='DoStatement') return body;
                return n.initializer ? edge(n.initializer,head,'init') : head;
            }
            case 'BreakStatement': return edge(n,brk,'break');
            case 'ContinueStatement': return edge(n,cont,'continue');
            case 'ReturnStatement': return edge(n,-1,'return');
            default: return edge(n,next,'next');
        }
    }
    for (const n of file.statements) {
        if (kind(n)==='FunctionDeclaration' && n.body)
            entries.push([n.umsId,build(n.body,-1,-1,-1)]);
    }
    return {entries, edges};
}
