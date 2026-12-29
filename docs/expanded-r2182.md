# Expanded compiler check at b0e6dcc

R2182 rebuilt 12 original maps in 889.06 seconds with three workers. The frozen source tree matched 1,161 versioned inputs. Each game archive and its own report matched the corresponding SHA-256 from [R2154](expanded-r2154.md). The batch also validated the packed Galaxy and compared the reported bindings with the previous inventory.

## Verified artifacts

| Map | Supported | Partial | ExternalSkipped | LibraryWait | Archive and report |
| --- | ---: | ---: | ---: | ---: | --- |
| Star Party | 1322 | 65 | 0 | 0 | Identical |
| Ultimate Boss Battles | 1366 | 57 | 0 | 0 | Identical |
| Roleplaying | 1640 | 5 | 0 | 0 | Identical |
| Mercs Episode 3 | 863 | 26 | 0 | 0 | Identical |
| Zombie Fallen | 732 | 18 | 0 | 0 | Identical |
| Unitazophobia | 649 | 28 | 1 | 0 | Identical |
| KSP 3 | 291 | 20 | 0 | 0 | Identical |
| Ice Baneling Escape 2 | 554 | 21 | 2 | 7 | Identical |
| Zombie World | 303 | 0 | 0 | 0 | Identical |
| Mining Station | 145 | 0 | 0 | 0 | Identical |
| StarCraft Fortress | 182 | 0 | 0 | 0 | Identical |
| Probes vs Zealot 2 | 944 | 22 | 0 | 0 | Identical |
| **Total** | **8,991** | **262** | **3** | **7** | **12 pairs** |

Blocked, Unsupported and Unstable each have zero rows. The three skipped external entries and the seven library waits are tracked separately. A zero Partial count on a map says nothing about an unobserved engine effect.

## Remaining inventory

| Type | Partial |
| --- | ---: |
| Control | 99 |
| Dialog | 79 |
| sound | 22 |
| trigger | 17 |
| actor | 14 |
| bank | 8 |
| Cutscene | 7 |
| doodad | 6 |
| revealer | 4 |
| Ping | 2 |
| region | 2 |
| timer | 1 |
| string | 1 |

The two largest UI types account for 178 fields. Of these, 39 windows and 36 controls still depend on a surviving object. A further 29 fields have a registered instance without complete recreation evidence. These families require owner and event checks before extending the set of supported fields.

## Scope of the migration

The full batch includes startup slot planning, staged ownership, scalar and indexed factories, and normalization of the Recovery dialog projection. The subsequent changes to alias validation, shared retirement and shared constructors have separate checks in the [migration log](pre-1.0-coverage.md). Keep these test populations separate when comparing revisions.

The batch uses the source compiler with the Rust extension. It does not test a new Windows installer, native editor compilation, saved banks during gameplay or multiplayer synchronization. Private maps and checkpoints are excluded.

## Follow-up at f9914a5

Only Unitazophobia contains SharedUI entries in these 12 reports. R2195 rebuilt this map separately with the newer shared UI code. The frozen tree matched 1,167 versioned inputs. The archive and report were identical to R2182. The report includes 72 shared constructors, 66 owner checks, six retirement groups, two inferred overlays and one edit box. The run took 247.79 seconds including packed validation.

R2196 ran the normally ignored Rust CLI integration test explicitly. It checked the basic prepare and remove cycle on synthetic GUI and script-only projects, including bank declarations and original source components. It did not load a saved game.

R2197 checked all 12 existing R2182 archives with the newer verifier in 66.97 seconds. No fields were missing or added, and there were no lost UI bindings relative to R2154. The other 11 maps still need a full build at the release revision.
