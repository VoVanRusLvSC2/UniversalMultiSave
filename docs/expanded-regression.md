# Rebuilding a local Expanded suite

Build the Windows CLI with `cargo build --locked --release -p ums-map --bin ums-map`.
Use Python 3.11 or later. Run from a checkout containing the matching
`src/packer`, `src/UniversalMultiSave.SC2Mod` and `src/ums_scenario`.

```powershell
python tools/regress_expanded.py L:\UMS20\suite.tsv L:\UMS20\trial --ids 97 67 264 --jobs 3
```

Omit `--ids` to run every row, including exploratory cases. Use a fresh
destination. The runner snapshots the binary, runtime and compiler assets
before starting any builds. An explicit `--cli` selects a different binary.
The compiler data always comes from the current checkout. Compare the
hashes in `inputs.json` before combining results from separate runs.

To check that fixes from an intermediate run still hold, compare two
existing directories without rebuilding. The following command checks
the current run against the previous one. It verifies source and report
hashes for both runs and rejects regressions even if the total improved.

```powershell
python tools/regress_expanded.py L:\UMS20\suite.tsv L:\UMS20\current --compare-to L:\UMS20\previous --ids 97 67 264
```

## Input table

Supply a UTF-8 TSV with one row per archive. Paths are relative to the table
unless absolute. Keep private maps, reports and machine paths outside Git.

| Column | Contents |
| --- | --- |
| ID | Distinct numeric case ID used in the regression project name |
| Map | Display name |
| Group | Corpus or exploratory group |
| Source | Local source SC2Map |
| SHA256 | Lowercase SHA-256 of the source archive |
| Reference | Approved baseline report.tsv, empty for an exploratory build |
| ReportSHA256 | Lowercase SHA-256 of that baseline, empty without a reference |

## Reading a run

Each case gets a separate source copy and working directory. The runner
checks the archive hash, builds Expanded, verifies startup in the packed
archive, then compares reports by field type and declaration path. The
native comparison rejects duplicate verdicts. A missing field, a new
Partial, a downgrade, an invalid verdict or any failed command fails the
case. Exploratory cases have no regression baseline. They must be reported
separately from the fixed corpus.

The process exits with a nonzero status on failures. Inspect `summary.tsv`,
each `case.json`, and the corresponding build, startup and comparison logs.
Only report a suite total after confirming the expected case IDs and a
Verified result for each case. A case that failed before producing a report
has unknown coverage. An absent count must never be treated as zero.

Verified covers packaging and static checks. A gameplay run needs its own
evidence. The staged probe in `tools/staged_probe.py` prepares a disposable
test map. The Windows driver in `tools/game_probe.py` requires a fresh probe
bank. Compare recorded samples with `tools/staged_probe.py` and retain the
evidence, including any divergence in resources, timers, units or callbacks.
