//! Resolve one concrete owner expression against the declaration that owns
//! the bank key. A variable index must be bounded by a child loop.
type Dimension = (String, String);

pub(crate) fn parse(path: &str) -> Option<(String, Vec<&str>)> {
    let mut shape = String::new();
    let mut axes = Vec::new();
    let mut rest = path;
    while let Some((head, tail)) = rest.split_once('[') {
        let (axis, after) = tail.split_once(']')?;
        if head.contains(']') || axis.is_empty() || axis.contains('[') {
            return None;
        }
        shape.push_str(head);
        shape.push_str("[]");
        axes.push(axis);
        rest = after;
    }
    if rest.contains(']') {
        return None;
    }
    shape.push_str(rest);
    Some((shape, axes))
}

fn number(s: &str) -> Option<usize> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

pub fn resolve<'a>(
    expr: &'a str,
    declaration: &str,
    parent: &[Dimension],
    child: &[Dimension],
) -> Option<Vec<&'a str>> {
    let (shape, axes) = parse(expr)?;
    let (owner, slots) = parse(declaration)?;
    if shape != owner || axes.len() != parent.len() || slots.len() != parent.len() {
        return None;
    }
    for (axis, (_, size)) in axes.iter().zip(parent) {
        let size = number(size)?;
        if let Some(constant) = number(axis) {
            if constant >= size {
                return None;
            }
        } else {
            let mut matching = child.iter().filter(|(index, _)| index == axis);
            let (_, extent) = matching.next()?;
            if matching.next().is_some() || number(extent)? > size {
                return None;
            }
        }
    }
    Some(axes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permuted_axes_and_constants() {
        let dims = [("i0".into(), "3".into()), ("i1".into(), "5".into())];
        let child = [("i0".into(), "5".into()), ("i1".into(), "3".into())];
        let check =
            |expr: &str| resolve(expr, "gv_menu[i0].items[i1]", &dims, &child).map(|a| a.join(","));
        assert_eq!(check("gv_menu[i1].items[i0]").as_deref(), Some("i1,i0"));
        assert_eq!(check("gv_menu[2].items[i0]").as_deref(), Some("2,i0"));
        for malformed in [
            "gv_menu[i0].items[i1]",
            "gv_menu[3].items[i0]",
            "gv_menu[1].other[i1]",
            "gv_menu[-1].items[0]",
            "gv_menu[f()].items[1]",
            "gv_menu[1].items[2",
        ] {
            assert!(check(malformed).is_none());
        }
    }
}
