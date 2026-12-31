//! Keep production function bodies intact. Only signatures and typed local
//! declarations need translating for the QuickJS simulation.
pub fn append(script: &mut String, source: &str, names: &[&str]) {
    let source = source.replace("\r\n", "\n");
    for name in names {
        let start = source
            .lines()
            .find(|line| {
                !line.starts_with(' ') && line.contains(&format!(" {name}(")) && line.ends_with('{')
            })
            .unwrap();
        let args = start.split_once('(').unwrap().1.split_once(')').unwrap().0;
        let params = args
            .split(',')
            .filter(|a| !a.trim().is_empty())
            .map(|arg| arg.split_whitespace().last().unwrap())
            .collect::<Vec<_>>()
            .join(",");
        let mut body = source
            .split_once(start)
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0
            .to_owned();
        for ty in [
            "string",
            "bool",
            "fixed",
            "int",
            "unit",
            "playergroup",
            "point",
            "sound",
            "actor",
            "trigger",
        ] {
            body = body.replace(&format!("    {ty} "), "    let ");
        }
        script.push_str(&format!("function {name}({params}) {{{body}\n}}\n"));
    }
}
