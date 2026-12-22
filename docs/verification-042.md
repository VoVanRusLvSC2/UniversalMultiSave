# Universal Multi Save 0.42 verification

## Cross-session offline tests

We launched separate StarCraft II 98745 processes with private instrumented map copies. The load-only driver kept the original map identifier and version. It used the stage API before writing any new checkpoint. The QA markers and driver differ between runs. This tests bank lookup, restoration and continuation independently of manual menu navigation.

| Map | Before load | Immediately after | Five game seconds later |
| --- | --- | --- | --- |
| Boss, slot 1 after three saves | 21 s, phase 18, 7392 minerals | 12 s, phase 1, 0 minerals | 17 s, phase 1 |
| Mining station, old slot 1 | 16 s, 7392 minerals | 10 s, 125 minerals | 15 s, 140 minerals |
| Same bank, repeat | 26 s, 7393 minerals | 10 s, 125 minerals | 15 s, 140 minerals |
| Same bank, repeat | 31 s, 7394 minerals | 10 s, 125 minerals | 15 s, 160 minerals |

The station bank had previously failed with a missing wait unit. In the repeated vision probe all three command centers returned to their saved owners, one each for slots 1, 2 and 3. Player 1 could see its base with fog and mask enabled. This checks game state at those points. It does not certify every minimap pixel or the final outcome of the mission. In an earlier mixed run two additional checkpoints appeared during the test and the third request remained on slot 2. That run was excluded. Avoid simultaneous test inputs. Recheck with `python tools/check_session.py old.SC2Bank restarted.SC2Bank` using probe evidence files.

## Boss

The three-stage offline probe restored mission time from 18 to 12, 63 to 57 and 148 to 142 seconds. Each time the clock advanced another five seconds. The probe checked the phase and minerals against the saved observations and the bank parts. Saves took 6.89–7.07 seconds, restores 10.04–10.22 seconds on the test PC. Results vary by map and machine.

The source map contains an empty branch for panel-relative positioning. All five hero category buttons get the same initial coordinates. A private repaired copy placed them at five distinct offsets (7, 61, 115, 169, 223) and retained those coordinates at first restore. UMS does not rewrite this author logic on other maps. The diagnostic visibility getter itself produced property errors, so this measurement proves placement only. A later save in this test exposed stale unit references across a counted loop. The compiler now discards the old value only for a proven overwrite. Conditional writes and unknown array indices remain conservative.

## Additional Boss regressions

A subsequent test encountered an active achievement button callback. The compiler now handles the once-created eventless asynchronous trigger pattern through Recovery registrations. A forced blink test verified three more rollbacks at 12.5, 41.5 and 59 seconds. Slots 1 and 3 contained the actual callback frame with 0.5 seconds remaining, player 1, counter 1 and bound 13. In a fresh process, loading the first of those slots restored 18 s to 12.5 s, the phase from 18 to 1 and minerals from 7392 to 0. TriggerActiveCount for that callback went from zero to one, remained one after five seconds, and returned to zero at 42.5 s. This test also exposed an uninitialized player loop after resumption in a different handler. The next build lowers supported suspended player loops to a copied group and explicit cursor.

The final build repeated all three forced-blink scenario rollbacks successfully at 12.5, 41.5 and 59 seconds. All three kept five distinct category button positions. A final separate SC2 launch repeated the first-slot rollback from 18 to 12.5 seconds and observed exactly one active blink handler, then zero at 42.5 seconds. The player loop errors no longer appeared in the SC2 script log. The startup CustomUIBuffs dialog warning remained.

## Build and compiler

- Native editor comparison matched all 401 library function bodies. The offline regression runner logged 167 PASS lines and completed successfully, including 512 simultaneous frames, stale callbacks, clock rollback, multipart writes and ownership tests.
- The portable wizard produced a packed sibling SC2Map from a Cyrillic file name, preserving the original file hash. The mod and packed map contained 93 matching UI keys for all 12 locales. Technical reports and some messages remain English.
- The Recovery language core parsed Boss and the station with 1818 and 204 source function definitions respectively. The comparison found no missing definitions or syntax diagnostics in those outputs. The independent audit reports 10455 and 656 calls requiring review respectively, including transformed waits and event access. A repeat on the privately corrected Boss input and final wizard output counted 249817 and 611959 AST nodes, zero missing definitions and 11023 call sites for review. These counts measure differences in direct call placement or signature. They cannot establish semantic equivalence.
- The compiler uses the MIT-licensed Plaxtony language core from Galaxy Trigger Recovery. It uses Recovery syntax nodes for functions, calls and trigger registrations. Extended syntax may require the conservative fragment path. Check RecoveryPartial and the audit diagnostics. Unsupported live references may still prevent a safe snapshot.
- The tests span development builds leading to 0.42. Earlier results for seven maps are in [0.41 verification](verification-041.md). The full eight-map campaign matrix and Battle.net co-op have not been retested. The game logs also include a zero dialog in Boss and an EventUnit warning at station initialization. Their origin has not been isolated.
