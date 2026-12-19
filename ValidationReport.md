# Validation for 0.18

## Build and static checks

- SC2EditorMCP exported the mod, demo and separate local KSP 3 test archives. Campaign assets are excluded from the public repository.
- Native SC2 Editor save, reopen and compilation passed for the mod. The source comparison matched all 342 GUI bodies. The layout audit checked 29 hookups.
- The native editor opened the final KSP 3 Offline archive and compiled the GUI map root successfully. Its generated Galaxy includes 60 wait workers and their calls. A regression test checks that converted cinematic actions retain their If/Else branch. Both repacked archives reopened in SC2EditorMCP and all 153 files in each matched their input hashes. The Battle.net variant was not compiled independently.
- The KSP 3 offline script passed Talv with zero errors and zero warnings. Talv still reports 485 hints, largely unused generated variables. The Battle.net variant has identical MapScript.galaxy bytes and requires the external KSP dependency.
- The two test maps use a new map ID to isolate their checkpoint list. Old banks are not migrated or erased.
- The binder converted 189 game-time waits across 60 triggers. It left three waits in triggers with a timer event or blocking cinematic and two waits in a helper function native. Five recognized campaign playback calls now use a map-owned overlay without campaign telemetry.

## Reproducible tests

Run python test-bind.py and each test-*.mjs with Node from the src folder.

- The wait test executes generated workers with simulated game time. Two simultaneous instances checkpoint with 13 and 18 seconds left. Their saved branch and loop state survive five loads, including player remapping. Obsolete sleepers produce no rewards.
- The bank test round-trips 806 synthetic objects and checks records 723 and 726, old keys, truncation and incomplete copies. The compact record stores identity, combat and queue counts beside the unit. This reduces key usage. A read-only packing check on two 806-object campaign sections reduced key counts from 3873 to 1736 and from 3869 to 1732. A third section lacked required records and was rejected. No fixed bank capacity is assumed.
- Other tests cover UI binding and source preservation, menu indexing, empty-world checks, object identity, films, timer rearming, scenario sequencing and dictionary round trips up to 4000 records.

## Gameplay checks still required

The errors seen on the original campaign were not reproduced in a live game client. Game-time drift, simultaneous trigger stops, trigger event order, custom UI, cinematic skipping, physical bank persistence, load times and four-player Battle.net play remain unverified. Read-back checks precede BankSave. They cannot guarantee that a client wrote its local file successfully. Keep a backup of your bank.
