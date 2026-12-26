"""Find unambiguous inherited XML opacity on a fixed standard hookup."""
from collections import defaultdict
from pathlib import PurePosixPath
import xml.etree.ElementTree as ET


def documents(roots, read_member):
    """Treat unreadable or ambiguous descriptor sets as unknown."""
    result = []
    for root in roots:
        index = read_member(root, r"Base.SC2Data\UI\Layout\DescIndex.SC2Layout")
        if not index:
            continue
        for include in ET.fromstring(index):
            path = PurePosixPath(include.get("path", "").replace("\\", "/"))
            if (include.tag!="Include" or path.is_absolute() or ".." in path.parts
                    or ":" in str(path) or path.suffix.lower()!=".sc2layout" or len(result)>=256):
                return []
            content = read_member(root, "Base.SC2Data\\"+str(path).replace("/", "\\"))
            if not content:
                return []
            desc = ET.fromstring(content)
            if desc.tag!="Desc" or any(child.tag=="Include" for child in desc):
                return []
            result.append((path.stem,desc))
    return result


def transparent_routes(layouts, docs):
    """Only explicit zero opacity is independent of the XML alpha scale."""
    definitions = defaultdict(list)
    paths = defaultdict(list)
    references = set()
    for name, doc in docs:
        for node in doc.iter():
            if node.tag!="Frame":
                references.update(node.attrib.values())
        for frame in doc.findall("Frame"):
            key = frame.get("name", "")
            if frame.get("file")=="GameUI" and key.startswith("GameUI/"):
                for child in frame.findall("Frame"):
                    paths[key[7:]+"/"+child.get("name","")].append(child)
                paths[key[7:]].append(frame)
            elif not frame.get("file"):
                definitions[name+"/"+key].append(frame)
    result = {}
    for field, hooks in layouts.items():
        if len(hooks)!=1:
            continue
        axes, kind, literal = next(iter(hooks))
        if axes or kind not in {"c_triggerControlTypePanel","c_triggerControlTypeImage"}:
            continue
        path = literal.strip('"')
        if len(paths[path])!=1 or any(path.rsplit("/",1)[-1] in v for v in references):
            continue
        frame = paths[path][0]
        seen = set()
        alpha = None
        while frame not in seen:
            seen.add(frame)
            if any(child.tag not in {"Anchor","RenderType","BlurAmount","Alpha","Texture",
                                      "TextureType","Tiled","Width","Height"} for child in frame):
                break
            values = frame.findall("Alpha")
            if len(values)>1:
                break
            if values and alpha is None:
                alpha = values[0].get("val","")
            base = frame.get("template")
            if not base:
                if alpha=="0":
                    result[field] = literal
                break
            if len(definitions[base])!=1:
                break
            frame = definitions[base][0]
    return result


def passive_routes(layouts, docs, sources):
    """Prove script isolation and resolve only static XML frame subtrees."""
    import json
    from ..frontend.recovery_ast import _query, _parser_input
    paths = defaultdict(list)
    for name, doc in docs:
        for node in doc.findall("Frame"):
            key = node.get("name", "")
            if node.get("file")=="GameUI" and key.startswith("GameUI/"):
                for child in node.findall("Frame"):
                    paths[key[7:]+"/"+child.get("name","")].append(child)
            elif not node.get("file"):
                paths[name+"/"+key].append(node)

    def fixed(node, ancestors):
        if node in ancestors or len(ancestors)>16:
            return False
        chain = ancestors | {node}
        base = node.get("template")
        if base and (len(paths[base])!=1 or not fixed(paths[base][0],chain)):
            return False
        for child in node:
            if child.tag=="Frame":
                if not fixed(child,chain):
                    return False
            elif child.tag not in {"Anchor","RenderType","BlurAmount","Alpha","Texture",
                                   "TextureType","Tiled","Width","Height","MinVisibleAspectRatio",
                                   "MaxVisibleAspectRatio"} or len(child):
                return False
        return True

    # A sibling animation or binding can target the hooked frame by name
    # without appearing in its own XML subtree.
    references = {v.casefold() for _,doc in docs for n in doc.iter()
                  for k,v in n.attrib.items() if not (n.tag=="Frame" and k=="name")}
    requests = {}
    for field,hooks in layouts.items():
        if field.count(".")!=1 or len(hooks)!=1:
            continue
        axes,kind,literal=next(iter(hooks))
        if axes or kind not in {"c_triggerControlTypeImage","c_triggerControlTypePanel"}:
            continue
        path=literal.strip('"')
        leaf=path.rsplit("/",1)[-1].casefold()
        if not leaf or any(leaf in value for value in references):
            continue
        if len(paths[path])==1 and fixed(paths[path][0],set()):
            requests[field]=(kind,literal)
    if not requests:
        return {}
    source = _parser_input("\n".join(sources))
    found = json.loads(_query("umsPassiveLayouts",source,json.dumps(list(requests.items()))))
    return {key:requests[key] for key in found}
