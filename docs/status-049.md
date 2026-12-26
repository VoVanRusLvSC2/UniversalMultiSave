# UMS 0.49 offline verification

[Download the Windows test build](https://github.com/VoVanRusLvSC2/UniversalMultiSave/releases/tag/v0.49) · [Verification method](verification-049.md) · [Russian translation](status-049-ru.md)

The twelve packed maps contain 9,233 tracked fields. The compiler reports 8,727 supported, 506 partially supported, zero blocked and zero unsupported. These counts describe field coverage. They do not measure the probability of a successful load.

| Map | Partial at project checkpoint | Partial in 0.49 |
|---|---:|---:|
| Star Party |258|119|
| Ultimate Boss Battles |239|98|
| Unitazophobia |181|64|
| Probes vs Zealot 2 |132|54|
| Zombie Fallen |99|46|
| Roleplaying |88|19|
| Mercs |58|36|
| KSP 3 |55|40|
| Ice Baneling Escape 2 |26|24|
| Zombie World |3|3|
| Mining Station Rescue |2|2|
| StarCraft Fortress |1|1|
| Total |1142|506|

## Three additional external library exclusions

- Ice Baneling Escape 2 can destroy its difficulty dialog. Restoring a saved handle alone cannot recreate it.
- The countdown label can lose its parent window. Its binding depends on which window owns it at the checkpoint.
- Unitazophobia uses a mixed debug record. Some layout members have verified bindings. The library still owns other members, including permissions.

These three records are outside the 9,233 fields. Together with the 506 partial fields they form 509 open coverage items.

## Runtime limits

Seven maps contain 132 camera bounds calls. Before the first observed change, the fallback can approximate the original bounds with the full map. Star Party also references missing region 14 in its original `gt_TEMPInit_Func` handler.

Native compilation of all twelve maps, full playthroughs and Battle.net have not been verified for this release. Private maps and checkpoints are excluded from the download.
