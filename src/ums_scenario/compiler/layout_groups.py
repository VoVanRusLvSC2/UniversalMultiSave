"""Join scalar layout consumers with typed host and writer proofs."""
from collections import Counter, defaultdict

from ..presentation import binding_key


def candidates(widgets, graph, displaced, includes):
    sites = widgets["widgetOwners"]
    counts = Counter(name for name, kind, _ in sites if kind=="Control")
    origins = {sites[i][0]: offset for i, _, _, offset in widgets["rawControls"]}
    hosts = dict(widgets.get("placementHosts", ()))
    families = defaultdict(list)

    def single(field):
        return ("[" not in field and field in graph.edges and field in origins
                and counts[field]==1 and field not in displaced and field not in graph.anchors
                and field.split(".")[0] not in includes)

    for item, parents in hosts.items():
        if len(parents)!=1 or not single(item):
            continue
        host = parents[0]
        if (single(host) and host not in hosts and graph.edges[host]==graph.edges[item]
                and origins[item]<origins[host]):
            families[host].append(item)
    runs = dict(widgets.get("layoutRuns", ()))
    return {host:tuple(sorted(items, key=origins.get)) for host, items in sorted(families.items(),key=lambda pair:origins[pair[0]])
            if runs.get(host)==sorted(items,key=origins.get)
            and len({origins[i] for i in items})==len(items)}


def bind(groups, graph, report):
    for host, items in groups.items():
        if host not in graph.profiles or any(item not in graph.profiles for item in items):
            raise ValueError("Incomplete scalar sibling group "+host)
        graph.layout_groups[host] = items
        graph.scalar_hosts.update(dict.fromkeys(items,host))
        report.append(f"LayoutGroup50\tControl\t{host}\t{','.join(items)}")


def ordered(rows, graph):
    by_name = {row[0]:row for row in rows}
    positions = {row[0]:i for i,row in enumerate(rows)}
    result = list(rows)
    windows = defaultdict(list)
    for host, items in graph.layout_groups.items():
        windows[graph.edges[host].expression].extend((*items,host))
    # Keep unrelated rows and earlier parent passes in place.
    for members in windows.values():
        for pos, name in zip(sorted(positions[m] for m in members),members):
            result[pos] = by_name[name]
    return result


def emit_checks(output, item, host, conflicts):
    key = binding_key(item,"Control")
    target = binding_key(host,"Control")
    value = "@global@"+host if host in conflicts else host
    output.checks.append(f'        if (!UMSF49_CheckSibling("{key}","{target}",0,true,true)) {{ return false; }}')
    output.stock_checks.append(f'    if (!UMSF49_CheckSibling(k,"{target}",{value},false,true)) {{ return false; }}')
