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
