# Universal Multi Save 0.39

## Offline game tests

StarCraft II 5.0.17.98745 ran instrumented copies of local maps with isolated
banks. The probe requested a scripted save at mission second 8, waited five
game seconds, loaded slot 1 and sampled the mission clock three seconds later.

| Map | Files | Keys | Objects | Saved / restored / later | Whole probe |
| --- | ---: | ---: | ---: | --- | ---: |
| Star Party | 3 | 24,952 | 0 | 8 / 8 / 11 | 96.26 s |
| Warships | 4 | 31,638 | 168 | 8 / 8 / 11 | 105.33 s |

Times include startup and loading the map. The tests cover the opening only.
The Warships probe ran before the final compiler changes for intro images
and empty sound links. Its UI log included a duplicate loading layout and
a portrait missing a 2D asset. The initial Star Party load logged six stale
image handle errors and an empty sound ID. The repeat run produced no new
ScriptError log. The probe checks the stage, clock, and error field.
It does not compare the complete mission state. No Battle.net test was run.

## Storage

Rebuild from the original project to preload both roots and their seven
optional continuation files per player. The snapshot uses a maximum of
eight files per generation. Copy them together. The main file holds the
commit record. Additional files are included in the snapshot checksum.
Run `python tools/check_parts.py path/to/root.SC2Bank --stage 1` for a
structural check of the manifest, duplicate keys and temporary sections.
The game verifies the checksum on load. The progress display can repeat
5–9% when verifying multiple parts.

## Other checks

The native editor saved, reopened and compiled the mod. Comparison of 398
generated bodies found zero differences. The local regression suite logged
148 PASS lines. The Windows wizard passed its smoke test. The tests do not
guarantee that every custom callback can be resumed. The compiler report
lists unsafe paths. The original source maps and banks remain separate.
