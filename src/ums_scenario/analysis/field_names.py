"""Name and credential checks for exported globals."""
import re
from ..source import read

def library_credential(path, kind):
    """Library credentials belong to the live installation, never a portable checkpoint."""
    if kind != "string" or not re.match(r"^lib\w+_gv_", path, re.I):
        return False
    name = re.sub(r"\[[^\]]*\]|_", "", path.rsplit(".", 1)[-1]).casefold()
    return name.endswith(("password", "passphrase", "privatekey", "clientsecret",
                          "accesstoken", "authtoken", "apikey"))


def named_variables(source, root):
    """Distinguish a real multiword GUI label from a random 16-letter symbol."""
    ids = {node.get("Id") for node in root.findall("Element[@Type='Variable']")}
    labels = {}
    for path in source.glob("*.SC2Data/LocalizedData/TriggerStrings.txt"):
        for line in read(path).splitlines():
            match = re.fullmatch(
                r"Variable/Name/([0-9A-Fa-f]{8})=([A-Za-z]+(?: +[A-Za-z]+)+)", line
            )
            if match and match[1] in ids:
                key = match[2].replace(" ", "").lower()
                if len(key) == 16:
                    labels.setdefault(key, set()).add(match[1])
    return {name for name, ids in labels.items() if len(ids) == 1}
