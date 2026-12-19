# Universal Multi Save 0.19 beta

## Package verification

- SC2EditorMCP packed and reopened the public mod (20 files), demo (33 files) and the two private KSP 3 7.1 archives (153 files each). Every entry matched its source content hash. The two bank names each appear once per player slot 1–15 in all three map manifests. Existing campaign bank declarations remain.
- Native SC2 Editor save/reopen and compilation passed for the mod. The generated Galaxy expression comparison matched 357 GUI bodies with zero differences. The demo passed native compilation against the installed 0.19 mod. KSP 3 Offline also passed native map-root compilation. The layout audit checked 29 hookups.
- Talv checked the final KSP 3 Offline MapScript.galaxy with 0 errors, 0 warnings and 485 hints, largely unused generated variables. The Battle.net variant has identical script bytes. The external KSP_MOD_VoVan dependency was not verified online.
- Both private builds use KSP3_71_E19. The adapter found 88 supported, 190 partial, 11 unsupported and 7 unstable field paths. Partial includes 148 trigger bindings, 25 controls, 5 dialogs, 7 cutscene fields, 4 timers and 1 region. Unreadable revealers and handles with explicit destruction sites are skipped. These are static counts.
- Expanded converted 189 of 194 game-time waits across 60 triggers. Three waits are in triggers with an unsupported event or blocking cinematic. Two are inside a helper function. These five retain native behavior.

## Automated checks

Run python run-tests.py in src with Python 3.10+ and Node.js. The Python fixtures and eleven Node suites reported 27 passing checks. The simulations execute selected Galaxy bodies and generated workers with substitutes for SC2 natives.

- The bank test rotates two banks for simulated slots 1, 4, 9 and 15. It corrupts the newest payload and rejects a partial write on the last player. The previous checkpoint remains selectable. The host substitutes the payload validation predicate. A separate validator test covers empty worlds, malformed counts and checksum failure.
- Twenty repeated worker restores preserve branches, loop counters and delays for two parked invocations. Old workers do not repeat rewards. The managed sequence test checks trigger conflicts, phases, local values and deterministic rolls.
- Tests cover typed arrays, points, colors, sound links, camera fields, filter flags, commands, unit targets, groups, existing pings, windows, markers and regions. The [coverage table](docs/types.md) accounts for all 43 DataTableGet types in the inspected natives. Several are intentionally skipped. Native object lifetimes and localized text persistence require gameplay tests.
- Dictionary round trips cover 500, 1000, 2000 and 4000 records for 20 passes. This measures serialization behavior, not a 4000-unit game.

## Comparison with 0.18

The copy helper was run with 1736 synthetic string keys per stage. 0.18 copied to every participant. 0.19 captures directly in the leader's inactive bank and copies to the remaining participants. This excludes capture, validation, completion markers and physical writes.

| Players | 0.18 copied keys | 0.19 copied keys | Explicit yields in copy loop |
| --- | ---: | ---: | --- |
| 1 | 1736 | 0 | 6 to 0 |
| 4 | 6944 | 5208 | 24 to 18 |

Full elapsed time can increase when existing generations require checksum verification. No gameplay speedup is claimed.

## Still required before 1.0

Check full client restart and both files on disk, repeated loading during combat, real dialog choices, cinematic skipping, interrupted waits, map-specific UI, three unrelated maps, 500–4000 live units, player replacement and four-client Battle.net synchronization. Test a damaged newest copy on a backup bank pair. Record real save and load durations in Restore Report. BankSave has no success return. Read-back checks cannot prove durable writes, atomic cross-client persistence or an increase in network capacity. The checksum excludes localized text values. Keep both backups and the original map.
