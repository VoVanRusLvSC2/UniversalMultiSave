# Validation for 0.17

- SC2EditorMCP exported the packed mod, demo and two local campaign test copies.
- The native editor saved, reopened and compiled the library. Source comparison matched 341 GUI function bodies. The layout audit checked 29 hookups.
- Native map compilation passed for the offline KSP 3 test copy. Talv reported 0 errors, 0 warnings and 19 hints. The Battle.net variant has identical MapScript.galaxy bytes. Its external campaign dependency was unavailable to Talv.
- The verified second export produced 148 trigger bindings, 90 value paths, 5 dialog paths, 25 control paths and 3 tracked campaign calls. Counts describe declarations including arrays, not individual runtime objects.
- Python checks cover source preservation, installation, reference types and array handling. Node simulations cover empty worlds and corrupt counts, five consecutive film restores, seeking and pausing, object and menu state, sequences and dictionary round trips up to 4000 records.

Run python test-bind.py and each test-*.mjs with Node from the src folder.

No live multiplayer, Battle.net persistence, cinematic synchronization or in-game timing claims are made. The original incomplete snapshot was not reproduced in a game client. Empty cinematic worlds now have an explicit validity marker. Other validation failures identify the rejected category and keep the previous checkpoint.
