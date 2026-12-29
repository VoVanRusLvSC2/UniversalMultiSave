# Pre-1.0 coverage check

## Registration and UI transfer

R2903 at 549468f6 rebuilt and verified the twelve packed maps. Against R2846, Unitazophobia went from 28 to 27 partial fields. Eleven maps retained their counts. The two manifests have identical field identities and multiplicities, with 8,992 supported and 261 partial fields, no blocked or unsupported rows and three external skips. Archive and report hashes were verified. This is a package check, not an in-game result.

R2908 passed 406 host suites. R2911 passed 547 Rust tests with two ignored integration tests. The native conversion reader matched every coverage and risk row from all twelve R2903 reports. These checks cover different revisions. Subsequent panel work still needs a fresh package comparison.

## Rust migration checks

The reference set contains 8,991 supported fields and 262 partial fields.
These checks measure compiler equivalence. They do not promote fields or
establish that a mission resumes after a checkpoint.

| Run | Scope | Result |
| --- | --- | --- |
| R2059–R2061 | [Preview 3](preview-3.md) at 3c28bfb | Startup and reversible installation on Mining Station passed. All 12 archives and all 12 reports matched Preview 2. |
| R1860 | Standalone Rust CLI, basic mode, prepare and remove | 12 maps, 2,047 original components matched |
| R1862 | Packaged expanded compiler, three workers | 12 maps in 290.38 s |
| R1863 | Source expanded compiler, three workers | 12 maps in 268.49 s |
| R1864 | Packaged expanded compiler with the Rust declaration index | 12 maps in 266.17 s |
| R1866 | Source positions and widget ownership | 54 Rust tests and 17 integration scripts passed |
| R1868 | Cross-chunk call and binding validation | 57 Rust tests and 19 integration scripts passed |
| R1869 | Packaged expanded compiler, cold cache | All 12 archives and reports matched R1847 in 1,492.82 s |
| R1870 | Rust QuickJS host against the previous Python binding | 204,003 direct call records matched across 12 original scripts |
| R1871 | VM limits, stack retry and parallel host access | 60 Rust tests, Clippy and 256 queries across four threads passed |
| R1872 | First packaged Rust QuickJS host | 11 maps passed. Star Party hit the worker stack limit |
| R1875–R1877 | Field expansion and handle evidence on original scripts | 9,478 field rows matched. GUI and root script projections matched 1,587 and 1,596 hints respectively |
| R1880 | Stack exhaustion and fallback | A deep query completed via an isolated worker with a larger stack |
| R1881 | Packaged expanded compiler at `6963ecc` | All 12 archives and reports matched R1847, including Star Party. Mining Station passed startup, prepare and clean export |
| R1882 | Editor tree traversal | 3,403 nodes matched across the 11 inputs with Triggers |
| R1883 | Fragment and UI lifetime analysis | 33 integration scripts passed |
| R1885 | Type reports and widget lifetime decisions | All 1,624 report lines and widget decisions matched across 12 root scripts |
| R1886 | UMS12 ordered frame layout | 288 cases matched the original signature algorithm including prior unit spills and cursor variants |
| R1889 | Project reference discovery and Galaxy templates | 104 bank entries and 145 placed doodad references matched the previous implementation across 12 maps |
| R1890 | External library selection and global references | 12 original scripts matched. 88 Rust tests and four targeted integration scripts passed |
| R1891 | Packaged expanded compiler | All 12 maps built. KSP 3 changed external library order in the report |
| R1894 | Frame transfer comparison | 36 field types, 64 clock and join configurations, plus a 20-worker layout matched |
| R1895–R1898 | Syntax, live references and ordered GUI traversal | 8,972 bodies, 2,187 candidate functions and 3,403 GUI nodes matched after fixing hex literal handling and initialization order |
| R1899 | Packaged expanded compiler at `77493ec` | 12 maps in 890.51 s. 8,991 supported, 262 partial and 3 external skips. Differences described below |
| R1901 | Native storage allocation | 15 integration scripts passed, including a 512-site shared-slot test using real wait statements |
| R1902–R1903 | Continuation lowering | 15 integration scripts passed. Of 2,187 candidate functions, both implementations lowered the same 1,710 in isolation with matching branches and site metadata |
| R1904–R1905 | Event capture and fresh entry | 114 Rust tests, Clippy and 16 integration scripts passed. 2,888 response fields matched across 4,533 bodies containing Event |
| R1907 | Whitespace regression | Native emission matched the reference for nested join indentation and the countdown-only guard |
| R1912 | Packaged expanded compiler at `15b42f9` | All 12 archives and reports matched R1847 in 985.94 s |
| R1914 | Nested helpers in the 12 original scripts | 8,972 functions inspected. Both engines expanded 224 bodies identically and declined the same 16 for direct expansion |
| R1917–R1918 | Rust recursion and worker entry planning | 126 Rust tests, Clippy and 19 integration scripts passed |
| R1920 | [Windows Preview 1](preview-1.md) at `a94d42d` | All 12 archives and reports matched R1847 in 979.10 s |
| R1922–R1924 | Editor worker and delay plans | Matched script, worker and trigger XML results on 11 editable inputs with 3,389 triggers and 919 GUI function definitions. Five standalone action workers and two startup delays were exercised |
| R1925–R1927 | Native handler scanning | All 3,699 handler spans, declaration sequences and direct wait counts matched on 12 scripts. 131 Rust tests, Clippy and 22 integration scripts passed |
| R1930–R1932 | Timer wait lowering | 134 Rust tests, Clippy and 26 integration scripts passed. Rust and Python produced identical code and counts for 32 Zombie World waits, one unchanged Zombie Fallen function and 17 synthetic cases |
| R1933–R1934 | Timer context and residual helper reachability | 136 Rust tests, Clippy and 26 integration scripts passed |
| R1935–R1936 | Recovery call sites and timer context | All 36 helper reachability comparisons matched across 204,003 calls in 12 scripts. One of 54 timer bodies differed from the old single-comparison pass |
| R1937 | Timer and entry migration, expanded compiler | All 12 packed map and report hashes matched R1847 in 794.50 s |
| R1943–R1944 | Rust field transfer, templates and alias checks | 143 Rust tests and Clippy passed. All 281 synthetic comparisons matched the earlier Galaxy output, preflight checks and reports |
| R1945–R1946 | Rust field transfer on packed maps | All 44 integration scripts passed. All 12 archives and reports matched R1847 in 854.95 s |
| R1947–R1949 | Native phase entry and exit | All 4,096 header and footer comparisons matched, including sibling repair order and registration barriers |
| R1955–R1960 | Native validation and trigger subscriptions | 149 Rust tests passed, one ignored. Clippy and 65 integration scripts passed. A standalone conditional library trigger reproduced an undeclared mask write before the fix and passed afterward |
| R1961 | Preview 2 packaged compiler | All 12 packed copies verified in 845.17 s. The [report](preview-2.md) describes the one script change in Ice Baneling Escape 2 |
| R1962 | [Preview 2](preview-2.md) Windows smoke test and removal | All 69 original components matched after removal on Mining Station |
| R1963–R1966 | Native field routing | 88 integration scripts passed. 134,400 phase decisions over 38,400 synthetic fields matched the reference with specialized emitters substituted |
| R1967–R1970 | Live owners and branch repair | Fixed a stale verifier import found by 10 integration scripts, then reran all 10 successfully. All 2,048 owner envelopes and 32 branch groups matched |
| R1971–R1976 | Transfer ordering and overlapping sibling groups | 106 integration scripts passed before merging overlapping constraints. Afterward 156 Rust tests passed, one ignored, Clippy passed, 1,024 permutation and bounds checks matched and nine focused integration scripts passed |
| R1978 | Packed expanded batch at `dbc90f4` | All 12 archives and reports matched R1961. 814.73 s with three workers. 8,991 supported and 262 partial fields |
| R1979–R1981 | Shared widget projection and seat masks | 158 Rust tests passed, one ignored, Clippy passed. All 3,600 synthetic phase emissions and 600 validators matched the Preview 2 reference. 12 integration scripts passed |
| R1982–R1989 | Shared callback and immutable list evidence | Fixed list decoding at the Recovery boundary and a stale import exposed by three integration scripts. All 14 scripts passed on rerun. 162 Rust tests passed, one ignored, Clippy passed. Matched 12,320 button, label and checkbox cases, 192 attached routes and 450 list recipes |
| R1990–R1995 | Shared parent projection | 164 Rust tests passed, one ignored, Clippy passed. Matched 360 family plans and 96 assignment cases. 20 integration scripts passed. Original scripts for 12 maps parsed without Recovery errors. Only Unitazophobia contributed shared projections to that comparison (64 descriptors with synthetic seat widths) |
| R1996 | Unitazophobia after shared parent migration at `26e81df` | Matched R1961 packed archive and report in 208.23 s. All 72 SharedUI rows retained, 28 partial fields |
| R1997–R2003 | Native dialog and attached button constructors | 165 Rust tests passed, one ignored, Clippy passed. Matched 72 factories and 144 attachment guards. 14 integration scripts passed. Reproduced a literal localization key `@create` being rewritten as a constructor in Preview 2. The new emitter and permanent regression test preserve the original string |
| R2004–R2008 | Registered dialogs, controls and grids | 168 Rust tests passed, one ignored, Clippy passed. All 5,282 randomized comparisons matched the earlier emitter for Galaxy code, bank preflight, readback, links and reports. The packed verifier passed text bounds into a numeric API. After fixing the conversion, the one failing script of 103 and three related scripts passed |
| R2009–R2020 | Recovery AST timer windows | All 14 recipes matched the earlier output across 12 map scripts. Reproduced a build failure when two constructors disagreed on a clock. Conflicting fields now retain their diagnostic without replaying either constructor. Only known presentation natives with matching arity can be replayed. 170 Rust tests passed, one ignored, Clippy clean, 39 integration scripts passed |
| R2022–R2027 | Native window, control and timer transfers | 174 Rust tests passed, one ignored, Clippy clean. 151 of 155 integration scripts passed initially. Fixed the checker import, then all four failures and four related scripts passed. Of 6,359 generated phase comparisons, 6,301 matched exactly. In the other 58, a panel anchor previously overwrote the capture probe. Rust keeps the two references separate. These synthetic combinations do not count as map coverage |
| R2021 | Packed maps through timer recipe migration | 12/12 passed in 839.79 s. Every archive and report digest matched R1961. 262 Partial. No game session |
| R2029–R2030 | Native field phase ordering | 176 Rust tests passed, one ignored, Clippy clean. All 63 integration scripts passed, including CUser preflight, subscription checks, aliases and control copies |
| R2031–R2032 | Rust CUser discovery | 179 Rust tests passed, one ignored, Clippy clean. Five integration scripts passed, including all 18 SDK setter families and 600 integer/fixed simulations. New coverage for multiline XML declarations, malformed catalogs and typed dynamic selectors |
| R2033–R2035 | Native catalog writes and upgrade overlap | 181 Rust tests passed, one ignored, Clippy clean, 10 integration scripts passed. The selector and early capture plans matched the prior implementation on all 12 map scripts. Another 1,500 synthetic calls matched for capture and upgrade overlaps |
| R2036–R2038 | Native selection peer chains | 183 Rust tests passed, one ignored, Clippy clean. All 29 integration scripts passed. 12,000 comparisons on 1,200 generated selection shapes matched for the compatibility signature, emitted phases, checks and report. Added a separate collision test for swapped owner indices |
| R2039–R2042 | Linked controls and fixed progress cells | 184 Rust tests passed, one ignored, Clippy clean. 89 integration scripts passed. Results matched on 800 generated graphs and on three synthetic seed sets for each original map's AST. Only Boss and Fallen exposed linked constructor rows in that projection. A single synthetic 2,048-node chain took 25,277 ms in the prior resolver and 19 ms in Rust. This is a microbenchmark, not a map build time |
| R2028 | Packed maps through UI surface migration at 4b707f8 | 12/12 passed in 843.45 s. Every archive and report digest matched R1961. 262 Partial |
| R2043 | Packed subset at 614dde6 | Station, Fallen and KSP passed in 93.70 s. All three archive and report digests matched R1961. The other nine maps have not been repacked at this revision |
| R2045–R2047 | Native transfer pipeline | 185 Rust tests passed, one ignored, Clippy clean. 215 Python regression scripts passed. 428/428 generated adapters and reports matched the previous implementation across 214 cases in both modes. |
| R2044 | Remaining nine packed maps at 614dde6 | 794.61 s. Together with R2043 all 12 map archives and reports match R1961 by SHA-256, with 262 Partial unchanged. |
| R2049–R2052 | Typed trigger dispatch slots | 188 Rust tests passed, one ignored, Clippy clean. The first integration run caught a lookup in the wrong template. All 26 scripts passed after correction, including 100-cycle table simulations, malformed masks and independent diagnostics. |
| R2053–R2055 | Runtime modules and campaign AI | 191 Rust tests passed, one ignored, Clippy clean. 428/428 adapter and report comparisons matched R2048. 71/72 scripts passed initially. The retry fixture still injected Python QuickJS exceptions. It passed separately with the Rust bridge error, one isolated retry and propagation of repeat failures. |
| R2056–R2058 | Native field inventory checks and lifecycle wiring | 193 Rust tests passed, one ignored, Clippy clean. 91 scripts passed, including the updated recovery retry test. 428/428 comparisons matched. A separate failing example from R2048 now preserves authored Data Table keys containing `@FIELDS`, `$capture`, `$install` and `UMS_OnLoaded(`. |
| R2048 | One native transfer pass at 7588670 | 12 packed maps in 856.30 s. All archive and report hashes matched R1961. |
| R2059–R2060 | Local Preview 3 executable at 3c28bfb | Startup check passed. The Cyrillic Mining Station name and source hash survived conversion. Only the original and play copy appeared before removal. All 69 cleaned components matched, including Triggers. |
| R2062–R2065 | Live dialog owner projection after Preview 3 | 195 Rust tests passed, one ignored, Clippy clean. 130 regression scripts passed. 348 projected owner links matched on Recovery data from 12 scripts with synthetic dimensions. Six bounds and two include sets per script plus 2,500 generated graphs also matched. |
| R2066–R2068 | Control property coverage, readback masks and progress bars | 197 Rust tests passed, one ignored, Clippy clean. All 79 scripts passed. 12,000 generated profiles matched the previous operation sets, writable masks, registered controls and four progress-bar contracts. |
| R2069–R2071 | Native UI writer selection | 199 Rust tests passed, one ignored, Clippy clean. 148 scripts passed. 1,072 claims agreed over 48 passes on 12 map ASTs, plus 6,000 generated families. A separate regression rejects duplicate writer indices hiding a missing site. |
| R2072–R2075 | Native allocation registry | 201 Rust tests passed, one ignored, Clippy clean. All 110 scripts and 428 comparison cases passed. The new registry matched 780 map records and 5,000 generated families. An extra duplicate-registration test checks immutable snapshots and anonymous child claims. |
| R2076–R2077 | Native layout and window proofs | All 182 regression scripts passed. 600 window, 440 broadcast and 60 anchor checks matched on 12 Recovery trees, plus 4,500 simulated families. Separate tests reject duplicate publications, whole-record writes and order-dependent array evidence. |
| R2078–R2080 | Native subscriptions and registered profiles | 203 Rust tests passed, one ignored, Clippy clean. All 182 regression scripts passed. Two include scopes per original Recovery tree matched for 706 effects and 182 bindings. Synthetic placement on those trees matched 452 profiles. Another 6,000 generated cases matched across all operations, masks and event records. |
| R2081–R2085 | Native cursor and worker imports | 204 Rust tests passed, one ignored, Clippy clean. All 428 generation comparisons matched. The initial 191-script run found a symbol-set input error. After correcting that bridge, all 32 focused scripts passed. 96 passes and 2,520 type checks on 12 map ASTs agreed, along with 5,000 generated families. |
| R2086–R2090 | Typed registered UI report slots and family verification | 206 Rust tests passed, one ignored, Clippy clean. All 191 scripts and 428 comparison cases passed. Reconstructed 199 candidate rows and 221 factory records from Preview 3 reports without differences. The updated verifier rechecked all 12 existing archives against Preview 2 in 113.90 seconds. No game run. |
| R2091–R2094, R2096 | Rust verification of packed registered controls | All 200 regression scripts and all 12 Preview 3 archives passed before guard hardening. The stricter build passed 207 Rust tests, one ignored, Clippy and 56 focused scripts. Mutation checks require the correct assignment, layout drain, phase, owner, arguments and failure path. |
| R2097–R2100 | Rust declaration, policy and UI dispatch | 210 Rust tests passed, one ignored, Clippy clean. All 428 generated code/report pairs matched Preview 3. All 211 focused scripts passed. 23,040 sampled declarations matched the prior classifier including typed UI report slots. Conflicting manual kinds for the same array family now fail explicitly. |
| R2095 | Full source preparation and independent archive verification at `09af016` | 1,123 non-test inputs checked against Git. All 12 archives and all 12 reports matched Preview 3 by SHA-256 in 881.86 seconds. 8,991 Supported, 262 Partial, 0 Blocked, 0 Unsupported, 3 ExternalSkipped, 7 LibraryWait. This run predates the declaration policy move and does not exercise gameplay. |
| R2101–R2103 | Handle destruction and direct objective assignment via the Rust syntax tree | 211 Rust tests passed, one ignored, Clippy clean, 96 scripts passed, 428 generation pairs unchanged. All 12 original scripts retained 20 destruction targets and 5 objective assignments. New tests include nested array indices, wrapped references and ignored prototypes. |
| R2104–R2107 | Native handle lifetimes, reference routes and checked empty slots | 213 Rust tests passed, one ignored, Clippy clean. All 428 generation pairs and 235 regression scripts passed. 34,560 sampled declaration, handle and UI outcomes agreed with the previous implementation. |
| R2108–R2109 | Marker verification independent of report wording | 214 Rust tests passed, one ignored, Clippy clean, 38 focused scripts passed. Removing worker history or excluding an owner clears the proof. Supplying a success label alone cannot promote a field. |
| R2110–R2112 | Native startup trigger, factory and unit-event selection | 217 Rust tests passed, one ignored, Clippy clean. All 428 generation pairs matched Preview 3 and 246 regression scripts passed, including 100 simulated unit binding restores and negative checks for missing or stale references. |
| R2113–R2116 | Unified field selection, regions, timer windows, objectives and scalar codecs | 220 Rust tests passed, one ignored, Clippy clean after naming the objective member record. All 428 generation pairs and 250 focused scripts passed. Unknown external geometry remains partial. |
| R2117 | Twelve packed maps from the frozen source at `1a4bbd1` | All 12 archives and all 12 reports matched Preview 3 byte for byte. Preparation and archive checks took 850.23 s with three workers. 8,991 Supported, 262 Partial, 0 Blocked, 0 Unsupported, 0 Unstable, 3 ExternalSkipped and 7 LibraryWait. This run predates the subsequent presentation changes. No game session. |
| R2118–R2121 | Rust placement and presentation rewrites | 225 Rust tests passed, one ignored, Clippy clean, 54 regression scripts passed. Two passes on each of 12 original scripts matched the previous implementation and remained idempotent. Local paired timing of those passes was 6.87 s before and 0.91 s after. This is not a map load benchmark. |
| R2122–R2128 | Native visual command journal and replay checks | The first comparison exposed a missed inventory-owner selector. After restricting nested reads to side-effect-free event accessors, all 4,132 sampled actions on 12 map sources matched the previous journal and its metadata. Unknown index functions remain single-evaluation. 229 Rust tests passed, one ignored, Clippy clean, 64 scripts passed, 428 generation pairs matched Preview 3. |
| R2129–R2142 | Shared GUI handler spans, library fences and replay templates | Raw-source comparisons caught missed SoundWait guards on two maps. A broader suspension filter then lost unrelated GUI observations on six maps and failed the caption test. Restored the direct wait policy and kept general suspension analysis in the frame pass. Final comparison matched the preceding XML, source, visual workers, replay code, observation reports and 3,343 pause guards on all 12 inputs. The script-only input used the normal exposure step with its component manifest. 232 Rust tests passed, one ignored, Clippy clean, 67 regression scripts passed and 428 generation pairs matched Preview 3. No new archive or gameplay run. |
| R2143–R2145 | Typed field projection | Rust projects each selected field directly into the ordered storage rows, trigger bindings, occupancy sets and typed UI notes. Tests check dispatch report offsets across skipped fields and multi-line notices, preservation of default slots and rejection of missing alias evidence. 235 Rust tests passed, one ignored, Clippy clean, 252 regression scripts passed, 428 generation pairs matched Preview 3. |
| R2146–R2148 | Native declaration inventory and final storage layout | 240 Rust tests passed, one ignored, Clippy clean, 127 scripts passed, 428 generation pairs matched Preview 3. Tests include record escapes, private board families, timer arrays, nested dimensions, integer selection aliases and click references. The origin query still uses the Recovery tree. |
| R2149–R2153 | Shared region keys and shape helpers | 244 Rust tests passed, one ignored, Clippy clean. All 120 output comparisons across 12 map region manifests and three synthetic domains matched the previous implementation. 74 regression scripts passed and 428 source/report pairs matched Preview 3. |
| R2154 | [Expanded builds for all 12 maps](expanded-r2154.md) at 3d9615f | Three workers, 895.08 s. All field rows matched R2117. Eleven archives and reports were identical. The Boss game copy has three newly recognized order wrappers and a corresponding game snapshot change. |
| R2155–R2158 | One callback inventory for UI creation and clock listeners | After correcting the bridge projection, 246 Rust tests passed, one ignored, Clippy clean. All 223 focused scripts passed and 428 generation pairs matched Preview 3. Tests distinguish direct calls from initializers and disallow duplicate or stale callback owners and mixed live/retired timer subscriptions. |
| R2159–R2164 | Timer window origins and handle retirement | The Rust pass uses the Recovery call and statement spans for each relevant body. It rejects overlapping edits and preserves the source positions of non-BMP text. Includes an order spacing regression from the packaged scripts. 251 Rust tests passed, one ignored, Clippy clean, 92 scripts passed, 428 generation pairs matched Preview 3. |
| R2165–R2167 | Packed handle retirement checks and dialog worker relinking | Reapplying retirement to 12 packed scripts yielded no further edits, with 15 release records across five maps. Rust relinking matched the prior implementation at 1, 32, 128 and 512 synthetic locals. Duplicate and missing owners were rejected. 252 Rust tests passed, one ignored, Clippy clean, 67 integration scripts passed. |
| R2168–R2170 | Startup arrays, local dialogs and menu checks | 254 Rust tests passed, one ignored, Clippy clean. 112 scripts passed, including three 100-cycle simulations covering stale IDs, seat remapping and menu state. 428 generated source/report pairs matched Preview 3. The native planner also rejects repeated owners, invalid or aliased indices, incomplete groups and competing claims. |
| R2171–R2173 | Staged controls and window retirement | 257 Rust tests passed, one ignored, Clippy clean. 160 scripts passed and 428 generated pairs matched Preview 3. Tests cover a reordered worker, duplicate callbacks, missing children, indexed keys and reverse release before forward recreation of a label and its later siblings. |
| R2174–R2176 | Scalar and indexed UI factories | 260 Rust tests passed, one ignored, Clippy clean. All 166 scripts passed and 428 generated pairs matched Preview 3. Negative tests reject absent indexed parents, invalid slots and incomplete layer storage. Sparse arrays keep a fallback for every unwritten slot. |
| R2177–R2181 | Rust normalization of ordered Recovery projections and preset eligibility. Consolidated compiler input for dialog families. | 262 Rust tests passed, Clippy clean. 182 scripts passed. 428 source/report pairs matched Preview 3. All 12 original scripts matched the R2154 dialog inventory and retirement output with default imports. No game run. |
| R2182 | [Full map batch](expanded-r2182.md) at b0e6dcc against R2154 | All 12 archives and reports identical in 889.06 s. 8,991 Supported, 262 Partial and no Blocked, Unsupported or Unstable rows. Three ExternalSkipped and seven LibraryWait rows remain. |
| R2183–R2187 | Typed UI proof selection, family-wide alias checks and paired player images. Duplicate proofs, conflicting parents and permutation of unsafe siblings tested. | 267 Rust tests passed, Clippy clean. 197 scripts passed. 428 source/report pairs matched Preview 3. No gameplay or new map counts inferred. |
| R2188–R2190 | Rust shared-window ownership graph. Indexed parent rosters, decorated checkboxes, fixed lists and inferred siblings. Missing owners and ambiguous broadcast callbacks remain ineligible. | 269 Rust tests passed, Clippy clean. 101 scripts passed. 428 source/report pairs matched Preview 3. |
| R2191–R2194 | Shared constructors, edit boxes, labels and routed buttons. Scope includes negative tests for unknown parents, partial player groups and earlier sibling decorations. | 270 Rust tests passed, Clippy clean. 105 scripts passed. 428 source/report pairs matched Preview 3. |
| R2195 | Fresh Unitazophobia build with the shared constructor changes at f9914a5 | Archive and report matched R2182 in 247.79 s. 72 shared factories, 66 owner checks and six retirement groups. |
| R2196 | Rust CLI standalone_build_and_undo, run explicitly | Both GUI and script-only fixtures passed in basic mode. The test inspected bank declarations, unpacked the game copy and compared every restored source component. |
| R2197 | Independent checks on the R2182 archives using f9914a5 against R2154 | All 12 archives verified in 66.97 s. No missing or added fields and no lost UI bindings. This did not rebuild the other 11 maps with f9914a5. |
| R2198–R2202 | Include-local widget claims, borrowed coordinates, panel siblings, delayed rewrites. Reproduced a missing panel root after two supplementary characters and fixed UTF-16 offsets on both panel records. | 271 Rust tests passed, Clippy clean. 205 scripts passed. 428 source/report pairs matched Preview 3. All 44 standalone library cases matched f9914a5 in rewritten source, generated code and report, including 39 rewritten libraries. No gameplay result. |
| R2203–R2207 | Plan indexed constructors, observe private image setters and local transfers, reject incomplete bank families. The first run exposed a lexical sort of numeric siblings and a mixed host/extension run. Preserved creation order and rebuilt both components. | 278 Rust tests passed, one ignored, Clippy clean. The anonymous widget simulation passed after the ordering fix. The first mixed run is excluded from coverage. |
| R2208–R2210 | Clean repeat on 053d6ee. | 207 scripts passed, 428 source/report pairs matched Preview 3 and 44 include comparisons matched the earlier native build, with 39 modified includes. |
| R2212–R2219 | Native handle bounds, loop ownership, individual, repeated and indexed constructor groups. Share supported creators with the map dialog guard after a stale Python import broke 15 early scripts. | R2216 passed 283 Rust tests, one ignored, Clippy clean. Clean rerun passed 207 scripts, 428 Preview 3 pairs and 44 include comparisons. |
| R2211 | [12 original inputs rebuilt at 053d6ee](expanded-r2211.md), three workers. | 991.47 s. All 12 archives and reports matched R2182. 8,991 supported, 262 partial. |
| R2220–R2230 | Delayed child bindings, repeated writers and deterministic publication. Separate complete families from expanded rows when checking Star Party. | R2221–24 passed 207 scripts, 428 Preview 3 pairs and 44 include comparisons. R2226 at b91847c passed 285 Rust tests, one ignored, Clippy clean. Two fresh Star Party scans agreed on all 205 field bindings in order. Rechecked 12 existing R2211 archives in 100.89 s. No gameplay claims. |
| R2231–R2237 | Native query session, typed results, bounded LRU and VM reuse. 187 unique Star Party fragments plus three diagnostic probes, query cache off. | 288 Rust tests passed, Clippy clean. 228 scripts passed plus a dedicated session isolation test. 428 source/report pairs matched Preview 3. All 44 standalone library cases matched. Fresh VM per tree took 13.391 s. One shared syntax session took 0.676 s forward and 0.685 s in reverse with identical JSON for all 190 trees. This measures parsing only. |
| R2238–R2244 | Native SDK assembly, startup evidence, syntax trees and linked projects. | 291 Rust tests passed, Clippy clean. Nine SDK inputs matched cb92e4d byte for byte. 244 scripts passed, 428 Preview 3 pairs and 44 standalone libraries matched. The original Star Party interface scan matched R2231 including 205 observed controls, 118 scalar families and 187 fragments. Cold scan 119.32 s under concurrent load. Warm 1.75 s versus 14.19 s before session reuse. Rechecked the 12 R2211 archives in 82.42 s, 262 Partial, zero Blocked or Unsupported. These were archive checks, not new builds or gameplay. |
| R2245–R2248 | Native project dependency discovery, portable rule paths and single-pass SDK merge. | 292 Rust tests and 45 integration scripts passed, Clippy clean. All nine SDK digests matched. Nested TriggerLib invalidation and scope restoration passed. Rechecked 12 R2211 archives in 63.46 s. Evidence and comparisons matched R2244 excluding timing, with 262 Partial and zero Blocked or Unsupported. |
| R2249–R2254 | Native region registration, ownership, foreground observation and rollback. | 297 Rust tests passed, Clippy clean. All 17 integration scripts passed after moving the independent circle verifier off the old Python emitter. Matched 80 event table outputs and 6 instrumented component results from 1f1acf6. Simulations exercised 100 cycles for sparse and inverted region batches, circles, local rectangles and repeated unions, including corrupt records and failed allocations. |
| R2256–R2262 | Native component manifests, region alias closure and reader graph. | 303 Rust tests passed, Clippy clean. 68 scripts passed, 86 observations and 428 comparison pairs matched. All 12 original maps matched the earlier reader including 1,583 region IDs, 1,579 labels, 5,496 points and 4,167 placed units. These checks cover component identity only. |
| R2263–R2271 | Native discovery of local and union region subscriptions using shared ownership proofs. | 305 Rust tests passed, Clippy clean. Initial integration exposed three Python list to tuple conversion failures. After normalizing Recovery rows, all 68 scripts passed and all 86 event observations and 428 comparison pairs matched. |
| R2255, R2272 | [Twelve-map batch](expanded-r2255.md) at 219e95f, followed by verification at 42f2caa. | 12 original maps rebuilt in 819.59 s. All packed archives and reports matched R2211. Independent verification in 68.73 s found no missing fields or lost UI bindings. 8,991 supported and 262 partial. No in-game testing in this batch. |
| R2273–R2278 | Native ownership of placed, scoped, private and mixed regions. | 307 Rust tests passed, Clippy clean. All 251 inventory snapshots across 68 scripts matched. For each of the 12 original main scripts, both permissive and restrictive reader probes matched the prior implementation. Matched 428 generation pairs and 37 separate include cases. No gameplay claims. |
| R2279–R2286 | Vision registry and UMS12 sparse reference codec. | 312 Rust tests, clean Clippy, 76 host scripts. Matched 34 instrumented outputs, all 636 projections from 106 grid combinations and 428 comparison pairs. Rechecked 12 R2255 archives in 69.23 seconds without missing fields or lost UI evidence. This verifies compiler and bank logic, not the engine fog state. |
| R2287–R2295 | Fixed revealer ownership from Recovery AST and atomic camera call-site edits. | 314 Rust tests passed, clean Clippy. A former false positive on a same-line alias now fails the compact ownership proof. Full-script storage resolves custom names. The 12 original scripts retained 132 camera sites and three candidate factories with matching workers. 90 host scripts passed, 430 comparison pairs matched, 17 vision simulation checks passed across five Node scripts. |
| R2297–R2306 | Marker factories, history, worker identity and release evidence. Nested indices retain the entire access path. Unrelated helper names and shadow event names cannot satisfy the release proof. | 319 Rust tests and clean Clippy. All 287 observations matched the previous implementation across 11 scripts. All 12 original scripts matched on marker ownership, emitted code and 22 marker fields. Seven Node suites passed 24 simulations covering vision, objectives and actors. |
| R2307–R2309, R2311–R2313 | Resolve trigger definitions and library includes in token space. Keep the optional prototypes with the Galaxy templates. | 322 Rust tests, clean Clippy, 90 host scripts and 430 matching pairs. The R2308 harness initially flagged the extra empty trace for the new compact-owner test. Its own assertions passed and all 34 recorded observations matched. All 12 original scripts matched on trigger boundaries. Three already packed scripts returned a candidate despite existing UMS prototypes. |
| R2296, R2310 | [Twelve-map batch](expanded-r2296.md) after the vision and camera migration, followed by an independent archive check after the marker migration. | All 12 archives and reports matched R2255. No field loss or missing UI bindings. 8,991 supported and 262 partial. Zero blocked, unsupported and unstable rows. Three external skips and seven library waits. Build 819.85 s, recheck 67.45 s. No live engine runs. |
| R2314–R2318 | Stop early on existing revealer prototypes. Test CRLF includes and commented declarations. | 323 Rust tests, clean Clippy, 90 host scripts and 34 matching observations. All 12 original spans and 24 normalized include anchors matched. R2315 flagged seven packed inputs where the old selector accepted existing prototypes. R2318 confirmed those declarations in the prefix and zero candidates across all 12 packed scripts. |
| R2319–R2326 | Build the ordered local inventory, split rectangle bounds, preserve replay inputs and assign per-PC cells in Rust. | 326 Rust tests, clean Clippy, 134 host scripts. Across 12 original scripts all 1,421 direct worker probes matched, including five that require the full timer or film pass. R2296 records ResumableWait for all five. Of 348 fixture traces, 347 matched. The remaining panel had passed its audience as the trigger argument to UMSW_Park. Both sites now retain the handler. New regression passed. |
| R2327–R2333 | Use native statement ranges for callback conditions, action guards, hoisted declarations and initializers. Validate barrier signatures and projected arguments before rewriting complete statements. | 330 Rust tests, clean Clippy, 134 host scripts, 348 matching fixture traces and 59 binding checks. All 1,421 direct worker probes matched. R2331 compared 179 malformed five-part prologues and saw only different arity errors. R2332 used the actual three-span Recovery projection on all 12 maps. All 11,395 decisions matched including 3,441 with a projected guard. |
| R2334–R2339 | Scan callback registrations, actual assignments and direct calls once. Guard XML and include functions from the same source spans and apply non-overlapping edits in source order. | 332 Rust tests, clean Clippy, 59 binding checks. In a separate include-based probe of 12 scripts, all 2,658 guard decisions and output digests matched. Approximate wall time 210 s to 89 s under different background loads. The 134 original fixture traces matched (348 observations). R2339 additionally produced two expected traces from the new dual-registration test. All 135 scripts passed. |
| R2341–R2346 | Move movie matching, playback, cinematic waits and editor action boundaries into Rust. Reject ambiguous GUI matches and ignore commented calls. | 336 Rust tests, clean Clippy, 59 binding checks. All 23 movie calls across twelve scripts matched the reference. All 350 traces from 135 host tests and 1,421 direct worker outcomes matched, including five inputs needing the enclosing pass. |
| R2340, R2348–R2349 | Detected a Star Party regression in the intermediate editable include. The old token cursor consumed the token after a brace and skipped a library import after helper functions. | Reproduced three unsupported vision sources. Fixed the scanner for both camera and vision anchors. All 13 packed scripts with TriggerLibs imports in R2296 now resolve, including the formerly missed SwarmLib import. 337 Rust tests and clean Clippy. R2340 is rejected. |
| R2347, R2351–R2354 | Count executable suspension steps, share the editor bookmark index and publish UI slot evidence only for committed callbacks. Roll back recursive reservations on a failed registration family. | 340 Rust tests and clean Clippy. 57 host scripts with 32 expansion traces matched before and after the change. All 350 earlier worker traces matched, plus two new probes across 136 passing scripts. The 430 source and report comparisons against the preview matched. |
| R2355–R2358 | Reuse the registration index for unbound handlers. Project dynamic trigger edits from Recovery spans in Rust before changing the editor tree or includes. | 342 Rust tests, clean Clippy, 112 host scripts passed. Forced observation of 3,977 creates across twelve original scripts matched the previous implementation in generated code, XML and diagnostics. This measures instrumentation only. |
| R2359, R2361 | Validate the trigger and step of each suspension against the emitted worker table before publishing staged UI evidence and again on packed scripts. | 344 Rust tests and clean Clippy. The new verifier rejected the earlier Star Party script at the first incorrect audience argument. It accepted the corrected archive. All 32 host expansion traces remained identical across 57 scripts. |
| R2350, R2360, R2362 | [Twelve-map batch](expanded-r2350.md) at d372019 with independent verification at 0cf4917. | All 9,388 static wait sites checked. 8,991 supported, 262 partial, no lost fields, 3 external skips, 7 library waits. Eleven maps were byte-identical to R2296. Star Party corrected three trigger operands. All 430 field generator comparisons matched Preview 3. |
| R2363–R2366 | Read dependency metadata, bind external GUI fields by declaration owner and follow retired parent aliases in Rust. | 347 Rust tests and clean Clippy, 56 host checks. Re-read all twelve original maps. The 166 selected declarations in three dependency consumers and all compared output inventories matched the previous implementation. Nine inputs had no referenced external declarations. |
| R2367–R2369 | Plan external storage in Rust using GUI types, Recovery members, aliases and clock evidence. Keep unproved siblings of a mixed layout under library ownership. | 350 Rust tests, clean Clippy, 56 host checks. All 12 declaration and output snapshots matched R2363 with three external skips retained. |
| R2370–R2372 | Rust dependency traversal, passive imports and cross-library suspension paths | 352 Rust tests passed, one ignored, strict Clippy clean. All 56 host checks passed, including recursive dependencies and 100 active/retired cycles. All 216 inventory comparisons matched R2363 across 12 maps. |
| R2373–R2376 | Native UI descriptor index, inherited opacity and static frame subtrees | 354 Rust tests passed, one ignored, strict Clippy clean. All 56 host checks, 216 library inventory comparisons on 12 maps and 430 Preview 3 code and report pairs matched. Conditional properties, conflicting templates and sibling writes remain unproven. |
| R2377–R2379, R2381 | Rust asynchronous library workers, timer read multiplicity and provider isolation | 356 Rust tests passed, one ignored, strict Clippy clean. All 56 host checks, 216 library comparisons and 430 Preview 3 pairs matched. A rejected provider used to leave callback edges in the graph. The two-mod regression failed before the fix and passed afterward. |
| R2382–R2383, R2385–R2386 | Native observer catalog, editable fragments and source versus generated call diagnostics | 359 Rust tests passed, one ignored, strict Clippy clean. All 93 host checks passed, including adapter signatures. Source counts, rewritten Galaxy and the audit matched the frozen compiler in all 36 comparisons across 12 maps. |
| R2384, R2387–R2389, R2391–R2393 | Recovery consequence graph and property catalog | 361 Rust tests passed, one ignored, strict Clippy clean. All 93 host checks passed. R2389 exposed unindexed synthetic types. After the fix R2393 matched all 48 graph sections on 12 maps, including 8,972 functions, 3,977 trigger records and 1,708 diagnostics. All 3,462 catalog entries matched. |
| R2394–R2398 | Native SDK and call-site ledger, advisory lifetime warnings and shortest caller paths | 363 Rust tests passed, one ignored, strict Clippy clean. All 93 host checks, 430 Preview 3 pairs and the detailed audit of 12 unmodified map scripts matched. The ten editor and SDK differences remain unconfirmed in game. |
| R2380, R2390 | [External libraries across twelve maps](expanded-r2380.md) | 12 original maps rebuilt, 12 archive hashes and 12 report hashes matched R2350. Packed verification checked 9,388 static wait sites. No field losses and 262 partial fields remain. |
| R2400, R2402–R2403 | [Local Windows executable](expanded-r2380.md#local-windows-build) | Startup, Cyrillic file name, removal and 69 original components passed on Mining Station. Repeating the build with matching map identity reproduced the batch archive and report. |
| R2404–R2406 | Single-pass include scope, handle proofs and ownership of startup calls | 365 Rust tests passed, one ignored, strict Clippy clean. All 85 host checks passed. R2404 recorded the twelve inventories before migration for a subsequent comparison. |
| R2407–R2410 | GUI, script and library storage ownership | 367 Rust tests passed, one ignored, strict Clippy clean. All 85 host checks and the new multiple-source fixture passed. The 103 inventory digests per map matched R2404 on all twelve original maps. All 430 Preview 3 pairs matched. |
| R2411–R2416 | XML slots, relative targets and phase guards | 369 Rust tests passed, one ignored, strict Clippy clean. All 181 host checks and 430 Preview 3 pairs passed. Rechecking the twelve R2380 archives took 84.53 s. Replaying the original Party and Boss syntax trees with the report inputs reproduced two rosters and three children. The first replay omitted the separate child owner. R2416 supplied all startup callbacks. |
| R2417–R2419 | Native reconstruction of slot and child claims from packed reports | 371 Rust tests passed, one ignored, strict Clippy clean. All 80 targeted host checks passed, including separate startup callbacks in both orders. The 12 R2380 archives rechecked in 68.13 s with the same evidence as R2414, 9,388 static wait sites and no missing fields. This was an archive recheck, not a rebuild or gameplay test. |
| R2421–R2425 | Compiler queries over the vendored Recovery AST | The 20 recorded results per map matched on all 12 original scripts before and after the migration, including callee offsets and registration tables. 375 Rust tests passed, one ignored, strict Clippy clean. All 230 host checks and 430 Preview 3 pairs passed. |
| R2426–R2432 | Scrolling text, shared layout members and replaced control references | 379 Rust tests and strict Clippy passed. The separate Windows basic build and removal test passed for GUI and script-only inputs. All 253 host checks and 430 Preview 3 pairs passed. The edited scripts, label claims and include contents matched R2427 on 12 maps. A bad offset in the last include left the first include unchanged. |
| R2433–R2438 | Match GUI destroy actions to retained calls and library ownership before modifying either tree | 382 Rust tests passed, one ignored, strict Clippy clean. All 255 host checks and 432 Preview 3 pairs passed. Scripts and GUI outputs matched on all 12 maps, including six with edits. R2433 used an empty GUI on script-only input. R2434 and R2436 used normal script exposure. |
| R2439–R2446 | Resolve layout references with balanced calls and index GUI ancestry | 385 Rust tests and the separate Windows CLI round trip passed. Strict Clippy clean. All 434 Preview 3 pairs matched. The 12 reports kept all 57 bindings. R2443 found one corrected Unitazophobia hookup span that previously included outer call arguments. Of 348 host checks, 347 passed. R2446 exposed a non-BMP offset error in event rewriting, reproduced at `34b81d7`. |
| R2448–R2453 | Verify timer, periodic and dialog event coordinates before splicing | R2448 reproduced an SDK block-comment limitation. R2451 counts UTF-16 on the masked view and checks the callee and terminator on original tokens. R2449 and R2452 matched all 72 event outputs on 12 maps. R2440 exposed detached GUI startup actions on six maps even though the game scripts matched. Patch only affected nodes and verify the startup link after cleanup. R2453 passed 386 Rust tests and strict Clippy. The original periodic test and the new adjacent-registration cases pass. |
| R2454–R2459 | Host regressions and simulator entry points | All 348 Python suites and 434 Preview 3 pairs passed. R2456 matched GUI and script digests on all 12 maps. R2458 found three tests importing retired Python helpers. R2459 runs them against the active AI templates and Rust countdown lowering. All 51 JavaScript suites passed, including 512 timers across 100 restores and 20 event rebindings. |
| R2461 fixture | Preserve author comments during GUI action replacement | An XML comment before a library shifted the host index and produced a stale-target error. Match only element slots and preserve comments inside patched actions. Both the original and the comment-aware retention tests passed. |
| R2462–R2464 | Read the GUI and script startup link independently in the Windows CLI | 388 Rust tests passed, one ignored, strict Clippy clean. The new checker rejected the six R2440 archives with orphaned GUI actions and accepted the six unaffected archives. R2462 includes the comment fix. Its Windows smoke test and Mining Station build and removal passed. All 69 original components matched after removal. |
| R2447, R2450, R2457, R2460–R2469 | [Archive comparison and packaged verification](expanded-r2457.md) | All 12 rebuilt archives and reports match R2380. The independent recheck measured 9,388 static wait sites and no missing fields. The startup checker accepted all 12 and all three latest EXE checks. R2468 passed 399 suites against the frozen installer sources. Remaining partial fields stayed at 262. |
| R2470–R2478 | Port matched event listeners and clock planning to Rust | Fixed list decoding in the Recovery bridge. All five outputs matched on 492 focused cases. All six outputs matched on the 12 original scripts and their editor trees. Listener and periodic simulations passed. The Preview 3 comparison matched 434 results. 391 Rust tests passed, one ignored, strict Clippy clean. This compares compiler output only. |
| R2479–R2486 | Compare handler handover using the original scripts and the R2457 exports, then compare placed-unit conditions separately | All 12 matched for both comparisons. The handover run passed 399 host suites. Condition and editor tests cover an ID collision after a valid edit, library references, shared nodes, scope boundaries and repeat conversion. Binding and listener suites passed again after the condition change. 395 Rust tests passed, one ignored, strict Clippy clean. |
| R2487–R2490 | Move direct and campaign marker selection, retirement and readback to native Recovery queries | Matched six outputs on each of the 12 entry scripts. Mining Station had 4 marker fields, Boss 12 and KSP 6. All 399 host suites passed in 144.13 s. 396 Rust tests passed, one ignored, strict Clippy clean. The startup guard also rejected the R2462 extension with the missing method names. |
| R2491–R2494 | Star Party source-only startup, beyond the 119-character editor wrapper | Both the original InitMap script and the staged UMSMapSource.galaxy script with umsSourceInit matched their reference across 14 results each, including 10 scheduled clocks. These tests use an existing packaged adapter as input and do not simulate gameplay. |
| R2496–R2503 | Compile click evidence and verify the assembled script in Rust | A main-file-only probe missed a Star Party subscription in an include. R2497 and R2501 use the assembled view. Both report projections and the packed verification counts matched on all 12 maps. Verified 407 routes in nine R2457 archives. The other three had no routes in this check. All 13 targeted suites and 399 Rust tests passed, one ignored, strict Clippy clean. |
| R2504–R2512 | Replay saved graph inputs from five reference map builds against the native planner | Matched every report row and graph change for 255 profiles (Boss 140, Fallen 48, Mercs 17, Unitazo 15, Zealot 35). The separate Boss trial is excluded from that count. R2510 exposed two stale callers in decorations and split children. After redirecting both, R2512 passed all 399 suites in 130.42 s. 402 Rust tests passed, one ignored, strict Clippy clean. This is a differential check, not an in-game result. |
| R2513–R2517 | Resolve dialog factory children, typed property journals, scalar siblings and checked events in Rust | All 404 Rust tests passed with one other test ignored. Strict Clippy, 12 focused suites and all 399 host suites passed. The previous and current compilers matched on all 434 generated script and report pairs from 217 samples. Independent verification of the 12 existing R2457 archives matched every earlier evidence record in 73.16 s. Still 262 Partial, 0 Blocked and 0 Unsupported. No new gameplay run. |
| R2520–R2524 | Move mixed array selection, property contracts and event binding to Rust | 405 Rust tests passed, one ignored, strict Clippy clean. Seven host suites passed, including 100 simulated restores and negative tests for conflicting selectors and out-of-range clicks. Replayed all 12 R2457 packed scripts against the reference verifier. The initial comparison helper expected lists, so compared the two saved count dictionaries directly. All 398 owner checks matched, including both mixed arrays on KSP. |
| R2518, R2519, R2531 | [Packaged compiler and 12 rebuilt maps](expanded-r2519.md) | The Windows executable from 91c511a built the complete batch in 848.69 s. Every archive and report matched R2457 by SHA-256. All 12 startup checks passed. The isolated Mining Station preparation and removal check restored all 69 original components. |
| R2525–R2530, R2532–R2539 | [Packed owner, cursor and branch verification](expanded-r2519.md#independent-recheck-after-the-ownership-changes) | R2526 reproduced a stale key accepted after an overwrite. R2527 found old Python imports in cursor and window verification. R2534 exposed split tokens for compound assignment. After corrections all 399 suites passed in 153.06 s, as did 408 Rust tests, strict Clippy and the separate Windows CLI build and undo test. All 12 R2519 archives matched the reference evidence. |
| R2540–R2551 | Field signature migration and alias regression | The initial comparison exposed four premature reads of the row inventory. Deferring the prefix until after alias resolution and implicit parent insertion restored exact Galaxy and report equality on 434/434 examples against 91c511a. The corrected build passed 411 Rust tests, Clippy and all 400 offline suites. |
| R2552–R2555 | Widget modules and UI section ordering | 413 Rust tests and Clippy passed. All 434 generated pairs matched. Replaying the reference sections for 12 maps reproduced their UMS12 fingerprints. Of 400 offline suites, 399 passed initially. The native panel fixture now passes a real schema and verifies that rejected claims leave it unchanged. The rerun of that suite passed. |
| R2556–R2558 | Scalar candidate scope, layer families and indexed journals | 417 Rust tests, Clippy and 400/400 offline suites passed. Layer proofs cover ordered composition, conflicting slots and incomplete groups. Journal fixtures exercise caption and image restoration and reject missing payloads. |
| R2553, R2559–R2565 | [Twelve-map schema and packed verifier comparison](expanded-r2553.md) | All 12 archives and reports matched R2519. R2561 passed 400 offline suites. After correcting recognition of the native wrapper, 419 Rust tests, Clippy, standalone build and removal, the indexed mutation suite and the independent twelve-archive recheck passed. |
| R2566–R2570 | Verify packed UI frames and source ownership with the native lexer. Separate original assignments from window and borrowed-control replay. | Seven focused suites, 420 Rust tests, strict Clippy and 400 host suites passed. R2569 checked all 12 R2553 archives in 69.49 s and reproduced R2565 evidence. No missing fields or UI losses against R2519. Existing 262 Partial unchanged. |
| R2571–R2579 | Native stock forms, property sample masks, anchor guards and delayed click selection. R2576 caught a false rejection of the tracked wildcard listener in Mercs. The verifier now checks its forwarding implementation against the mod. | 434 generated code and report pairs matched R2518, 400 host suites passed before the forwarding fix. After the fix, four focused suites, 424 Rust tests and strict Clippy passed. R2579 verified 12 archived builds in 59.59 s. |
| R2580–R2583 | Verify that replay arguments and publication come from the same paused allocation. Check inherited styles and writes to the previous image before assignment. | 425 Rust tests, strict Clippy, five focused suites, 400 host suites and 434 comparisons passed. R2581 reproduced R2565 evidence on all 12 archives in 74.82 s, including 23 staged controls on Roleplaying. No field losses. |
| R2584–R2585 | Test redirected wizard output and expanded build/removal on a private map under a Cyrillic filename. | The previous executable exited 2 on ANSI encoding. With UTF-8 output the new EXE passed smoke, prepared in 24.17 s, passed the startup check and removed UMS in 4.64 s. The maps folder held only source and game before removal. All 69 source components matched after removal. |
| R2586–R2588 | Rust selector arrays, staged button ownership and ordered window plans | 425 Rust tests and Clippy passed, then 2 new binding tests passed. 100 fresh-handle rollback cycles. 434 differential cases matched. All 12 R2553 archives rechecked in 58.96 s with unchanged evidence and 262 Partial. |
| R2589–R2593 | Rebuild Roleplaying with 4e6db83, then port private windows, artwork signatures and family order | Roleplaying took 234.03 s to build and 18.73 s to verify. Both digests matched R2553. The next revision passed 428 Rust tests, Clippy, 15 targeted host suites, 434 differential cases and verification of 12 R2553 archives in 68.07 s. |
| R2596–R2598 | Rust paired image constructors, retained families and journal verification | 429 Rust tests, Clippy, 15 targeted host suites, 434 identical differential cases. R2553 rechecked in 73.17 s with unchanged evidence. The new adjacency test includes a non-BMP source prefix and conflicting selectors. |
| R2594, R2604–R2609 | All 12 maps rebuilt using 2473104 in 908.91 s. Final Rust dialog and list verifier applied independently to these archives | All 24 digests matched R2553. 431 Rust tests, Clippy, 400 host suites, 434 identical comparisons. Archive verification in 84.15 s found no lost fields or UI bindings. The Windows executable restored all 69 original components on the Unicode-path fixture. |
| R2610–R2614 | Cross-build API check and builder child graph | 2,874 client entries matched editor declarations. 435 Rust tests plus two catalog checks passed. 398/400 host suites passed initially. Both grid tests passed on rerun after converting integer extents at the bridge. All 434 differential cases matched. All 12 R2594 archives verified with unchanged evidence. No new gameplay run. |
| R2615–R2619 | Include isolation, pending UI slots, list prefixes and API site scan | 439 Rust tests passed, two packaged tests skipped. Clippy clean. 400/400 host suites passed and 434/434 differential cases matched. All twelve R2594 archives rechecked with no missing fields or evidence changes. The [native audit](native-catalog-check.md) covers the original entry scripts. No fresh map builds or gameplay runs in this batch. |
| R2620–R2627 | Native vision planning and packed transaction checks, scoped declarations | 445 Rust tests passed, two packaged tests ignored. Clippy clean. Both host runs passed 400 suites each. All 434 differential cases matched in each run. Ten targeted vision checks passed. R2624 rechecked the twelve R2594 archives. |
| R2629–R2633 | Native region replay audit with separate foreground and rollback ownership | 447 Rust tests passed, two packaged tests ignored. Clippy clean. All 434 differential cases matched. Region simulations covered 100 repeated restores, sparse cells, stale handlers and 512 references. |
| R2634–R2639 | Region discovery through native Recovery, constructor order and guard polarity | The initial shorthand guard failed R2635. R2636 passed after normalizing literal boolean comparisons. R2637 passed 448 Rust tests with two packaged tests ignored and clean Clippy. All 434 differential cases matched. R2632 passed 400 host suites. |
| R2640–R2642 | Local and union listener proof in native Galaxy | 449 Rust tests passed, two packaged tests ignored. Clippy clean. The wrong-phase test rejected a swapped pair of otherwise correct calls. Region suites passed for the new verifier. R2638 passed 400 host suites. |
| R2626 / R2628 | Twelve full map builds in 1077.64 seconds and a second check with the R2642 verifier in 103.34 seconds | All 12 archives and reports matched R2594 by SHA-256. No missing or added fields and no lost UI evidence. 8991 Supported, 262 Partial, 3 ExternalSkipped, 7 LibraryWait. No Blocked, Unsupported or Unstable rows. No gameplay run. |
| R2643–R2646 | Compact shared-region records from one Recovery walk | Star Party returned 7148 UTF-8 bytes for three records. The old sealed response alone used 7197448 bytes. All three reconstructed closures and diagnostic recipes matched. 450 Rust tests passed with two packaged tests ignored. Clippy clean. Both differential runs matched all 434 cases. R2642 passed 400 host suites. |
| R2648–R2653 | Region parameter escape and signature checks | Reproduced acceptance of a shadowed geometry call leaking a region and an extra argument. The new reader rejects both while accepting a safe local body. 451 Rust tests passed with two packaged tests ignored. Clippy clean. All 434 differential cases matched. R2645 passed 400 host suites. |
| R2657 | Public SC2 client catalog 96921 and region proof inventory | All 2874 editor registrations matched the client. Seven region argument positions matched the editor and SDK. Ten SDK differences elsewhere remain listed separately. Three example tests passed with clean Clippy. |
| R2654–R2656 | Native startup diagnostics, moved regions and forwarded argument transfer | 452 Rust tests passed. Two packaged tests ignored. Clippy clean. All 434 differential cases matched. Targeted region tests passed, including 100 motion restores across 736 sparse IDs. R2652 passed 400 host suites. |
| R2645 / R2672 | All 12 maps rebuilt again from untouched sources in 948.82 seconds, then rechecked with the revised verifier in 85.11 seconds | All 12 archives and TSVs matched R2626 by SHA-256. 8991 Supported, 262 Partial. No missing or added fields. Static checks only. |
| R2658–R2668 | Mixed geometry bindings | R2655 passed 400 suites. R2663 identified a duplicate export hiding the mixed region verifier behind an unrelated control verifier. The live R2668 run was interrupted by the binding change and is excluded. |
| R2669–R2672 | Separate region and control bindings and reject any duplicate PyO3 export during import | All 468 exported names unique. 452 Rust tests passed, two packaged tests ignored. Clippy clean. All 400 host suites passed and 434 comparisons matched. The frozen package checked all 12 archives. |
| R2673–R2677 | Native verification of startup region identity tables, physical ID collisions, sparse projections and all three motion hooks | 454 Rust tests passed with two packaged tests ignored. Clippy clean. All 400 host suites passed. All 434 differential cases matched. All 12 R2645 archives passed the frozen checker in 81.8 seconds with unchanged evidence and zero missing or added fields. |
| R2678–R2680 | [Catalog and mod call checks](native-catalog-check.md) against SC2 client 96921 | Four example tests and Clippy passed. All 3774 mod sites, 172011 original and 268246 packed entry script sites matched editor arity. One SDK conflict appeared in both versions of the same map. |
| R2681–R2683 | Native visual wait plans, ordered panel reconstruction and conditional fade guard | 456 Rust tests passed. Two packaged tests ignored. Clippy clean. All 400 host suites passed and 434 comparisons matched. A concurrent standalone packing test hit Windows error 5. The same test passed in the full suite and separately with isolated local storage. |
| R2684–R2688 | Rust continuation storage, deferred UI constructors and profile reads | R2687 contained no Python continuation module. 458 Rust tests passed, two packaged tests ignored. Clippy clean. All 400 host suites passed and 434 comparisons matched. Focused UI tests exercised two wait boundaries, preflight index and parent checks, cleanup and repeated loads. |
| R2689–R2692 | Native worker lowering, sound ownership, entry initialization and loop bounds | After correcting the audio template header, 459 Rust tests passed, two packaged checks ignored, Clippy clean. All 400 host suites passed and 434 outputs matched the baseline. Separate targeted checks passed. |
| R2687 and R2702 | Rebuild with the native continuation tree, then reopen with the native helper graph | All 12 archives and all 12 reports matched R2645 byte for byte. Build 965.70 seconds, separate recheck 79.82 seconds. No missing or added fields and no lost UI bindings. 9,388 wait sites, 8,991 Supported, 262 Partial, 3 ExternalSkipped, 7 LibraryWait. Static checks only. |
| R2693–R2696 | Resolve shadowing, inherited region readers, transitive event context and helper dimensions in one graph | 461 Rust tests passed, two packaged checks ignored, Clippy clean. All 400 host suites passed and 434 outputs matched the baseline. |
| R2697–R2699 | Native callback inventory, guarded prologue selection and staged multi-handle patches | 463 Rust tests passed, two packaged checks ignored, Clippy clean. All 400 host suites passed and 434 outputs matched the baseline. |
| R2703 | Compare native and legacy callback preparation on 12 original scripts in isolation | Matching helper inventory, registration order, staged source edits and worker inputs across 217 targets. Used an inert worker sink. This comparison does not execute the generated Galaxy. |
| R2704–R2706 | Rust signature resolver and guarded event admission | 464 Rust tests passed, two packaged checks ignored, Clippy clean. All 400 host suites passed and 434 outputs matched the baseline. The additional listener simulation was run separately. |
| R2707–R2713 | Public catalog comparison, event signature regression and separate packed recheck | All 2,874 signatures matched the editor, all 10 SDK conflicts and 7 region positions were checked. A deliberately changed client return type failed validation. The previous binary omitted a placed vital listener. The fix passed the 100-replacement simulation and day/night filter tests. All 12 R2687 archives rechecked in 74.66 seconds without changes in recorded evidence. |
| R2714–R2716 | Rust editor handler selection and checked source edits | 467 native tests passed, two packaged checks ignored, Clippy clean. All 400 host suites passed. All 434 differential field checks matched. |
| R2717–R2719 | Move control aliases, liveness and per-step UI bindings to Rust | 470 Rust tests passed, two packaged checks ignored, Clippy clean. All 400 host suites passed and 434 outputs matched the baseline. Separate frame and scroll checks passed. |
| R2720–R2722 | Publish verified frame owners, shared routes and UI evidence together. Reproduced a Python type error for a local and global trigger sharing one callback. The compiler now leaves the ambiguous callback under dynamic observation and reports the missing handle. | 474 Rust tests passed, 2 ignored. Clippy clean. All 400 host suites passed. Targeted registrations covered both orders and struct members. All 434 field comparisons matched. |
| R2726–R2728 | Project live unit cells and private dialog groups in the native worker pass. Check image owners on nested and multiline destruction calls. | 477 Rust tests passed, 2 ignored. Clippy clean. All 400 host suites passed and all 434 field comparisons matched. |
| R2730–R2734 | Match wait edits and detached action graphs by library and type. Tested 1,000 nested edges, duplicate IDs, shared waits, and cycles. Split new XML fixtures out of the oversized test file before rerunning discovery. | 481 Rust tests passed, 2 ignored. Clippy clean. All 401 host suites passed and all 434 field comparisons matched. In-memory cleanup matched previous removals across 11 XML inputs and removed nothing on a second pass. Star Party had no source XML. |
| R2735–R2744 | [Twelve-map comparison](expanded-r2721.md), native record dimensions and trigger ownership. The first changed-bound fixture caught an XML write before verification. R2740 corrected it and R2742 reran the full suite. | 486 Rust tests passed, 2 ignored. Clippy clean. All 402 host suites passed and all 434 field comparisons matched. R2744 verified all 12 R2721 archives with the R2742 snapshot. No field or UI losses. |
| R2745–R2747 | Carry the selected libraries and revision through script-only staging. Resolve duplicate bodies, cross-file suspension, configuration precedence and reachable cinematic effects. | 491 Rust tests passed, 2 ignored. Clippy clean. All 403 host suites passed and 434 field comparisons matched. A staged external wait emitted one reward statement. |
| R2748–R2754 | Native source coverage with Recovery, host comparison and Windows CLI packaging | 493 Rust tests and 403 host suites passed. The new archive test exposed a main thread stack overflow. A dedicated analysis thread fixed it. Basic build, inspection and removal passed on both GUI and script-only fixtures. The packaged CLI matched all 12 reference JSON reports over 8,972 functions in 117.98 s with Python disabled in the child process. All 11 original archives and the original component tree retained their file hashes. Expanded conversion and gameplay were outside this check. |
| R2755–R2759 | [Native linked audit on the twelve original maps](native-coverage-r2758.md) | 494 Rust tests, strict Clippy, 403 host suites and the separate Windows CLI packaging check passed. All twelve linked reports matched the host at `30f6a1d`, including 204,003 calls, 3,977 triggers and 1,708 uncertain targets. Total CLI time was 249.17 s. Original hashes matched. No Expanded rebuild or game session in this run. |
| R2760–R2763 | Native continuation compilation after worker preamble lowering | 495 Rust tests and 403 host suites passed. Strict Clippy passed. Waiting unit and sound references, skippable trigger state, actor and panel replay, geometry and per-instruction reads now share the native continuation program. Map-level equivalence requires the subsequent packed comparison. |
| R2764–R2768 | Entry-to-resume compilation without a Python worker pipeline | 497 Rust tests, strict Clippy and 403 host suites passed. A standalone Rust test checks that fresh execution imports the initialized unit, resume reads the parked unit and interleaving another callback leaves emitted code and bank slots unchanged. Shared UTF-16 range conversion is tested on original text containing a masked non-BMP comment. |
| R2769–R2772 | Compile library delays and standalone editor actions in one ordered Rust plan | R2769 exposed a test counting only the delay. The synchronous child has its own continuation. R2771 asserts both and checks Unicode spans, disabled starts, the owner limit and duplicate IDs. 498 Rust tests passed with strict Clippy. R2772 passed all 403 host suites in 173.3 s. |
| R2773–R2783 | Native guard edits and verification of packed editor calls and generated workers | [R2766 comparison](expanded-r2766.md) across twelve maps. 1,423 calls and 1,836 worker bodies matched. R2776 passed 403 host suites. R2782 passed 500 Rust tests and strict Clippy. R2783 rechecked all archives with argument capture validation. |
| R2784–R2787 | Recursive partitions, staged owner rollback and overlay factory emission | R2766 left two speculative UI bindings for owner 1023 when a sibling retained a live timer. R2785 discarded the group. [The regression](../src/tests/test-recursive-commit50.py) checks retry. R2786 passed 502 Rust tests and strict Clippy. R2787 passed 404 host suites including overlay simulations with 100 reloads. |
| R2788–R2792 | Native panel retirement, phase capture, screen hooks and local window factories | R2789 caught a missing parent substitution in the child cleanup template. R2790 checks distinct parent IDs, Unicode offsets and window member masks. 506 Rust tests and strict Clippy passed. R2791 passed 404 host suites. R2792 matched all 61 emitted modules from 17 isolated Python test files against R2787. |
| R2793 | [Recheck of the second 12-map build](expanded-r2766.md) | R2787 matched R2766 across 12 archive and 12 report pairs. R2793 reopened all 12 archives in 43.62 seconds with no field loss. |
| R2794–R2800 | Commit screen callbacks after dispatch validation and select overlay owners in Rust | 508 Rust tests, strict Clippy and 404 host suites passed. R2796 reproduced and fixed a stale callback on rejection. R2797 matched 61 modules. R2798 missed two review owners in packed code. After updating the AST query R2800 passed the three affected suites and matched the four UI records from all 1,836 worker bodies. |
| R2801–R2806 | Native presentation, GUI guards and editable campaign calls | The old visual pass detached the first action before reporting a collision in a second handler. The [regression](../src/tests/test-presentation-native.py) now checks an unchanged document and a successful retry. The first port passed 404 suites but reordered generated XML elements on seven inputs and changed empty reports on two. |
| R2807–R2812 | Reserve placed references together, emit in original order and route library calls from Recovery | 512 Rust tests, strict Clippy and 404 host suites passed. Compared with R2800 on twelve original inputs. All Galaxy bodies, replay code and action reports matched, with 3,343 pause guards. Eleven intermediate XML pairs were identical. In KSP the old pass edited one unreachable lighting call. After pruning 4,762 detached nodes per document both XML digests matched. A separate library pass matched all twelve scripts, XML documents and audit reports (230,286 audit lines). |
| R2813–R2820 | Staged image arrays, parent retirement, handoff and packed worker verification | R2817 passed 513 Rust tests and strict Clippy. R2818 passed 404 host suites and reproduced the Roleplaying archive and report. R2819 rejected both damaged identifiers accepted by R2809. R2820 verified all 12 R2809 archives against R2787 in 45.9 s. [Batch evidence](expanded-r2766.md). |
| R2821–R2828 | Recovery selection origins, atomic publication and packed owner checks | R2824 passed 514 Rust tests and strict Clippy. R2826 passed 404 host suites and reproduced the Zombie Fallen archive and report. R2827 checked all twelve R2809 archives. The separate R2828 regression confirmed that a missing second plan no longer publishes a partial group. [Evidence](expanded-r2766.md). |
| R2829–R2834 | Window slot emission, retained dialogs and exact preflight tokens | R2831 passed all 404 host suites. R2833 passed 515 Rust tests and strict Clippy. The opt-in packaged EXE test was skipped. R2832 matched the generated checks for all 47 reported window entries. R2834 verified 12 archived builds in 57.60 s. [Per-map breakdown and reproduction](expanded-r2766.md). |
| R2835–R2846 | Startup families, ordered factories and delayed window recovery | R2838 rejected valid phase parameters in nine suites. R2845 passed 516 Rust tests and strict Clippy after the fix. R2846 passed 404 host suites and reproduced the generated Galaxy and report hashes for 17 isolated startup cases. The new verifier rejects a split family guard previously accepted by R2831. |
| R2846–R2848 | Complete map build, then indexed control replay and guarded cursors | R2846 rebuilt all 12 maps in 881.08 seconds. All 24 output hashes matched R2809. R2847 passed 517 Rust tests and strict Clippy. R2848 passed 404 host suites and rejected a commented-out wrapper as proof of dialog lifetime. |
| R2849–R2854 | Private startup windows, stock layout geometry and label replacement | 518 Rust tests and strict Clippy passed. R2850 hit OS error 112 in the packed undo test. R2851 redirected test LOCALAPPDATA to each suite's own workspace and passed all 404 suites. R2850 reproduced three archives. R2854 independently checked all 12 R2846 archives with zero missing fields. See the [map comparison](expanded-r2766.md#startup-windows-and-control-ownership). |
| R2855–R2857 | Displaced buttons across map and worker sections | R2851 accepted a split getter identifier. R2856 rejected this, a changed arity and a clobbered key. 520 Rust tests and strict Clippy passed. Seven targeted host suites covered publication and 100-cycle rollback simulations. R2857 verified all three R2850 archives, including 34 button publications across eight families in Probes vs Zealot 2. |
| R2858–R2862 | Startup grid history, concrete parent slots and fade callbacks | R2860 dropped the last token of the pause callback and failed five targeted suites. R2861 fixed the half-open slice and passed 522 Rust tests and strict Clippy. R2862 passed all six focused host suites, including the mismatched panel index and split identifiers accepted in R2851. |
| R2862–R2865 | Packed UI graph and fresh KSP and Zealot builds | Both MPQs and reports match R2846 byte for byte. Rust rejects a changed callback signature and a new subscription hiding its trigger in parentheses. 522 Rust tests, strict Clippy and 404 host suites passed. Rechecking all 12 R2846 archives took 41.9 s. All 262 Partial entries remain, with zero missing fields. |
| R2866–R2876 | Import graph, callback signatures and retained widget projection | 526 Rust tests, strict Clippy and 404 host suites passed. R2875 rebuilt Unitazophobia in 200.70 s. Its MPQ and report match R2846, including 82 dependencies for 41 control entries. Independent R2876 verification covered twelve existing archives in 54.60 s, with no fields lost and 262 Partial remaining. |
| R2877–R2882 | Placed actor commands and batch preflight | 529 Rust tests passed, 2 ignored, strict Clippy clean and 405 host suites passed. Mercs and Escape retained identical reports and archives in R2878. The packed verifier now rejects five previously accepted mutations. In a simulated two-group restore the old code destroyed three actors before detecting a bad second recipe. The new preflight rejects the record before destruction, then handles 100 valid rollbacks. No game run. |
| R2884–R2886 | Widget evidence index | Rust indexes unresolved reads, duplicate effects and constructor metadata per source. Replayed all 12 original map scripts, comparing 1,401 evidence entries with the prior Python implementation. Four host regressions revealed native dependencies on two Python projections. Restored both views and passed the focused object registry, broadcast, shared factory, shared artwork and derived overlay suites. |
| R2887–R2889 | Packed shared window families | 533 Rust tests passed, 2 ignored. Strict Clippy and all 405 host suites passed. Three mutations accepted by R2886 now fail, including a changed argument type and an unreported validator. Compared 1,401 evidence entries again on all 12 map scripts. Rechecked all 12 R2882 archives in 57.15 seconds with no field loss or change of status. |
| R2890–R2892 | Prevent double ownership of restored cinematic actors | R2882 changed one of twelve packages. KSP 3 had both static replay and a redundant actor journal for three placements. The corrected build reproduced the previous report and MPQ exactly. A partial array fixture retained the journal. Final formatting, strict Clippy, 533 Rust tests, 405 host suites and 12 archive checks passed. Two Windows integration tests remained ignored in the standard Rust run. |
| R2893–R2899 | Verify independent startup dispatch, resolve retained dialog families and link game and editor scripts in Rust | R2894 Unitazophobia 28 → 27 Partial, KSP 3 unchanged. 405 host suites passed before linker migration. R2899 passed 539 Rust tests and strict Clippy. Two integration tests ignored. Full archive and game checks pending. |

R1935's strict equality assertion flagged the second timer comparison in a
Mercs handler. The original handler has no wait. R1936 checked all 54 bodies
against repeated application of the old operation for the same array. All
matched. A separate generated worker test with a wait checks that both
player comparisons read a single saved integer after resume.

All R1899 reports matched R1847 except the ScriptSnapshot row on 11 maps.
The corresponding MapScript output differed only in leading indentation
of parent assignments and one blank line in Zombie World. This is a source
comparison. Runtime execution, game saves and Battle.net require separate tests.

The Windows preview at `a94d42d` contains 231 project Python modules.
Matching the PyInstaller table of contents against its source snapshot gives
30,787 lines including comments and blank lines, down from 31,690 in R1906.
Compiler and analysis account for 19,658 lines, verification for 4,003 and
the wizard for 417. This excludes third-party packages, standalone tools
and the test suite. A module count or line ratio does not measure feature parity.

In Star Party, 14 helpers that cannot be expanded directly have separate
recursive entries. The main board loop has nine custom wait sites.
These figures describe the output of the full compiler. Gameplay still needs testing.

R1860 used the standalone basic build at `41d6bf8`. Eleven inputs had
editable Triggers. Star Party had only MapScript. The test checked recovery
against an independent archive reader and checked the UMS12 preloads.
Basic mode does not generate expanded checkpoint logic.

R1862, R1863 and R1864 matched every archive and TSV report digest from
R1847 with populated caches. R1864 also passed startup, map preparation and
clean export on Mining Station. A separate differential test compared 7,945
global declaration rows against the previous implementation.

R1872 exposed a stack exhaustion message specific to the packaged worker.
R1881 recognized both stack diagnostics, retried in an isolated worker, and
completed Star Party in 685.94 seconds. The 65 partial fields on that map
remained visible. R1882 and later component tests cover newer changes
than the executable used for R1881.

R1870 compared the complete JSON replies for each chunk, including local
function definitions, names and UTF-16 offsets. The Rust host embeds QuickJS.
The Python QuickJS package is still useful as an independent test reference.
No game client, editor compilation or Battle.net test is included here.

## Packaged compiler | R1847

The Windows wizard built from `4ade7b0` prepared all 12 maps in 241.36 seconds
with three workers and a populated cache. The test runner removed the Python
search paths from each build process. A separate process verified each packed
script. All 12 archive hashes and all 12 report hashes matched R1842 below.
The wizard also passed startup and clean export on Mining Station.

The wizard still bundles Python and QuickJS. This is an internal migration
build. The native modules passed 28 Rust unit tests and Clippy with warnings
treated as errors. No SC2 game or multiplayer session ran in this batch.

| Remaining family | Partial |
| --- | ---: |
| Controls and dialogs | 99 + 79 |
| Sounds, actors and cutscenes | 22 + 14 + 7 |
| Triggers and timers | 17 + 1 |
| External banks | 8 |
| Doodads, revealers, regions and pings | 6 + 4 + 2 + 2 |
| Strings | 1 |

## Rust compiler migration | R1842

R1842 was compiled from a single source snapshot at `9eb73d3`. All 12
packed maps and their TSV reports matched the SHA-256 digests of R1835.
The earlier mixed-revision baseline retained the same field identities
and statuses. No Partial field was promoted by changing the classifier.

| Map | Supported | Partial | Components after removal |
| --- | ---: | ---: | ---: |
| Star Party | 1,322 | 65 | 132 |
| Ultimate Boss Battles | 1,366 | 57 | 391 |
| Roleplaying | 1,640 | 5 | 224 |
| Mercs | 863 | 26 | 161 |
| Zombie Fallen | 732 | 18 | 67 |
| Unitazophobia | 649 | 28 | 118 |
| KSP 3 | 291 | 20 | 152 |
| Ice Baneling Escape 2 | 554 | 21 | 90 |
| Zombie World | 303 | 0 | 74 |
| Mining Station | 145 | 0 | 69 |
| StarCraft Fortress | 182 | 0 | 102 |
| Probes vs Zealot 2 | 944 | 22 | 467 |
| **Total** | **8,991** | **262** | **2,047** |

The packed checks reported zero Blocked and zero Unsupported rows. Three
ExternalSkipped entries remain outside the field total. R1842 took 243.45 seconds
with three workers and a populated cache. Rechecking the same archives with
the Rust sector reader took 83.27 seconds. Reversing the maps and comparing
every component took 120.55 seconds with two workers. These are local build
measurements. They do not measure checkpoint latency during play.

### Native checks

- Compared 2,108,600 tokens and 243,249 call sites on the original Galaxy
  scripts, including argument text, offsets and delimiter pairs.
- Compared 8,655 expanded declaration rows, 8,972 functions and 6,972
  potential wait sites with the reference implementation. A potential
  wait includes calls that may return without suspending.
- Compared 4,487 MPQ entries from the editable inputs and gameplay copies.
  The two decoders produced identical bytes for all 1,795,709,653 bytes
  examined. Encrypted entries are still rejected.
- The packaged wizard launched, prepared Mining Station and exported a
  separate clean copy. Its 69 components matched the original.
- Compiler fixtures matched 200 generated script and report pairs against
  the pre-migration baseline. Rust unit tests also cover bounded reads,
  alias cycles, ambiguous ownership, missing anchors and transitive waits.

These checks do not start SC2. They cannot establish that an arbitrary map
resumes correctly during a cutscene, purchase or wave. The remaining fields
include 99 controls and 79 dialogs. For example, two builders may replace
the same window and its per-player labels. Restoring those fields requires
the correct live instance, its anonymous siblings, constructor values,
and bindings at the checkpoint. Preserving only the last handle is insufficient.

## R1796 | Startup list windows

Roleplaying dropped from 7 to 5 Partial fields. Its chat window and list
now share a lifetime check. The compiler requires one non-yielding builder,
a single startup invocation and a known set of list operations. The packed
check accepts the original handler and continuation wrappers that both
forward to the row journal. It rejects direct native writes even when a
second call to the same list goes through the journal.

The initial archive check rejected a wrapper because its name contained
the native name. The corrected token check passed on the same archive.
All 1,645 field identities were retained and all 224 original components
matched after UMS removal. Replacing only Roleplaying in the table below
gives 8,991 Supported and 262 Partial fields on mixed revisions.
The simulated lifecycle test covers 100 reversals. In-game chat delivery
and a single-revision build of the full set remain unverified.

The packed UI builder check now indexes factory definitions, presence tests
and list operations once. On the R1778 Probes vs Zealot 2 script (666,786
tokens), the median of three calls to the verifier went from 1.62 s to
0.49 s with tokenization excluded. This measures only that verifier.

## R1778 + R1779 | Cross-map diagnostics

R1778 failed the region dispatcher check on Star Party. The table uses the
eleven successful archives from R1778 and the corrected R1779 Star Party.
Both sets passed a second packed-script inspection. The eleven archives
took 54 seconds to recheck without rebuilding. These results cover two
revisions and cannot serve as a release manifest. Both sets were compared
by field identity against R1710 and R1118. Of the original 429 Partial
fields, 165 now have supported transfers. All 8,811 originally Supported
fields remain Supported. There are also 13 additional fields since R1118.

| Map | Partial R1710 | Partial now | Fields | Matching components after removal |
| --- | ---: | ---: | ---: | ---: |
| Star Party | 67 | 65 | 1,387 | 132 |
| Ultimate Boss Battles | 59 | 57 | 1,423 | 391 |
| Roleplaying | 7 | 7 | 1,645 | 224 |
| Mercs | 27 | 26 | 889 | 161 |
| Zombie Fallen | 19 | 18 | 750 | 67 |
| Unitazophobia | 31 | 28 | 677 | 118 |
| KSP 3 | 20 | 20 | 311 | 152 |
| Ice Baneling Escape 2 | 22 | 21 | 575 | 90 |
| Zombie World | 0 | 0 | 303 | 74 |
| Mining Station | 0 | 0 | 145 | 69 |
| StarCraft Fortress | 0 | 0 | 182 | 102 |
| Probes vs Zealot 2 | 22 | 22 | 966 | 467 |
| **Total** | **274** | **264** | **9,253** | **2,047** |

The 264 remaining fields include 100 controls, 80 dialogs, 22 sounds,
17 triggers, 14 actors and 31 other fields. These counts describe field
coverage. They do not measure gameplay success or event delivery in SC2.

R1778 took 1,143 seconds with the isolated repair build running concurrently.
R1710 took 972 seconds. End-to-end acceleration remains unproven.

## R1779 | Region listeners

Star Party has 1,322 Supported and 65 Partial fields. All 1,387 keys remain.
The extended rectangle now keeps its original numeric slot in the shared
region table. An earlier build dropped the slot when transferring geometry
ownership and shifted every following key in the field dispatcher relative
to the wait dispatcher. Archive verification caught this mismatch.

The corrected archive passed an independent second verification of 42 ordered
registrations and two shape listeners. Removal reproduced all 132 original
components, including the script. This source has no Triggers component.
The two new simulations each exercised 100 repeated rollbacks, including
changes in registration count, absent bounds and new sessions. Event delivery
order in SC2 still requires a gameplay test. The trigger fields remain Partial.

On the same large source, four warm local-listener queries averaged 0.88 s
before reference filtering and 0.72 s after. Both returned the same handler,
guard, direction and source range. These measurements exclude the cold parse
and do not estimate whole-map build speed.

## R1768 | Mercs

The new assignment proof covers four distinct objective indices created by
a text factory through a single startup chain. The archive has 863 Supported
and 26 Partial fields, down from 27 Partial. All 889 field identities were
preserved. The updated packed-script verifier checked both transfers and
the readback helper. Removal matched 161 components, script and triggers.

The serializer simulation ran 100 restore cycles with swapped seats, missing
and newly created objects, and injected state and audience mismatches. This
uses simulated engine calls. In-game localization and event delivery still
require an SC2 run.

The working inventory now combines six individual builds and six R1710
archives (8,988 Supported, 265 Partial). All twelve archives and reports
matched their recorded hashes. This is a mixed-revision inventory.

## R1762 | Unitazophobia

The archive check found 649 Supported and 28 Partial fields out of 677.
Three controls changed from Partial since R1710. Two were confirmed in
R1754 and the third in R1762. Removal matched 118 original components,
including the script and triggers.

The compiler checks whether callbacks or imported functions can observe
the last created control. Inventory calls require startup-only evidence.
A trigger can retire under a zero-active check with immediate disable and
destruction. Unknown dependencies and conflicting uses still prevent proof.

Combining this result with the four builds below and seven R1710 archives
gives 8,987 Supported and 266 Partial fields. All report and archive hashes
matched their manifests. This inventory predates the widget-only relink
optimization. It does not establish in-game behavior or release readiness.

## R1736–R1752 | Targeted archive checks

The comparison uses R1710 as a common baseline. These are individual builds.
The other eight maps still use their R1710 results in the working inventory.

| Map | Build | Fields | Partial before | Partial after | Components matched on removal |
| --- | --- | ---: | ---: | ---: | ---: |
| Ice Baneling Escape 2 | R1736 | 575 | 22 | 21 | 90 |
| Star Party | R1743 | 1,387 | 67 | 66 | 132 |
| Zombie Fallen | R1747 | 750 | 19 | 18 | 67 |
| Ultimate Boss Battles | R1752 | 1,423 | 59 | 57 | 391 |

The four updated inventories and eight baseline inventories contain 8,984
Supported and 269 Partial fields. SHA-256 checks matched all twelve reports
and archives to their individual manifests. The three excluded records in
R1710 remain outside this total. A single-revision batch is still required.

Escape uses a closed set of placed regions. Star Party preserves a whole-map
revealer across extracted workers. The stricter per-function ordering check
was exercised against the captured compiler inputs after the R1743 build.

Zombie Fallen uses a CampaignLib grid allocation after publishing a button.
Its first native allocation replaces the control cursor. A shadowed function,
a conditional call or a read of the previous control in the arguments cannot
serve as evidence of replacement on every path.

The intermediate Boss build R1750 closed the indexed decline button after
the compiler verified the intervening gameplay calls. R1752 also tracks the
border image's per-player tooltip writes inside a loop. A conditional write
cannot establish the initial value for every player. The restore simulation
exercised 100 changes of handle and seat, including blank and absent tooltips.
All 23 targeted suites passed. These checks cover generated archives and
simulation. Native gameplay and multiplayer remain unverified.

## R1716 | Five-map archive check

The d68a169 build ran in 473 seconds. All 4,927 fields on Roleplaying,
Mercs, Probes vs Zealot 2, Unitazophobia and Zombie Fallen retained their
R1710 verdicts. Verification found six isolated builder checks and one
literal input recipe. Removal restored all 1,037 components in 30.5 seconds.
This snapshot predates the frame sound guard and the frontend changes below.

## R1719–R1727 | Recovery frontend measurements

The binding pass now resolves handle dimensions once per projection.
Across 780 candidate names in twelve original map scripts, the scalar,
fixed-slot and delayed-child inventories matched. Thirty iterations per
script (best of three) took 211.85 ms before and 79.83 ms after in aggregate.
This microbenchmark covers only those lookups.

Caller cursor reads must preserve the live owner route when a helper creates
a window and the caller attaches the controls. The startup anchor test caught
a regression here. The corrected route passed 100 rebuilds with seat swaps,
including a duplicate preparation pass.

Three successive comparisons checked the entire serialized `umsTree` output
on each of the twelve original scripts. The reference for the first comparison
already includes the cursor correction. Outputs matched exactly across the
reference index change, the placement index and the shared region traversal.
The latter preserves reverse sibling order and visits calls before their
destinations. Indexes are scoped to one tree.

| Source | Before (s) | After (s) |
| --- | ---: | ---: |
| Boss | 17.569 | 14.916 |
| Escape | 6.747 | 6.187 |
| Fallen | 4.510 | 4.188 |
| Fortress | 3.731 | 3.331 |
| KSP | 2.859 | 2.928 |
| Mercs | 9.822 | 8.984 |
| Party | 15.845 | 14.552 |
| Roleplay | 10.028 | 9.130 |
| Station | 0.988 | 0.856 |
| Unitazo | 11.405 | 10.751 |
| World | 1.925 | 1.989 |
| Zealot | 10.088 | 10.165 |
| Total | 95.517 | 87.977 |

These are single uncached query timings on a shared machine, excluding
cache hits on reference results and excluding packaging. Small differences
can reflect scheduling noise. The targeted runs passed 101 distinct
Python test scripts across the revisions. The last full packaged baseline
remains R1710 with 274 Partial fields. No gameplay or multiplayer claim
follows from these comparisons.

## R1710 | Playback preflight and integrated parked window

The batch snapshot included the parked window and audio preflight. It
predates the argument span rewrite, isolated window checks and parameterized
dialog projection. The current verifier also checked all twelve archives
against R1692. Report and archive hashes agreed across the manifest, audit
and round trip. All 2,047 source components matched after removing UMS,
including the absence of a Triggers entry on Star Party.

| Map | Partial R1692 | Partial R1710 | Sound references checked |
| --- | ---: | ---: | ---: |
| Star Party | 67 | 67 | 4 |
| Ultimate Boss Battles | 59 | 59 | 5 |
| Unitazophobia | 31 | 31 | 10 |
| Mercs | 27 | 27 | 1 |
| Probes vs Zealot 2 | 22 | 22 | 0 |
| Ice Baneling Escape 2 | 22 | 22 | 0 |
| KSP 3 | 20 | 20 | 0 |
| Zombie Fallen | 19 | 19 | 0 |
| Roleplaying | 8 | 7 | 2 |
| Zombie World | 0 | 0 | 0 |
| Mining Station | 0 | 0 | 0 |
| StarCraft Fortress | 0 | 0 | 0 |
| Total | 275 | 274 | 22 |

The full gate remains red. There are 8,979 Supported and 274 Partial keys
and three separately excluded external fields. Blocked and Unsupported
are both zero. No keys disappeared. The new preflight distinguishes a
missing integer from null and checks the playback record for positive
references. Untracked or expired sounds and estimated offsets still
prevent promotion of these 22 fields. No native or gameplay tests ran.

Build and first verification took 972 seconds. A separate packed audit
took 60 seconds and component round trip took 128 seconds. Independent
comparison of the call scanner against this snapshot found identical
names, positions, indices and arguments on 243,249 records in all twelve
original scripts. A synthetic key repeated in a preceding comment exposed
a real instrumentation bug. The span-based rewrite fixed that case.
One warm-token measurement on Boss reduced the table pass from 623 ms to
93 ms. This measurement excludes the other compiler and packaging passes.

## R1697 | Dialog ownership across a yield

A startup worker can yield between allocation and publication. While parked,
the wait slot owns the handle. After publication the global owns it. Rolling
back before publication must release a later global instance and restore the
invalid ID. Only a single startup writer with visibility-only consumers and
a matching staged constructor qualifies. The schema signature includes that
plan. The packed audit checks the worker, routing, presence, disposal and
postcondition.

Roleplaying retained all 1,645 keys from R1692. Only the character creation
background changed status, from Partial to Supported (8 to 7 remaining).
Build time was 279.04 seconds. The packed check and 224-component round trip
passed. The focused suite covered 18 scripts, including a 100-cycle registry
simulation. After the build the worker index was shared across candidates
and repeated initialization excluded. The real source AST, focused fixture
and packed verifier were checked again. This is a single-map result.
No native compilation, gameplay or multiplayer claim is made.

## R1692 | Marker preflight and external clock ages

The compiler snapshot at 89fe1d1 produced twelve archives. Its offline
suite passed 363/363. The first packed audit rejected Escape because it
compared the uninstrumented clock template with the instrumented script.
98f2085 checks the full transformed template and both elapsed reads.
A fresh check of the same twelve archives passed in 68.26 seconds.
The independent round trip passed for all twelve in 102.09 seconds.
Report and archive SHA-256 values match the two receipts. The later
constant-offset UI analyzer e54ca43 has separate fixture coverage only.

The three maps with tracked markers now reject malformed coordinates,
color channels, numeric properties and recipient encodings before load.
The packed audit also requires the bank preflight callback. This does
not certify finite marker generations or attached-marker lifetimes.

Escape has two additional arrays of eleven library timestamps. The AST
requires all reads to be elapsed differences and all writes to sample
the same provider clock. Restoring age relative to the new native epoch
preserves the inactivity calculation. The external clock remains Partial
because direct consumers can still observe a different elapsed value.

| Map | Partial |
| --- | ---: |
| Star Party | 67 |
| Ultimate Boss Battles | 59 |
| Unitazophobia | 31 |
| Mercs | 27 |
| Ice Baneling Escape 2 | 22 |
| Probes vs Zealot 2 | 22 |
| KSP 3 | 20 |
| Zombie Fallen | 19 |
| Roleplaying | 8 |
| Zombie World | 0 |
| Mining Station | 0 |
| StarCraft Fortress | 0 |

R1692 has 8,978 Supported and 275 Partial entries. Of the original 429
Partial entries, 154 moved to Supported. No baseline field disappeared.
The full gate still fails on 275 partial and three skipped external
bindings. These are compiler and archive results only. Native compilation,
gameplay and multiplayer have not been established for this batch.

## R1669 and R1681 | Exploratory comparison across revisions

Eleven R1669 maps passed packed checks. Star Party failed the constructor
origin check when an anonymous control needed both a fade stamp and a
delayed cursor read. The new regression reproduced the failure. Both
execution paths now read the cursor immediately after creation, before
the stamp helper. R1681 passed the unchanged verifier and a 132-component
Star Party round trip. Its original has no Triggers component.

Across these two builds, 8,976 keys were Supported and 275 Partial.
Compared with R1652, two dialogs moved to Supported, one each in Boss
and KSP. No prior keys were lost. Star Party still has 67 Partial keys.
These observations do not constitute a single-revision release check.

The staged UI emitter produced identical output for 250 fixture calls
before and after extraction. The refactor snapshot passed 362 offline
suites. The later cursor fix and lexer fast path received targeted tests.
On the packed Boss script all 1,020,319 token records matched, including
locations. Two full scans per implementation averaged 3.95 seconds before
and 3.26 seconds after. End-to-end verification timings varied under load.
No game client or multiplayer result is inferred from these checks.

## R1663 | Bounded startup families

Compiler `91be848` adds a constructor inventory for mixed control arrays.
The startup proof requires a single map-init creation, bounded writes,
matching parents and an exact replay recipe up to the first suspension.
The packed verifier checks observer calls, the creation order and each
preflight guard. A retained window also requires an exact hide helper.

KSP retained 311 fields. One difficulty window changed from Partial to
Supported, leaving 20 Partial. The archive contained six inventory checks
including the vacant fifth label. Reverse conversion matched 152 original
components, including the script and triggers. The focused simulation ran
100 corruption and repair cycles on generated preflight code. These were
not in-game reloads. The preceding 46-suite run covered the roster logic
before the extra preflight checks.

The last complete batch remains R1652. Substituting the separate Boss
and KSP results gives 275 Partial across mixed revisions. A single-revision
batch and gameplay tests remain necessary before release.

## R1652 | Startup panel identity

Compiler `25ae5ec` rebuilt all twelve maps in 700 seconds. All 359 offline
suites passed. Independent inspection verified twelve archives in 70 seconds.
Reverse conversion matched the original components in 72 seconds.

Boss retained all 1,422 fields. The recent weapons panel now has a proven
parent and a nonempty startup loop that replaces the implicit creation
cursor before the next observation. This closes one original field.
Across the twelve reports, 8,973 of 9,250 fields are Supported. The 277
Partial fields include 106 controls and 83 dialogs. No keys or UI bindings
were lost. Three external exclusions remain. The full-coverage gate failed.
152 of the original 429 Partial fields changed to Supported.

### R1655 | Separate Boss check

Compiler `b67ee3b` passed 21 targeted suites. A separate Boss rebuild
restored the attack dialog with a trailing anonymous caption. All 1,422
keys survived. The dialog changed to Supported and the new caption key
receives no credit. Boss has 59 Partial fields in this build. Archive
inspection passed and all 391 original components matched after removal.
This result is outside the twelve-map totals above. Neither check covers
in-game playback or multiplayer.

## R1638 | Early publication of decorated dialogs

Compiler `2a4fb8a` rebuilt twelve maps in 1,055 seconds. The independent
archive check passed in 92 seconds. Reverse conversion matched every
original component on all twelve maps in 113 seconds. The offline suite
passed 358/358. These checks cover generation, simulated behavior, packed
files and removal. They do not establish gameplay or network correctness.

Mercs retained all 889 fields. Two dialogs changed from Partial to Supported.
The mission ramp has an anonymous image. The skip message has a localized
caption, an explicit style and per-player visibility. Both publish their
handle before the child exists in the source. Reconstruction publishes
the handle after allocation succeeds and retires the new parent on failure.
This is valid only for a closed sequence with no intervening observation.
The caption test covers 100 failed allocations and retries.

Across the twelve reports, 8,972 of 9,250 fields are Supported. The 278
Partial fields include 107 controls and 83 dialogs. No keys or UI bindings
were lost. Three external exclusions remain outside the inventory.
The full-coverage gate failed. Of the original 429 Partial fields in R1118,
151 changed to Supported. The ten added keys receive no credit.

Subsequent commits `58682a6` and `b15fca8` refine cursor diagnostics and
subscription identity. The two field promotions above belong to R1638 only.
A native event registration can retain the same callback while an explicit
dispatch invokes it. The compiler checks the registration signature and
the callback body separately. An unknown nested call still prevents proof.

## R1628 | Trigger parameters and shared control publishers

Compiler `bb543da` rebuilt all twelve maps in 669 seconds. Independent
archive checks and reverse conversion passed on all twelve. The full
offline suite passed 356/356 after test commit `a755b99` added the new
TriggerExecute dependency and a negative shadowing case.

Of 9,250 fields, 8,970 were Supported and 280 Partial. No keys or UI
bindings were lost. The release gate remains open for 280 Partial fields
and three external exclusions. No gameplay or multiplayer verification
is claimed.

| Star Party field | Evidence |
| --- | --- |
| `gv_timer.lv_timerDialogLabel` | Registered label color and style, previously checked separately in R1624 |
| `gv_g14.lv_shotpowerbar` | Registered stock image, desaturation color sample and seat checks |
| `gv_g15.lv_frozenText` | Typed label with a seeded style and tracked fade |
| `gv_g8DialogItem` | Typed label with tracked text and fade |

The full Star Party inventory stayed at 1,387 fields. Partial fell from
71 to 67 compared with R1620. Counts on the other maps were unchanged.
Each direct dispatch is analyzed with its own trigger argument. A
publication inside a shared dispatcher requires proof across all its
callers. Missing callbacks, mutated parameters, indirect calls and
escaped handles invalidate the proof. These checks cover cursor use.
They do not certify sound playback or the exact interpolation of fades.

## R1620 and R1624 | Inherited control colors and trigger grids

At `3b265a2`, 355 offline suites passed. R1620 combines the Star Party
build from R1608 with eleven maps from R1618. The combined manifest
was independently checked against R1598. All 12 archives passed and
all original scripts and trigger files survived reverse conversion.

Of 9,250 fields, 8,966 were Supported and 284 were Partial. No fields
were lost, blocked or unsupported. The full coverage gate still fails
on Partial and three separately tracked external exclusions.
Star Party went from 72 to 71 Partial. The other eleven counts held.

Registered scalar stock controls can sample inherited colors before the
first scripted override. Capture requires a live owned slot. Preflight
checks the seat payload and the restored control is checked after layout.
The sampled mask participates in the schema signature. This covered
`gv_g15.lv_timeDialogText`. Audio action dependencies were audited against
SwarmLib and NativeLib to establish cursor use only. This does not certify
audio playback after restore.

A separate Star Party rebuild at `7b50db5` (R1624) passed archive and
round-trip checks with 70 Partial across the same 1,387 fields. The
additional label was `gv_timer.lv_timerDialogLabel`. Direct trigger
stores require a fully indexed grid with only null tests and enablement
as consumers. Dispatch through a stored handle remains outside that proof.
29 targeted suites passed at this revision. The other eleven maps were
not rebuilt at this revision. No game or multiplayer run is implied.

## R1598 delayed images, shared overlays and placed regions

Build `5a32b2e` passed 352 offline suites. The three-worker build took
913 seconds. All 12 archives passed independent checks and round-trip
comparison of the original scripts and triggers. The field inventory
remained at 9,250 with no lost UI bindings. Five fields changed from
Partial to Supported since R1586.

| Map | Partial before | Partial after | Evidence |
| --- | ---: | ---: | --- |
| Unitazophobia | 33 | 31 | Child order, parent consensus and retirement of an inferred window |
| Ice Baneling Escape 2 | 23 | 22 | Nullable reference to 30 placed regions, independent ID check before applying offsets |
| Roleplaying | 10 | 8 | Delayed window and image publication, seat remapping and position readback after layout |

The other nine maps retained their prior verdicts. Relative to R1118,
144 of 429 Partial fields have moved to Supported. There are now 8,965
Supported and 285 Partial fields, including 112 controls and 85 dialogs.
The full coverage gate still fails on these fields and three separate
external exclusions. Offline simulations and package checks do not
establish in-game continuity or multiplayer correctness.

## R1586 window families and R1587 offline tests

Build `b5d58da` has 8,960 Supported and 290 Partial fields on the same
9,250 keys as R1575. Two windows moved to Supported. No fields or UI
bindings were lost. All 349 offline suites passed. All twelve packages
passed independent archive inspection and round-trip source comparison.
The build took 838 seconds with three workers. The full coverage check
still fails on 115 controls, 86 dialogs, 89 other partial fields and
three separately excluded external fields.

* Star Party moved from 73 to 72. Two child windows reference a shared
  cooldown panel. Preflight checks both saved parent keys before changing
  the world. The simulation rejected a missing owner and a substituted
  key, then restored relative anchors and offsets across 100 rewinds.
* Unitazophobia moved from 34 to 33. A single named dialog owns seven
  child fields, including a button published to multiple player slots.
  Its retirement runs after child rebinding. A generated-code simulation
  exercised 100 rollbacks, swapped viewers, stale handles, zero and
  invalid sentinels, and repeated rollback before construction.
* The expanded actor helper checks passed a synthetic control test. No
  additional map fields are credited to that change.

These results cover generated code and archives. They do not establish
native SC2 compilation, in-game behavior or multiplayer synchronization.

## R1575 NativeLib screen buttons and R1576 offline tests

Commit `75035e6` closes one KSP 3 trigger (22 to 21 Partial).
The other eleven counts are unchanged. NativeLib can reuse a cached
button without updating the last-created handle. For a single statically
owned slot, the compiler now records logical presence and seat-specific
fade data. A rewind before creation hides the cached window. A later
checkpoint reinstalls its constructor and callback before workers resume.
The archive verifier checks registration, both callback guards and the
emitted save, preflight and restore hooks. Ambiguous owners remain outside
this proof. Fade interpolation is approximate.

All 348 offline suites passed, including 100 simulated rollbacks with
replacement handles, seat changes and damaged records. All twelve maps
built, passed independent archive inspection and round-tripped their
original sources. No previously listed fields or UI bindings disappeared.
Of 9,250 fields, 8,958 are Supported and 292 remain Partial (115 controls,
88 dialogs and 89 others). Three external fields remain excluded. The
full coverage gate still fails. No native map compilation or in-game
playthrough is claimed for this batch.

## R1571 delayed shop lists and R1572 offline tests

Commit `304979b` closes two Unitazophobia controls (36 to 34 Partial).
The other eleven counts are unchanged. The two shop lists are created
empty and updated later. Their packed writers cover 28 localized literal
inserts, one player-specific text lookup and two clears. The compiler
records placement even when the map publishes the ID before setting its
dimensions. The verifier checks the original publication independently
of the replay factory, including when both contain identical setters.

The existing per-seat bank stores the observed rows. The lookup is not
called again during rollback. The simulation used 100 replacement IDs,
swapped seats, an empty list for one viewer, a selected row for the other
and subsequent clear and insertion. Native text readback is unavailable.
The archive check compares writer operands and audience. Neither this
comparison nor simulated text equality proves the rendered text in SC2.

All 347 offline suites passed. Twelve packaged scripts passed independent
inspection and source round trips with no missing fields or lost UI
bindings. Of 9,250 inventoried fields, 8,957 are Supported and 293 remain
Partial (115 controls, 88 dialogs and 90 other fields). Three excluded
external fields remain outside that total. The full coverage gate fails.

## R1563 conditional images and R1564 offline tests

Commit `3cb1dfd` brings Star Party from 74 to 73 Partial. The other
eleven maps retain their counts. One existing dialog now has a reconstruction
route. Four new image slots record mutually exclusive branches and do not
count toward the 134 original fields closed since R1118.

The AST query isolates eligible callbacks. Original and replayed image
constructors use the same published dialog. A resumed worker selects its
child by ownership without evaluating the choice again. Preflight rejects
conflicting branches. The archive comparison accepts a migrated writer only
with its original packed assignment, a checked parent and complete child
routes. Tests include 100 simulated rollbacks, an unrelated dynamic callback
in either order, mismatched parents and conflicting records.

Registered dialog builders also recreate hidden windows. The editor round
trip for the changed mod checked 439 GUI bodies with zero differences.
R1564 passed 346 offline suites. Independent verification and source round
trips passed for all twelve archives. There were no missing fields or lost
UI bindings. Of 9,250 fields, 8,955 are Supported and 295 remain Partial,
including 117 controls and 88 dialogs. Three excluded external fields are
tracked separately. Full coverage still fails. These checks do not establish
in-game playback, multiplayer behavior or campaign completion.

## R1548 fixed-region vision sources and R1549 offline tests

Commit `226f3f4` reduces Partial from 300 to 296. KSP moved from 24
to 22, Mercs from 30 to 29 and Unitazophobia from 37 to 36. The other
nine counts were unchanged. All four fields have a single editor region
identity and a restricted set of observations. Recovery checks the author
AST before continuation lowering and compares native call counts after it.

The runtime records the handle before a registered destroy. Capture
accepts a stale reference only when the matching cell witnessed its
retirement. A live slot takes precedence. Validation rejects a substituted
region before world mutation, and load clears the retirement witnesses.
The simulation exercised 100 repeated rollbacks, slot reuse, owner mapping,
an unregistered source and a substituted region. Terrain exploration still
requires game testing.

All 12 packed archives passed independent verification and source
roundtrip. All 345 offline suites passed. Against R1118, 133 of 429
Partial fields moved to Supported, with no lost fields or UI bindings.
The inventory contains 8,950 Supported and 296 Partial fields. Three
external exclusions remain. The full coverage gate is still open.

Follow-up `f1c7d0f` adds guards for empty fields. The separate R1550
KSP archive passed verification after reconciling three existing Unused
declarations with the zero-count codec. They remain Unused and receive
no coverage credit. Both vision simulations passed on the follow-up.
The twelve-map figures above refer to R1548.

## R1542 sparse vision references and R1543 offline tests

Commit `1dda527` checks the ordered sparse reference set against the
restored handles. All 14 generated field transfers in six packed scripts
include the extra scan. A stronger route requires direct creation from
unique editor region names, no lending of those lookups to other functions,
a matching cursor assignment and immediate clearing after destruction.

StarCraft Fortress qualified with 30 creation sites in one 12 × 1,700
array. The compiler now rejects an unregistered live reference during
capture and a whole-map recipe in a placed-only slot before mutation.
The simulation ran 100 rounds of slot reuse, owner remapping and repeated
loading. It also injected a foreign recipe and an untracked handle.
The enabled flag is checked against the UMS journal. The SDK has no
revealer enabled getter. Terrain exploration remains estimated and
requires separate in-game verification.

The 12-map rebuild took 359 seconds. All 343 offline suites, archive
inspections and source round trips passed. Fortress went from one Partial
to zero. No other field changed status and no UI binding was lost.
The gate still reports 300 Partial and three external exclusions.
8,946 of 9,246 fields are Supported. 129 of the original 429 Partial
fields have been resolved. No new gameplay evidence was collected.

## R1540 full rebuild and R1539 offline tests

Commit `075778b` adds post-layout identity checks for selected dialog
pages. The analyzer follows assignments into integer arrays and audits
each use. A verified reference must resolve to the complete set of saved
slots. A new duplicate, missing peer, wrong live slot or changed empty
sentinel fails readback. The reference certificate covers identity at the
recorded script indices. Each owning window has its own coverage status.
The isolated tests exercised changed IDs and duplicate links across
100 cycles, including rollback after another selection.

The 12-map rebuild took 956 seconds with three workers. All 341 offline
suites passed. Independent inspection of 12 archives and source round trips
passed. Compared with R1531, three background image families and two page
references in Zombie Fallen moved from Partial to Supported. There were
no lost fields or UI bindings. No new gameplay evidence was collected.

| Metric | R1540 |
| --- | ---: |
| Supported | 8,945 |
| Partial | 301 |
| Controls and dialogs still Partial | 117 + 89 |
| Blocked or Unsupported | 0 |
| Original Partial fields resolved since R1118 | 128 of 429 |
| External exclusions tracked separately | 3 |

The full release gate still fails. Script coverage alone cannot establish
gameplay correctness or multiplayer seat migration.

## R1536 paired factory cursors and R1537 offline tests

Zombie Fallen went from 24 to 21 Partial in a focused build. Three
background image families now use the projected control journal. One
helper creates both the dialog and its first child. Two adjacent caller
assignments publish the control and dialog cursors. The AST links them
only when the child indices determine the parent cell and there is no
intervening action. The trace retains the helper name, resolves the
native child constructor per call and checks later mutations independently.
The talent background still tracks both desaturation setters.

Packed verification and the 67-component round trip passed. All 341
offline suites passed. An isolated simulation ran 100 cycles of removing
parents, recreating sparse children, loading twice and removing a later
child. It used the emitted allocation logic and a simulated texture store.
Parent layouts and page aliases remain Partial. The last full batch
remains R1531. No gameplay or rendering result is implied.

## R1531 full rebuild and R1532 offline tests

Commit `40c68f9` built all 12 archives in 668 seconds with three workers.
Independent inspection passed for all 12. Reversing the transformation
preserved the source components, including the original presence or absence
of Triggers. All 340 offline suites passed. These checks cover packaged
code and simulations. They do not establish native or in-game behavior.

Compared with R1518, two native panels in Ultimate Boss Battles and the
achievement progress bar in Probes vs Zealot 2 moved to Supported.
The panel proof requires a fixed parent, a single startup registration,
a known factory, bounded use of the temporary alias and takeover of the
last-created cursor. Snapshot checks validate presence, type and player
geometry. The archive verifier checks the three phases and their ordering.
The Star Party grid boundary remains Partial.

| Metric | R1531 |
| --- | ---: |
| Supported | 8,940 |
| Partial | 306 |
| Controls and dialogs still Partial | 120 + 91 |
| Blocked or Unsupported | 0 |
| Original Partial fields resolved since R1118 | 123 of 429 |
| External exclusions tracked separately | 3 |

The full release gate remains closed. No lost fields or UI bindings were
reported. The remaining 306 fields and the three external exclusions still
require investigation.

## R1527 scalar progress bars and R1528 offline tests

Probes vs Zealot 2 went from 23 to 22 Partial. Only
`gv_progressBarAchievements` changed status. The new scalar route requires
an identified window builder, one native constructor, complete range
initialization for all seats, known geometry and no unresolved calls or
events. The verifier checks the packed binding, range validation and
readback. An explicit visibility setter before publication no longer
breaks this proof.

Independent inspection passed. Removal recovered all 467 original
components including Triggers and MapScript.galaxy. The runtime simulation
changed the control ID and swapped seats for 100 restores in each
visibility direction, including zero progress. All 339 offline suites
passed in 223.74 seconds. No in-game result is claimed.

The latest individual builds give 308 Partial when substituting R1527
for Zealot in R1518. The last single-revision batch remains R1518 at 309.

## R1521 and R1523 focused Star Party checks

At `3776bd1`, shared region preflight builds temporary region shapes and
compares their exact engine bounds with saved values before publishing
references or registering listeners. A failing reproduction previously
accepted four arbitrary words or a different valid-looking coordinate.
The corrected simulation rejected both before publication and passed
100 cycles including failed allocation and sparse arrays. The packed
R1521 map contains three batches covering seven handlers. Engine callback
delivery order remains unverified.

Star Party requests a placed ID absent from its Regions manifest, but
also assigns three constructed rectangles to the same field. R1523
preserved all three assignments in the executable include, alongside
the three known placed IDs. The new route records realized rectangles,
rebuilds them by value and renews the witness on restore. A foreign
non-null handle with identical bounds failed the simulation. A missing
lookup that returns null retains ordinary null handling. UMS never calls
the missing lookup to infer its result. Camera bounds, exploration and
revealer side effects still require independent verification.

Both focused archives passed independent inspection. Reverse conversion
matched all 132 components, including MapScript.galaxy. The original has
no separate Triggers component. Star Party remains at 74 Partial.
The R1523 build preceded a helper extraction and tighter collision
check. At `0b1fcf1`, all 339 offline suites passed in 216.59 seconds.
No new full map batch or in-game run is included in these results.

## R1518 full batch at `08ab235` and R1520 focused follow-up at `4e7d47e`

All 12 maps built in 955 seconds with three workers. Independent
inspection verified all 12 archives. Removing UMS recovered the original
scripts and triggers on every map. All 339 offline suites passed.
The comparison with R1511 showed no lost fields or status changes.
Of 9,246 fields, 8,937 are Supported and 309 Partial, including 214 UI
fields. Three external exclusions remain separate. Full coverage still
fails. No in-game, multiplayer or native editor results are inferred.

Seven publication sites in KSP 3 write six grid fields. Two fields
reuse the row index across pages. Keeping just the current array value
loses earlier live controls. The new history stores each publication
under a slot and ordinal, checks its panel or window grouping and uses
the existing grid codec for previous entries. Synthetic tests exercised
100 reloads with reassigned seats and control IDs, stale aliases, missing
parents, split and merged windows and corrupted history counts.

R1520 rebuilt KSP 3 only. Both independent inspection and the 152-component
round trip passed. The focused AST test passed. Compared with R1518, the
analysis found four more field/property pairs through the implicit cursor:
position, image and image type on a list frame, and color on page buttons.
The cursor scan stops at branches and opaque calls. This evidence does
not prove complete property or event replay. KSP 3 remains at 24 Partial.

## R1514 startup grid integrity at `404c4dd`

The R1511 reports identified six library array fields using the compact
grid route, all in KSP 3. The focused KSP rebuild emitted all six
typed startup records. Independent archive inspection passed and the
152-component round trip preserved the script and triggers. All 339
offline suites passed. No other map was rebuilt in this focused run.

The grid now records zero, invalid, live standard and live nonstandard
slots separately. Preflight checks the live type, occupancy, seat mask
and compact rows. Standard compact controls also compare restored flags
for mapped seats. The KSP binding signature changed from
`60b148ad6b5e19be` to `ba058b504366be2e`. Prior snapshots require
the corresponding older map build.

The six fields remain Partial. A type match cannot establish that a
reused handle belongs to the right panel. Rebuilding missing panels,
including cells overwritten in nested loops, still requires constructor
and ownership evidence. No in-game testing was performed in this run.

## R1511 startup scroll windows at `d1e322d`

All 12 maps built in 829 seconds. The independent archive checks and
source round trips passed on all 12 maps. All 338 offline suites passed
after a comment-only change at `0a173c1` to avoid a spurious dependency
in the worker bundle symbol test.

Mercs moved from 31 to 30 Partial fields. The intro window has a single
blocking dispatcher from a map initialization callback. Its generated
label now starts with an invalid control ID. The compiler joins the
window and label to the same lifetime checks, including retirement
when loading a snapshot taken before the intro. The packed verifier
matches the worker call, frame, initial sentinel and child binding.
The ability-driven outro remains Partial because the dispatcher can
run again. The other 11 maps retained their counts.

Of 9,246 fields, 8,937 are Supported and 309 are Partial. No fields
were lost, blocked or classified Unsupported. Three external omissions
remain separate. Full coverage still fails. This batch did not include
in-game or multiplayer testing.

## R1507 private worker bindings at `17e9d3b`, inspected with `0361253`

All 12 maps built in 875 seconds. Independent archive verification and
source round trips passed for all 12. The 338 offline suites passed.
The strengthened worker receipt test also passed separately.

Star Party moved from 75 to 74 Partial fields. Its
`gv_minigamePicker.lv_minigameFlash[i0]` family now carries the private
worker's fade operation into the typed registry. If a saved cell is
missing or belongs to another generation, the parent replays its
constructor in original layer order before worker references are rebound.
Fade interpolation remains approximate. A generated-loop simulation
exercised 100 stale or missing cells and repeated loads. The verifier
rejected missing receipts and a shortened parent scan.

The other 11 maps retained their counts. Of 9,246 fields, 8,936 are
Supported and 310 are Partial, including 123 controls and 92 dialogs.
No fields were lost, blocked or classified Unsupported. Three external
omissions remain separate. Full coverage still fails. These checks do
not establish in-game behavior or multiplayer synchronization.

## R1503 UI batch at `43cdc58`, inspected with `cd8e4b3`

All 12 archives passed independent packed-script and source round-trip
checks. Of 9,246 inventoried fields, 8,935 are Supported and 311 are
Partial. Three external omissions remain separate. The full coverage
gate still fails. No field was lost, blocked or classified Unsupported.

| Map | Partial R1493 | Partial R1503 | New checks |
| --- | ---: | ---: | --- |
| Ultimate Boss Battles | 64 | 63 | Projected image slots and anonymous label order |
| Zombie Fallen | 26 | 24 | Event-local tint and post-layout selection readback |
| Probes vs Zealot 2 | 25 | 23 | Stock button image mode for each remapped seat |
| Star Party | 77 | 75 | Independent background and row caption construction |
| Other eight maps | 126 | 126 | No field status changes |

The first comparison stopped on a missing DirectClaim48 report row. The
Star Party background gained a scalar factory. Its original keyed writer
remained in the archive. The comparison now records this transition
separately and both archive gates require the old writer check to pass.
An independent inspection against R1499 verified that assignment before
promotion of the pending manifest. There were no unexplained UI losses.

The app and compiler passed 337 offline suites. The subsequent comparison
change passed targeted migration, report and batch tests. These checks do
not establish in-game behavior. In particular, the Star Party flash
worker still depends on parent reconstruction. The independent child
repair remains open.

## R1493 visibility batch at `8b5a36b`, inspected with `6ffb3f0`

The Recovery AST selects direct [area reveals](https://mapster.talv.space/galaxy/reference/vis-reveal-area)
with a literal false cliff flag and identifiable geometry. The runtime
uses private [revealers](https://mapster.talv.space/galaxy/reference/vis-revealer-create)
and keeps the map's last-created handle separate. Zero duration is
permanent. Positive durations use a shared 1/16-second game clock.
Stored deadlines are relative and pause during checkpoint operations.
Maps using this route change their scenario signature under UMS12.

| Packed map | Managed calls | Native cliff checks |
| --- | ---: | ---: |
| Boss | 1 | 0 |
| Escape | 1 | 0 |
| Fallen | 5 | 0 |
| Mercs | 7 | 0 |
| Unitazo | 4 | 0 |
| World | 23 | 2 |
| Zealot | 10 | 1 |
| Total | 51 | 3 |

All 334 offline suites passed. The scheduler simulation ran 100 restores
with seat remapping, future source removal, timer expiry and slot reuse.
Damaged deadlines were rejected before replacing the current sources.
The isolated Editor1496 test mod passed save/reopen and native library
generation with the emitted scheduler present exactly once. Editor1495
failed due to incomplete generated output before XML indentation was fixed.

The 12-map build took 897.54 seconds. Independent inspection took 58.01
seconds, including a separate audit of managed and native calls. Source
round trips passed in 82.79 seconds. Field statuses are unchanged from
R1491 (8,928 Supported, 318 Partial and three external exclusions).

These checks do not prove in-game visibility equivalence. The new route
does not reconstruct native cliff-aware reveals, and playable bounds are
rectangular approximations. The engine's explored terrain history is
sampled separately. All eleven partially supported revealer fields remain
open until that behavior can be verified.

## R1491 full batch at `597ee61`

The Recovery cursor pass now follows typed constructor wrappers through
their parameter bindings. It also checks native data operations against
matching SDK and editor declarations. Proofs retain external symbol
dependencies. A call allowed in the forward analysis is never copied into
the replay just because it preserves the cursor.

Compared with R1487, two fields acquired complete compiler routes.

| Map | Field | Evidence | Partial before / after |
| --- | --- | --- | --- |
| Ultimate Boss Battles | `gv_items.lv_inventroyOpenButton` | Projected control, window factory, player flags, placement, property journal and declared click routes | 65 / 64 |
| Probes vs Zealot 2 | `gv_progressBarPercent` | Label under `gv_profileDialogWorkArea`, owner check, type, placement, visibility and text journal | 26 / 25 |

The other ten maps had no field status changes. Localized text is checked
for payload presence only. Fade interpolation remains approximate.

- 333 offline suites passed. Negative cases include shadowed dependencies,
  conditional construction, invalid arity, recursion and unknown clocks.
- 12 maps built in 620.95 seconds. All 12 archives passed independent
  inspection in 53.13 seconds and source round trips in 82.95 seconds.
- 8,928 Supported, 318 Partial (130 controls, 93 dialogs, 95 other fields).
  No lost fields, Blocked or Unsupported entries. Three external exclusions
  remain. The full coverage gate fails. No gameplay or native compilation
  results are inferred from this batch.

## R1487 full batch at `6533c15`

The first attempt (R1484) failed on Star Party. A companion worker creates
a control under an existing dialog without constructing the dialog itself.
The corrected binding check validates the child publication independently.
The regression fixture exercises both the live path and the resumed path.

Phased controls now retain a live handle and generation stamp per execution.
At save time the worker samples the pinned instance under the dense bank
frame key. Engine IDs stay local. The loader stages each record by restored
slot before bank release. The Star Party archive contains eight capture,
stage and resume routes and 34 live or resumed pin sites. Its wait schema
changed from `4ea85f6f3e6ea2f6` (R1480) to `c1d342131c6c0217`.
The bank namespace remains UMS12.

- 332 offline suites passed. The two-worker simulation covered 100 cycles
  with sparse slots, reversed resume order and generation invalidation.
- 12 maps built in 577.84 seconds. Independent inspection passed for all
  archives in 53.70 seconds and source round trips passed in 82.45 seconds.
- No field changes against R1476. Of 9,246 reported fields, 8,926 are
  Supported and 320 Partial, including 132 controls and 93 dialogs.
  Three external exclusions remain. The full coverage gate still fails.

Frame isolation alone does not establish correct window creation order,
companion pairing or retirement of earlier simultaneous owners. These
checks do not cover the native editor compiler or live SC2 gameplay.

## R1480 focused check at `2f04331`

R1476 was the previous complete twelve-map comparison. Star Party was
the only archive in that batch with a phased dialog projection. The new
worker reads the per-seat UI payload while the selected or rescue bank is
still available. After reconstruction it checks the parent, generation,
phase and kind before applying flags, size, tint, desaturation, rotation,
artwork, caption, tooltip and remaining fade. A separate empty marker
authorizes retirement only for a family saved with invalid handles.
Older banks without the marker cannot authorize deletion.

- The Star Party build took 143.23 seconds. Independent inspection found
  eight projected slots in two families, 304 workers and no blocked or
  unsupported entries. All 132 original components matched after removal.
  The source contained a Galaxy script and no GUI Triggers component.
- 332 offline suites passed. Tests include 100 cycles after releasing the
  bank and 100 empty-family rollbacks, reused IDs, remapped seats, zero
  rotation, empty strings, malformed state and modified packed routes.
- Star Party remains at 77 partial fields. Repeated concurrent invocations
  can share a global. Ambiguous owners do not receive each other's samples.
  Ordering across independently resumed workers and the first unknown fade
  sample remain unverified. No new in-game or multiplayer results.

## R1476 full batch at `aeabd28`

A button can be assigned to an array before a conditional setter reads
the implicit last-created handle. Recovery now checks the predicates,
including nested read-only helpers, and the continuation through the loop.
The setter enters the site's possible writes without becoming a default
for every slot. Recursion, unknown calls, unverified sibling references
and intervening allocations prevent this proof.

Probes vs Zealot 2 moved from 27 to 26 partial fields. Only the vote
button array changed status. Tests cover a conditional write in a loop,
an observable cursor on the back edge and conflicting external symbols.

- All 330 offline suites passed. All 12 archives built in 553.60 seconds.
  Independent inspection took 53.85 seconds and source round trips took
  83.29 seconds. Both checks passed on all 12 archives.
- 8,926 supported and 320 partial fields. No lost fields or regressions
  against R1470. Three external exclusions remain tracked separately.
- 109 of 429 original partial fields now pass static checks. Full coverage
  still fails. No new in-game or multiplayer results.

## R1470 full batch at `bbac948`

Repeated image factories can overwrite the last named dialog and image
while older instances remain visible. The compiler now journals each
proven pair before publication and replays generations in creation order
across scalar and indexed slots. This path requires exclusive ownership,
adjacent matching assignments and at most 64 total slots. Other shapes
keep their existing coverage. Fade interpolation remains approximate.

KSP moved from 28 to 24 partial fields. Both dialogs and both image
controls passed packed verification. The other eleven totals were unchanged.
The verifier checks constructor fingerprints, publication sites, array
bounds, phase hooks and coverage claims. Tests include 100 divergent
rollback cycles and rejection of altered selectors and missing steps.

- 329 offline suites passed. All 12 archives built in 245.79 seconds,
  passed independent inspection and round-tripped to source.
- 8,925 supported and 321 partial fields. No lost fields or regressions
  against R1465. Three external exclusions remain tracked separately.
- 108 of the original 429 partial fields now pass static checks. Full
  coverage still fails. No new in-game or multiplayer results.

## R1465 full batch at `1201272`

Multiple revealers can share a dynamic area. The vision registry now
preserves that identity across slot reuse and reload. Distinct shapes with
identical bounds remain distinct. A placed ID with a changed region handle
requires a new emitter. Older UMS12 banks without link data keep their
independent shapes. Link counts, backward references, geometry and types
are validated before committing replacements.

All 328 offline suites passed, including 100 simulated cycles for each
dynamic shape. All 12 maps built in 346.47 seconds. Independent archive
inspection took 52.81 seconds and source round trips took 81.92 seconds.
The link writer, preflight and staged reader were present in all nine
archives with vision tracking. No field status changed from R1462.

Exploration sampling and actual engine visibility still need in-game
validation. All 11 revealer fields remain Partial. The full coverage
gate fails with 325 Partial fields and three external exclusions.

## R1462 full batch at `f8557f0`

The stock image sampler captures tint before the first scripted change.
Projected builder slots use the same per-seat Raw48 preflight and mapped
readback as standalone controls. The verifier checks the sampler body and
all three call sites. Synthetic tests cover zero values, replacement IDs,
swapped seats, unsupported templates and missing property flags.

Boss went from 66 to 65 Partial fields. Only `gv_terraDialogItem[i0]`
changed status. Its parent dialog still requires a separate lifetime proof.
Totals across 12 maps are 8,921 Supported and 325 Partial. Three external
exclusions remain. The full coverage gate fails.

All 328 offline suites passed. Builds took 244.93 seconds, independent
archive checks took 55.20 seconds and source round trips took 83.05 seconds.
All 12 reports matched their archives. This is static and simulated
evidence. The in-game tint getter still needs native validation.

## R1458 full batch at `868ab1c`

Edit box analysis can now follow a helper through a wait while retaining
the registered per-player value codec. A missing initial value, unknown
call, escaped handle or ambiguous external dependency still prevents
certification. SDK-checked floating text operations have a separate
cursor. Their arguments and the rest of the callback are still checked.

Both R1455 and R1458 passed 327 offline suites and built all 12 maps.
R1458 took 591.34 seconds to build, 52.72 seconds to inspect all packed
archives and 80.90 seconds to check source round trips. No field status
changed from R1446. The release gate still fails with 326 Partial fields
(136 controls, 95 dialogs and 95 other fields) and three external exclusions.
The two new proofs have synthetic coverage only. No in-game result is
inferred from archive verification.

## R1446 full batch at `2c377de`

All 327 offline suites passed. Building 12 maps took 857.73 seconds.
The independent archive inspection took 54.36 seconds. Source round
trips took 82.19 seconds. The manifest matched all 12 reports and
packed files. No field or UI route was lost relative to R1437.

Unitazophobia dropped from 40 to 37 Partial fields. Three button arrays
now combine the allocation site with the control flow analysis and a
separate startup dependency proof. Owner checks run during capture,
preflight and preparation. The packed verifier rejected 12 mutations
across the three families, including a different parent in each phase
and missing library dependencies. Star Party now resolves the parent
of a credits label, but the control type remains unverified.

All other map counts matched R1437. The baseline now has 103 resolved
fields out of 429. Of 9,246 tracked fields, 8,920 are Supported. The
release check still fails on 326 Partial fields (136 controls, 95
dialogs and 95 others) and three external exclusions. No in-game
session was verified in this batch.

## R1437 full batch at `63fa568`

All 327 offline suites passed. Builds of all 12 maps took 639.61 seconds.
Independent inspection of the 12 archives took 54.94 seconds and the
source round trip took 82.37 seconds. Archive and report hashes matched
the manifest. No lost field, missing UI route or coverage regression
was found against R1429. No game session was tested.

Two fields in Ultimate Boss Battles moved from Partial to Supported.
The hero button grid has two indexed click handlers and the loot
acceptance buttons have one. Conditional setters now contribute their
combined writes without turning optional values into defaults. The
existing window and seat checks apply to both families. Localized text
is checked for payload presence only. In the hero decoration array,
nine publications are now recognized, up from six. Three reads remain
unresolved, so that array is still Partial.

Boss dropped from 68 to 66. Other map counts match R1429. Of 9,246
tracked fields, 8,917 are Supported. The strict release check still
fails on 329 Partial fields (139 controls, 95 dialogs and 95 others)
and three external library exclusions. Exactly 100 of the original
429 Partial fields have changed to Supported.

## R1429 full batch at `722f9f1`

All 12 builds completed in 686.30 seconds. Independent inspection of
all 12 archives took 55.16 seconds. The source round trip took 84.47
seconds. The manifest matches both checks and the coverage comparison.
All 327 offline suites passed. No in-game result is claimed.

Only one tracked field changed status since R1417. In Probes vs Zealot 2,
`gv_chooseHelpSideDialog` now uses the recurring window history with
three named buttons. Comparing a handle with the invalid dialog sentinel
observes presence. The analyzer separately checks ownership, creation
sites and all other uses. The packed verifier checks the presence test,
publication, generation history and ordered children. Mutation tests
rejected a comparison with another handle and a foreign publication.
Scrolling wait validation now requires a child marker only when the
corresponding control saves one.

| Map | R1118 Partial | R1429 Partial |
| --- | ---: | ---: |
| Star Party | 100 | 77 |
| Ultimate Boss Battles | 82 | 68 |
| Roleplaying | 12 | 10 |
| Mercs | 34 | 31 |
| Zombie Fallen | 35 | 26 |
| Unitazophobia | 54 | 40 |
| KSP 3 | 34 | 28 |
| Ice Baneling Escape 2 | 24 | 23 |
| Zombie World | 0 | 0 |
| Mining Station | 2 | 0 |
| StarCraft Fortress | 1 | 1 |
| Probes vs Zealot 2 | 51 | 27 |
| **Total** | **429** | **331** |

Coverage is 8,915 Supported out of 9,246 tracked fields. No lost field
or UI route was found. The strict release check remains open for 141
controls, 95 dialogs, 95 other fields and three separate library
exclusions. Keep the pre-release unpublished.

## R1417 full batch at `335eed5`

All 12 builds completed in 910.26 seconds. Independent archive inspection
took 101.81 seconds and the source round trip took 107.61 seconds.
The report and archive digests match the manifest. There were 8,914
Supported fields out of 9,246, including two new scrolling label fields
in Mercs. The original 429 Partial fields still split into 97 resolved
and 332 open. Three external exclusions remain separate.

The compiler now identifies scrolling label creation and wait boundaries
through the Recovery tree. It binds a private field before worker lowering
and restores the control through its parent and child constructors.
Changing the saved instruction metadata or removing the builder route
was rejected when checking the packed Mercs script. Neither enclosing
window is fully verified. A separate simulation ran 100 rollback cycles
with changed handles and seat assignments. These are offline checks.

## R1406 full batch at `934d4ff`

All 12 builds and packed checks passed in 418.72 seconds. Relative to
R1118, 97 of 429 Partial fields have been resolved. The strict check
still reports 332 Partial and three separate library exclusions. There
are 8,912 Supported fields out of 9,244. No lost field, lost UI route
or Supported regression was observed.

- Mercs dropped from 32 to 31 and Probes vs Zealot 2 from 29 to 28.
  The parent slot of a buff image or label now follows its local player
  index through stock decorations. Index writes and unknown calls prevent
  the projection. The generated owner checks and stock reconstruction
  paths cover both controls. Localized text is checked for payload
  presence only.
- The other ten counts did not change. The Star Party leaderboard
  already had a template reconstruction path. Its packed Galaxy was
  byte-identical to R1400.
- The scrolling label pass now checks loop headers and position targets
  in Recovery syntax. The two Mercs loops still compile identically to
  the R1403 focused build. A stored numeric label ID does not prove
  identity after a cold load. Both dialogs remain Partial.

The two changes passed focused batches of 53 and seven suites respectively.
This batch did not include a live playthrough. Release remains on hold.

## R1400 publication checks at `c73f36a`

The 12-map batch and packed checks took 558.81 seconds. All 334 Partial
fields and three external exclusions remain open. No prior field or UI
mechanism was lost. The 34 focused test suites passed.

Four control fields gained five observed assignment sites. Boss now checks
the parent of surviving portrait controls and recognizes two additional
hero-selection assignments. Mercs and Probes vs Zealot 2 now have typed
constructor evidence for their buff controls. Reading through setter
arguments establishes handle identity only. It does not authorize replay
of a catalog lookup, or prove that a destroyed control can be rebuilt.
No in-game behavior was verified in this batch.

## R1395 full batch at `5ad72e0`

**Release held.** Of the 429 original Partial fields, 95 now pass the
static checks. Of the 334 remaining, 143 are controls and 96 are dialogs.
Three external fields are tracked separately. Four newly discovered fields
do not count toward the 95. In total 8,910 of 9,244 fields are Supported.

| Map | Partial R1118 | Partial R1386 | Partial R1395 | Resolved since R1118 |
| --- | ---: | ---: | ---: | ---: |
| Star Party | 100 | 77 | 77 | 23 |
| Ultimate Boss Battles | 82 | 68 | 68 | 14 |
| Unitazophobia | 54 | 41 | 40 | 14 |
| Probes vs Zealot 2 | 51 | 29 | 29 | 22 |
| Zombie Fallen | 35 | 26 | 26 | 9 |
| Mercs | 34 | 32 | 32 | 2 |
| KSP 3 | 34 | 30 | 28 | 6 |
| Ice Baneling Escape 2 | 24 | 23 | 23 | 1 |
| Roleplaying | 12 | 10 | 10 | 2 |
| Mining Station | 2 | 0 | 0 | 2 |
| StarCraft Fortress | 1 | 1 | 1 | 0 |
| Zombie World | 0 | 0 | 0 | 0 |
| Total | 429 | 337 | 334 | 95 |

### Changes since R1386

- Three controls gained complete static coverage. The KSP 3 Discord and
  YouTube panels use their startup script to establish initial visibility,
  placement and fade state. Unitazophobia's screen effect uses an explicit
  visibility default in a local layout. The compiler checks the control
  origin and the startup path before applying either strategy.
- The panel tests simulated 300 rollbacks across three initial states.
  They exercised remapped player slots, replacement handles, subsequent
  writes and missing bank fields.
- In Star Party the old replay code sorted five trigger factories by name.
  The new code uses the order of the original startup calls. In the packed
  script, all seven factories across three groups and all 42 region
  subscriptions matched the authored sequences. The seven trigger fields
  remain Partial pending evidence of engine delivery after a load.

### Batch evidence

| Check | Result |
| --- | --- |
| Build and initial packed inspection, three workers | 12/12 in 878.78 seconds |
| Reinspect immutable archives against R1386 | 12/12 in 60.28 seconds |
| Export clean maps and compare extracted components | 12/12 in 89.30 seconds |
| Python and Node.js suites, two workers | 324/324 in 385.85 seconds |
| Strict coverage check against R1118 | Failed on 334 Partial and 3 external exclusions |

No field keys or UI mechanisms were lost. The comparison found no
Supported regressions, Blocked, Unsupported or Unstable verdicts.
All 2,047 original components matched byte for byte, including 12 scripts
and 11 GUI trigger files. These checks cover source, simulation and
packaged output. No offline or multiplayer playthrough was verified.

## R1386 full batch at `a83092f`

**Release held.** Of 429 original Partial fields, 92 now have complete
static evidence and 337 remain Partial. The three external exclusions
documented in R1350 are still open. The count of 8,907 Supported fields
out of 9,244 measures compiler coverage only.

| Map | Partial R1118 | Partial R1350 | Partial R1386 | Resolved since R1118 |
| --- | ---: | ---: | ---: | ---: |
| Star Party | 100 | 78 | 77 | 23 |
| Ultimate Boss Battles | 82 | 69 | 68 | 14 |
| Unitazophobia | 54 | 41 | 41 | 13 |
| Probes vs Zealot 2 | 51 | 29 | 29 | 22 |
| Zombie Fallen | 35 | 26 | 26 | 9 |
| Mercs | 34 | 32 | 32 | 2 |
| KSP 3 | 34 | 30 | 30 | 4 |
| Ice Baneling Escape 2 | 24 | 23 | 23 | 1 |
| Roleplaying | 12 | 10 | 10 | 2 |
| Mining Station | 2 | 0 | 0 | 2 |
| StarCraft Fortress | 1 | 1 | 1 | 0 |
| Zombie World | 0 | 0 | 0 | 0 |
| Total | 429 | 339 | 337 | 92 |

The 92 improvements cover 62 controls, 13 dialogs, eight regions, four
integer fields, two timer windows, two markers and one trigger. Four
new Supported keys and 11 changes to Partial explanations contribute
nothing to that total. The comparison found zero lost keys, lost UI
mechanisms, Supported regressions, Blocked, Unsupported or Unstable verdicts.

### Changes since R1350

- Ownership evidence is shared by the compiler and diagnostics. Factory
  owners can be proven independently of the control type. Callback
  verification checks the full event set, including hover and click.
  Handwritten scalar handles are resolved through declarations and SDK
  calls, with separate checks for shadows and ambiguous assignments.
- R1368 exposed three regressions in Star Party. We rejected that build
  and separated allocation and type evidence. R1377 and R1386 both passed
  comparison. The additional Supported fields are the game-ending hotspot
  in Star Party and the music list in Boss. Localized list replay handles
  inserts before and after the global handle assignment without inserting
  the same rows twice. The packed verifier checks the row order.
- Exploration grid checks now cover dimensions, saved scan position and
  player remapping. The tint journal checks component presence before
  replay. These checks do not prove the lifetime of every vision source
  or the template defaults of every placed object.
- 146 controls and 96 dialogs account for 242 of 337 remaining fields.
  The other 95 comprise 22 sounds, 18 triggers, 14 actors, 11 revealers,
  eight banks, seven cutscenes, six doodads, four regions, two markers
  and one each for timer, objective and string.

### Batch evidence

| Check | Result |
| --- | --- |
| Build and initial packed inspection, three workers | 12/12 in 600.01 seconds |
| Reinspect immutable archives against R1377 with `03e7029` | 12/12 in 63.21 seconds |
| Export clean maps and compare extracted components | 12/12 in 89.74 seconds |
| Python and Node.js suites, three workers | 323/323 in 233.16 seconds |
| Native editor generation, mod only | Saved and reopened, 439 GUI bodies compared, zero differences |
| Strict coverage check against R1118 | Failed on 337 Partial and 3 external exclusions |

All 2,047 extracted files matched the inputs byte for byte, including
12 scripts and 11 GUI trigger files. Star Party had no GUI trigger file.
The first parallel test run exposed an obsolete name-based assertion
about a global dialog. The updated test checks generated recipes and
rejects real local and parameter collisions. Changes between `a83092f`
and `03e7029` affect only verification and tests.

The [UI selection tool](recovery-cache.md#select-ui-cases-for-a-focused-change)
identified 41 runtime route families and 85 investigation groups. Boss,
Star Party and Zombie Fallen cover 55 of these groups with 128 fields.
There are 42 unclaimed last-created reads on 31 fields. Seventeen reads
lack a direct predecessor. These cases stay open until the creation and
mutation paths can be verified.

Native editor checks covered the mod. Full-map native compilation,
checkpoint playback and multiplayer behavior remain unverified for
this batch. The local offline client failed to initialize its graphics
device. No beta executable or main-branch release was produced.

## R1350 full batch at `ca12358`

**Release held.** Of the 429 fields with partial support in R1118, 90
changed to Supported and 339 remain Partial. Three external exclusions
also remain. All 12 maps were rebuilt using the same compiler and
inspected as packed archives. This measures static coverage. It does
not measure successful playthroughs or the probability of a clean load.

| Map | Fields | Partial R1118 | Partial R1350 | Resolved |
| --- | ---: | ---: | ---: | ---: |
| Star Party | 1,383 | 100 | 78 | 22 |
| Ultimate Boss Battles | 1,422 | 82 | 69 | 13 |
| Unitazophobia | 677 | 54 | 41 | 13 |
| Probes vs Zealot 2 | 966 | 51 | 29 | 22 |
| Zombie Fallen | 750 | 35 | 26 | 9 |
| Mercs | 887 | 34 | 32 | 2 |
| KSP 3 | 311 | 34 | 30 | 4 |
| Ice Baneling Escape 2 | 573 | 24 | 23 | 1 |
| Roleplaying | 1,645 | 12 | 10 | 2 |
| Mining Station | 145 | 2 | 0 | 2 |
| StarCraft Fortress | 182 | 1 | 1 | 0 |
| Zombie World | 303 | 0 | 0 | 0 |
| Total | 9,244 | 429 | 339 | 90 |

- 8,905 of 9,244 field keys were Supported. Four additional keys in Boss
  retain overwritten controls. They are separate from the 90 improvements.
  Nine existing partial fields received a different explanation only.
- The 90 improvements cover 60 controls, 13 dialogs, eight regions, four
  integer fields, two timer windows, two markers and one trigger.
- No missing field keys, Supported to Partial regressions, Blocked,
  Unsupported or Unstable verdicts were found. There were 235 additional
  UI mechanism entries. These entries are not individual fixed fields.
- Three Star Party UI writers moved to the layer mechanism. Reinspection
  checked the previous direct dialog writer in the packed script. The two
  former child guards now use direct claims with owner, generation and
  parent readback checks. No UI mechanism loss remained.
- The two excluded Escape library fields reference a countdown label and
  a difficulty dialog whose lifetimes can end. A Unitazophobia debug
  structure in an external library still lacks verified transfer.
  These three exclusions are outside the field-key denominator.

### Outstanding work

| Area | Partial | Next evidence needed |
| --- | ---: | --- |
| Controls and dialogs | 244 | Assignments, template defaults, ownership, teardown, input routes and readback |
| Sounds, actors, cutscenes | 43 | Playback position and lifetime checks, including skipped and completed effects |
| Triggers | 18 | Event order, external continuations and recreated handlers |
| Vision sources | 11 | Compare explored terrain separately from the visibility source state |
| External banks and doodads | 14 | Distinguish shared live data from mutable mission state |
| Regions | 4 | Geometry and reference changes across the checkpoint boundary |
| Markers, timer, objective and string | 5 | Lifetime and initialization checks for each owner |

The 148 control and 96 dialog fields fall into 41 runtime route families.
Combining these routes with the first unresolved AST fact gives 69 groups.
For instance, 55 controls with an identical existing-control message have
six distinct evidence stages. Of these, 19 have no tracked publication,
14 have unresolved ownership and 13 lack an unambiguous type at every
site. The remaining nine require other checks.

The [batch selector](recovery-cache.md#select-ui-cases-for-a-focused-change)
picked Boss, Star Party and Unitazophobia for initial triage. They contain
133 actual partial UI fields and represent 44 of the 69 groups. A targeted
type-resolution change instead selects Boss, Star Party and KSP 3, with
46 of the 63 relevant fields. These selections never alter the release gate.

### Execution and verification

| Check | Result |
| --- | --- |
| Build and initial packed inspection, three workers | 12/12 in 1,056.98 seconds |
| Reinspect immutable archives against R1118 with `fb16524` | 12/12 in 64.55 seconds |
| Sequential Python suites | 275/275 in 819.43 seconds |
| Parallel Python and Node.js suites | 322/322 in 313.10 seconds |
| Repeated parallel run with recorded durations | 322/322 in 239.55 seconds |
| Export clean maps and compare extracted components | 12/12 in 55.22 seconds |
| Baseline comparison | Passed |
| Strict coverage check | Failed on 339 Partial and 3 external exclusions |

Two Node.js fixtures initially failed after helper extraction. The edit
test included a neighboring function and the list test omitted the new
per-seat helper. Both were corrected in `6e3931d`. The parallel run
included both and all original Python suites. Runs used different
concurrent workloads. The timings are observations from this host.

The [removal check](recovery-cache.md#verify-editable-map-recovery)
compared 2,047 extracted files with the original inputs. All 12 scripts
and all 11 original GUI trigger files matched. The Star Party source
was script-only. Automatic recovery lookup on temporary copies and
explicit recovery archives yielded the same component counts. An initial
local input check treated KSP 3 as a file. It was resumed with directory
hashing for component maps. The parallel command then ran all 12 from
scratch. The negative component tests ran separately after the suite.

No native compilation of all 12 maps, offline playthrough or multiplayer
run is claimed here. The local game client failed to create a graphics
device before the mission script could run. The release branch remains
unpublished.

## From constructor evidence to runtime checks

1. [Object registry](../src/ums_scenario/analysis/object_registry.py)
   joins constructor sites, assignments, owner references and retirement
   operations from each Recovery AST. Two files can reuse the same numeric
   site. A type attached to one site cannot establish a sibling's type.
2. [Control contracts](../src/ums_scenario/analysis/control_plan.py) check
   writers, defaults and event routes for a given allocation. A missing
   property can use a runtime sample only if the matching reader exists.
3. [Transfer inputs](../src/ums_scenario/compiler/transfer_plan.py) separate
   field layout and schema from UI, world and event bindings.
   [Registered UI](../src/ums_scenario/compiler/registered_ui.py) emits
   guards for the selected route. [Adapter assembly](../src/ums_scenario/compiler/adapter.py)
   shares field dimensions across validation, preparation and transfer,
   including nested array claims that previously missed index declarations.
4. [Packed verification](../tools/check_compiled.py) checks generated
   callbacks against the report. [Batch comparison](../tools/compare_scenario_reports.py)
   checks individual field keys and tracks replaced writers separately
   from removed writers. A reader or a constructor alone cannot certify
   the whole field.

The transfer refactor was checked against 48 script and XML fixtures.
The emitted results matched the revision immediately before the split.
Subsequent functional changes require their own verification.

## Focused batches R1263 through R1274

| Comparison | Packed maps checked | Change in Partial |
| --- | ---: | --- |
| R1263 | 7 | Star Party 96 to 89 |
| R1266 | 5 | Mining Station 1 to 0 |
| R1274 | 6 | Star Party 89 to 83 |

The latest results per map at this point covered 9,244 fields, with 8,890
Supported and 354 Partial. In R1274 three UI writers moved to ordered
layer rows. The comparison accepts a migration only with matching field,
owner and generation checks. Additional rows do not offset a missing field.

- Rebuilt template panels and layered controls retain their original
  creation order and ownership. Tests include retired parents, incomplete
  generations, a repeated load and delivery of a single click.
- Timed markers distinguish overlapping calls by execution serial.
  The timer-window plan separates a verified unused zero slot from a
  running window. A nonzero value cannot pass the unused-slot check.
- Shared dynamic regions preserve alias identity. Nested lookups distinguish
  null, the entire map and validated placed IDs. Unsupported geometry
  still requires a separate route.
- The intermediate R1340 inspection found a report-index collision after
  alias extraction on two maps. Deferred region decisions now resolve by
  field key and the inventory rejects duplicate keys. An unrelated packed
  verification failure came from observer names inside a retained UI
  constructor. The check now matches instrumented callees and preserves
  literal and argument comparisons. R1340 is excluded from release evidence.

## Focused batches R1236 through R1258

These are incremental comparisons on different compiler revisions. They
are useful for prioritization and cannot substitute for a full release run.

| Batch | Map subset | Partial change | Added fields |
| --- | --- | ---: | ---: |
| R1236 | Boss, Probes vs Zealot 2, Zombie Fallen, Unitazophobia, Star Party | −5 | 0 |
| R1250 | Star Party, Unitazophobia, Mercs, KSP 3 | −1 | 0 |
| R1255 | Boss, Probes vs Zealot 2 | −11 | 4 |
| R1258 | Star Party | 0 | 0 |

All listed packed-script inspections passed, including repeated inspection
after fixing verifier coverage for alternate table access and combined
history guards. Two analysis timeouts in R1250 were rerun in R1255.
The latest result per map gives 8,876 Supported and 368 Partial out of
9,244 fields, with no lost fields or UI routes in the comparisons.
The four additional fields keep overwritten controls in loop columns.
They are counted separately from the 61 previously partial fields resolved
since R1118. Three external exclusions remain.

R1258 passed 153 selected test scripts but did not change the Star Party
count. The script-only installer relocates both initialization functions.
Using only the original names missed the initializer of a panel array.
The next run checks a shared entry-point resolver against the installed
source, including rejection of conditional resets and second invocations.

## R1226 full batch at `9c8a718`

All 12 builds and packed-script checks passed. The same 9,240 field keys
as R1118 yielded 8,855 Supported and 385 Partial. All 44 changed verdicts
were Partial to Supported. There were no Blocked or Unsupported records.
**Release check failed** on 385 Partial and 3 external exclusions.

| Map | Fields | Partial R1118 | Partial R1226 |
| --- | ---: | ---: | ---: |
| Star Party | 1383 | 100 | 97 |
| Ultimate Boss Battles | 1418 | 82 | 76 |
| Unitazophobia | 677 | 54 | 42 |
| Probes vs Zealot 2 | 966 | 51 | 42 |
| Zombie Fallen | 750 | 35 | 28 |
| Mercs | 887 | 34 | 33 |
| KSP 3 | 311 | 34 | 31 |
| Ice Baneling Escape 2 | 573 | 24 | 24 |
| Roleplaying | 1645 | 12 | 10 |
| Mining Station | 145 | 2 | 1 |
| StarCraft Fortress | 182 | 1 | 1 |
| Zombie World | 303 | 0 | 0 |

Remaining fields include 182 controls, 99 dialogs, 22 sounds, 18 triggers,
14 actors, 11 regions, 11 revealers, 8 banks, 7 cutscenes, 6 doodads,
3 pings and one each of objective, timer window, string and timer.

All 206 selected standalone test scripts exited successfully. These results
cover simulations and static inspection. They do not establish native game,
editor or multiplayer behavior. Later changes such as stock slot arrays
are outside this snapshot.

The first comparison flagged three window counts in Boss. All 123 original
child, parent and index triples survived. Six were added. The comparison
now checks each root count against its actual child inventory before
comparing the individual edges. An omitted or redirected child fails even
when the total stays constant.

## R1118 baseline and focused archive checks through R1207

R1118 built all twelve maps with 8,811 Supported and 429 Partial.
Packed script checks passed. There were three external exclusions and
no Blocked or Unsupported records. The strict release gate remains open.

The nine focused archives below kept the same field keys as R1118.
Every changed verdict was Partial to Supported. Each row represents
a separate build. Substituting these reports into R1118 gives a provisional
387 Partial. This figure requires a fresh full batch on a single revision.

| Map | Archive | Fields | Baseline Partial | Focused Partial |
| --- | --- | ---: | ---: | ---: |
| Star Party | R1186 | 1383 | 100 | 97 |
| Ultimate Boss Battles | R1186 | 1418 | 82 | 76 |
| Unitazophobia | R1204 | 677 | 54 | 43 |
| Probes vs Zealot 2 | R1190 | 966 | 51 | 43 |
| Zombie Fallen | R1204 | 750 | 35 | 28 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | R1151 | 311 | 34 | 31 |
| Mining Station | R1151 | 145 | 2 | 1 |
| Roleplaying | R1207 | 1645 | 12 | 10 |

R1204 verified three archives including a shared parent held over a wait.
R1207 checked the two-phase label factory in Roleplaying. The worker captures
the evaluated price before the yield. The published label takes its text from
the per-player journal. All 1,645 field keys remained present. The dialog
and its caption passed the static checks. The property simulation ran 100
iterations including seat changes and missing payloads. This is not a game run.

R1186 checked a named startup dialog with a closed child roster. R1187
validated seat-aware selection aliases and two corresponding button/image
families. R1190 checked one timer window and two board families, including
an indexed leaderboard. The packer checks that destruction clears the exact
cell and the runtime checks saved board slots before restoration.

R1196 verified the hero selection button with its label, click and both
hover callbacks. It also checked a keyboard selection button followed by
unit enumeration. This proof never copies the unit removal loop into the
restore path.

R1151 on Unitazophobia regressed 36 controls while gaining four captions.
Extracting a caption factory had invalidated the original constructor
comparison for later siblings. R1152 preserves the source interval when
the prior projection matches and discards stale alternative trims.
The packed archive passed after the repair. Repeat the test with
`python tests/test-active-captions50.py` from src with the test dependencies.

R1177 reconstructed the panel host and its array alias, including the
decorations on either side of the panel loop. Five circular subscriptions
are now in the event journal. The corresponding trigger still needs an
engine delivery order test. The XML checks verify explicit overrides and
relative anchor generations. Inherited defaults remain an open issue.

R1178 recognized two private scoreboards with dynamic row counts and
distinct fixed column counts. Later changes added header and cell background
tracking. The editor reopened the updated mod and compiled the library
with 437 generated function bodies matching the audit. The board simulation
ran 200 additional rollbacks for titles, tints and background presence.
Native map compilation, offline gameplay and multiplayer remain unverified.

## R1115 focused check

Roleplaying rebuilt in 318.8 seconds and passed packed Galaxy inspection.
The report moved one trigger to Supported, bringing this map to 1,633
Supported and 12 Partial with no missing fields or UI bindings. R1114
remains the most recent full batch.

The screen button only receives the callback inside an unused generated
action. Both the initial analysis and final source must agree that it
cannot run. External references, ambiguous definitions and dynamic
dispatch invalidate the proof. The packed script still contains the
author's screen button call. It registers the trigger and checks the
callback on both capture and restore. Ten focused regression scripts
passed. This check covers the binding and does not simulate gameplay.

## R1114 full batch

All twelve maps built from 3403e30 and passed packed Galaxy inspection.
The comparison with R1110 passed with no lost fields or UI records.
Roleplaying dropped from 16 to 13 Partial and Probes vs Zealot 2 from
52 to 51. The other ten counts are unchanged. The batch has 8,809
Supported, 431 Partial (208 controls, 110 dialogs and 113 other fields),
zero Blocked or Unsupported and three external exclusions. The strict
release check still fails on Partial and the external exclusions.

Four previously ambiguous fields are empty control references. One
participates in option checks with by-value integer arguments. Three
have a single writer in a generated action with no caller. The compiler
preserves the original action and checks that no external include uses
it. This establishes the empty handle state only. It does not repair
map-authored operations that use an invalid handle.

The schema distinguishes a zero value from an invalid control ID. The
packed verifier checks the capture, preflight and restore calls against
the runtime template. All 182 regression scripts passed, including a
QuickJS test with 100 alternating restores, missing or invalid records,
and a simulated unexpected live handle. No native compile, offline
playthrough or multiplayer run was performed for this batch.

## R1110 batch and R1111 signature check

All twelve maps built and passed packed Galaxy inspection. Relative to
R1104, seven fields moved from Partial to Supported and one generated
label was added. Totals are 8,805 Supported, 435 Partial, three externally
excluded fields and zero Blocked or Unsupported. No previous fields were
lost. The strict release check remains red.

| Map | Partial R1104 | Partial R1110 |
| --- | ---: | ---: |
| Star Party | 101 | 100 |
| Ultimate Boss Battles | 82 | 82 |
| Unitazophobia | 55 | 55 |
| Probes vs Zealot 2 | 52 | 52 |
| Zombie Fallen | 41 | 35 |
| Mercs Episode 3 | 34 | 34 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | 34 | 34 |
| Ice Baneling Escape 2 | 24 | 24 |
| Roleplaying | 16 | 16 |
| Mining Station | 2 | 2 |
| StarCraft Fortress | 1 | 1 |
| Zombie World | 0 | 0 |

The inventory comparator still flags two old UI rows as missing. Both
maps passed check_compiled.py with their R1104 reports as --previous.
Star Party retained the generation claim described below. The Zombie
Fallen XP window root count changed from 15 to 18. Direct edge comparison
confirmed all 15 old children plus the rank image, meter and caption.

The compiler admits a mixed scalar and indexed layout only with a
constant in-bounds meter cell, a shared window, explicit all-player
artwork seeds and closed uses. Empty sibling cells are checked separately.
R1111 rebuilt Zombie Fallen after commit 13426f1 added the selected cell
to the schema signature. Only this map emitted FixedMeter50. Its report
changed only in MapBanks and ScriptSnapshot between R1110 and R1111.

180 regression scripts passed on the batch snapshot. A separate QuickJS
test exercised the generated meter guards with mocked player remapping
and journal reads. Four edits to the R1108 packed script (wrong slot or
missing guard in either phase) failed verification. No native compilation,
offline play or network sessions were run in this batch.

## R1106 focused check

Star Party passed packed Galaxy inspection after a 448.5 second build.
Against R1104, 1,283 fields are Supported and 100 are Partial. One existing
dialog gained a replay path. One previously anonymous label now has its own
checked field. No previous fields were lost. The inventory comparison
returned nonzero for one removed DirectClaim48 row and reported eight new
UI entries. Running check_compiled.py with the R1104 report as --previous
verified the original generation claim for gv_g12Waterwarningdialog in
the packed code, plus the new factory and preflight path.

The original handler uses the implicit control register in two loops.
The initial diagnosis missed the second phase after the water change.
All three delayed text writes and both fades now use the same typed
execution-local reference across five wait sites. The label is recreated
under its original parent with a blank caption before the seat journal
restores the saved text. Verification checks text payload presence.
Interpolation during fades remains approximate.

Nineteen Python scripts passed, including generated-worker simulations
with 100 first-phase and 100 second-phase resumptions. The simulations
substitute engine calls and supply the rebound control to the worker.
They do not establish native runtime or gameplay behavior. This is a
single-map result. R1104 remains the last complete twelve-map batch.

## R1104 full batch

All twelve maps built from deb25e7 and passed packed Galaxy inspection.
Compared with R1099, no fields or UI bindings disappeared. Three more
bindings passed, two on Unitazophobia and one on Star Party.
The strict coverage gate still fails with 442 Partial and three external
exclusions. There are 8,797 Supported fields and no Blocked, Unsupported
or Unstable entries. This measures report coverage, not gameplay success.

| Map | Supported | Partial | Build seconds |
| --- | ---: | ---: | ---: |
| Unitazophobia | 622 | 55 | 269.0 |
| Ultimate Boss Battles | 1336 | 82 | 489.6 |
| Star Party | 1281 | 101 | 506.6 |
| Probes vs Zealot 2 | 914 | 52 | 289.4 |
| Zombie Fallen | 709 | 41 | 91.1 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | 277 | 34 | 93.5 |
| Ice Baneling Escape 2 | 549 | 24 | 216.6 |
| Mercs Episode 3 | 853 | 34 | 273.1 |
| Mining Station | 143 | 2 | 25.0 |
| Zombie World | 303 | 0 | 44.3 |
| Roleplaying | 1629 | 16 | 339.9 |
| StarCraft Fortress | 181 | 1 | 82.3 |

179 Python scripts passed against the build snapshot. These checks did
not exercise SC2 or Battle.net. Mining Station now verifies free timed
marker properties, but expiry remains unverified. A follow-up AST audit
(b2d35fd) located two implicit label reads on Star Party in the water
countdown. The source creates a label at line 32574 and uses the native
last-created register at lines 32577 and 32581. Restoring a destroyed
parent and binding the resumed handler to its label remain open.

## R1103 focused check

Mercs and Escape passed packed script checks. Against R1099 neither map
lost a field or UI binding. Mercs has 44 tracked height calls, including
literal placement targets. Escape has four tracked position calls.
The simulations cover 100 restores each before and after the first move,
missing coordinate rejection and restoring authored height. Actor messages
are estimates until the engine result is observed. Partial remains 34
on Mercs and 24 on Escape. All 49 Node test scripts passed. This check
did not include a native build or a gameplay run.

## R1101 focused check

Star Party built in 431.7 seconds and passed packed Galaxy inspection.
The comparison with R1099 retained all 1,382 fields and added one UI
binding. The character selection button array moved to Supported, bringing
the map to 1,281 Supported and 101 Partial. Three wildcard listeners
resolve against the current slot for click, mouse enter and mouse exit.

The Recovery AST pass checks both successors of a suspended while loop.
The next iteration has to replace the last control before reading it.
Fallthrough requires a statically nonempty successor grid with an immediate
constructor. A window creation alone cannot satisfy this condition.

All 47 targeted test scripts passed. An additional simulation ran 100
alternating window recreations with generated save and prepare code and
original callback comparisons. The sibling ID stayed stable and callbacks
rejected stale IDs. The engine and underlying widget bank were simulated.
This is a focused result, not a new twelve-map baseline or gameplay run.

## R1100 focused check

Unitazophobia built in 282.1 seconds. Packed inspection and the single-map
comparison against R1099 passed with 622 Supported, 55 Partial and one
external exclusion. All 677 field identities remained present. Two UI
bindings gained coverage, a shared 31-row pulldown and a checkbox preceded
by anonymous labels. The other eleven maps have not been rebuilt with
this change.

The compiler requires a closed startup window, fixed list rows, complete
seat assignments and known geometry. The runtime validates the list mirror,
row count and mapped selection. Localized labels are checked by presence.
The checkbox requires a wildcard checked event comparing the current seat
alias. The packed verifier distinguishes direct and shared list captures.
A two-seat simulation exercised 100 rollbacks and rejected missing records,
wrong selections and missing labels. No SC2 gameplay was run for this check.

## R1099 full batch

All twelve maps built from commit c1b0d7c and passed packed Galaxy inspection.
Against R1094 no fields or UI bindings were lost. The compiler checked
26 builder window surfaces on seven maps. Zombie Fallen gained a conditional
startup dialog with five children. Probes vs Zealot 2 gained two ordered
groups of region subscriptions. The 176 Python test scripts and both JavaScript
simulation suites passed. No native compile or in-game run is included.

| Map | Supported | Partial | External skipped |
| --- | ---: | ---: | ---: |
| Star Party | 1280 | 102 | 0 |
| Ultimate Boss Battles | 1336 | 82 | 0 |
| Roleplaying | 1629 | 16 | 0 |
| Mercs Episode 3 | 853 | 34 | 0 |
| Zombie Fallen | 709 | 41 | 0 |
| Unitazophobia | 620 | 57 | 1 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | 277 | 34 | 0 |
| Ice Baneling Escape 2 | 549 | 24 | 2 |
| Zombie World | 303 | 0 | 0 |
| Mining Station Rescue | 143 | 2 | 0 |
| StarCraft Fortress | 181 | 1 | 0 |
| Probes vs Zealot 2 | 914 | 52 | 0 |
| **Total** | **8,794** | **445** | **3** |

The strict gate remains closed on 445 Partial fields and three external
exclusions. No fields were classified as Blocked, Unsupported or Unstable.

## R1096 focused check

KSP 3 built in 84.7 seconds. Packed inspection found the delayed fade in
worker 143. The resumed branch uses the NativeLib screen slot. The live
branch retains the author's last-created getter. The compiler accepts only
an isolated literal constructor, optional static border, immediate initial
fade and a direct game-time wait followed by the delayed fade. A missing
slot can be created on resume without replaying prior game actions.

A simulation ran 100 resumes with a stale last-created register. Packed
mutations of the slot, resume flag and target were rejected. Coverage is
unchanged at 277 Supported and 34 Partial. This fixes the continuation
target only. The full screen button lifetime, click routing across loads
and exact transition timing are still unverified in-game.

## R1095 focused check

Probes vs Zealot 2 built in 299.5 seconds and passed packed Galaxy
inspection with the region observer from `9a763e7`. All 966 field identities
matched R1094. Only two verdicts changed. The 68 entry subscriptions and
67 exit subscriptions now have ordered startup identity checks. Coverage
is 914 Supported and 52 Partial on this build. The other eleven maps have
not yet been rebuilt with the observer.

The generated observer forwards the original region, including null, and
records the corresponding placed ID or a distinct null token. An unknown
runtime region invalidates the record. The bank check compares the actual
sequence and current trigger owner before changing the world. A simulated
test covered 100 preflights, a fresh session, reordered registrations,
wrong ownership, duplicate calls and missing state. Event delivery in SC2
remains unverified.

## R1094 full batch

All twelve maps built from `c100906` and passed packed Galaxy inspection.
Compared with R1090 there were no missing fields or lost UI bindings.
Probes vs Zealot 2 gained six UI bindings. No fields were classified as
Blocked, Unsupported or Unstable. The strict gate failed on 448 Partial
fields and three external exclusions.

| Map | Supported | Partial | External skipped |
| --- | ---: | ---: | ---: |
| Star Party | 1280 | 102 | 0 |
| Ultimate Boss Battles | 1336 | 82 | 0 |
| Roleplaying | 1629 | 16 | 0 |
| Mercs Episode 3 | 853 | 34 | 0 |
| Zombie Fallen | 708 | 42 | 0 |
| Unitazophobia | 620 | 57 | 1 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | 277 | 34 | 0 |
| Ice Baneling Escape 2 | 549 | 24 | 2 |
| Zombie World | 303 | 0 | 0 |
| Mining Station Rescue | 143 | 2 | 0 |
| StarCraft Fortress | 181 | 1 | 0 |
| Probes vs Zealot 2 | 912 | 54 | 0 |
| **Total** | **8,791** | **448** | **3** |

Zombie World reached zero Partial after capturing the startup key selector.
The packed script still evaluates the original getter at registration.
The batch also includes readback of stock slider and progress ranges after
layout. All 172 Python regression scripts and both JavaScript suites passed.
The results cover simulation and archive inspection. Native compilation,
in-game rollback and multiplayer remain unverified for this batch.

## R1090 full batch and R1091 focused check

All twelve maps built from the R1090 snapshot corresponding to `5ee158f`.
Packed Galaxy inspection passed for each archive. Against R1088, no fields
or UI bindings were lost. Star Party gained one registered label through
nested helper analysis. Unitazophobia retained the two R1089 improvements.
No fields were classified as Blocked, Unsupported or Unstable.

| Map | Supported | Partial | External skipped |
| --- | ---: | ---: | ---: |
| Star Party | 1280 | 102 | 0 |
| Ultimate Boss Battles | 1336 | 82 | 0 |
| Roleplaying | 1629 | 16 | 0 |
| Mercs Episode 3 | 853 | 34 | 0 |
| Zombie Fallen | 708 | 42 | 0 |
| Unitazophobia | 620 | 57 | 1 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | 277 | 34 | 0 |
| Ice Baneling Escape 2 | 549 | 24 | 2 |
| Zombie World | 302 | 1 | 0 |
| Mining Station Rescue | 143 | 2 | 0 |
| StarCraft Fortress | 181 | 1 | 0 |
| Probes vs Zealot 2 | 912 | 54 | 0 |
| **Total** | **8,790** | **449** | **3** |

The strict coverage gate failed with 449 Partial and three external exclusions.
These totals measure field coverage only. Native compilation, in-game rollback
and multiplayer are still unverified for this batch.

R1091 separately rebuilt Probes vs Zealot 2 and passed archive inspection.
The XP meter and caption gained independent constructors, placement checks
and presence checks. Both remain Partial pending full property verification.
The 171-script regression run passed. A subsequent restriction on loop headers
passed the targeted suite and produced the identical dialog projection on
this map. The final code is in `f72b3f1`.

## R1089 focused check

Unitazophobia built in 242.2 seconds and passed packed Galaxy inspection.
The shared label and its parent window moved from Partial to Supported.
The map now has 620 Supported, 57 Partial and one externally managed field.
Comparison with R1088 found no missing fields or lost UI bindings.

The compiler recognizes a shared label published inside an all-player loop
with a literal style and a seat-local text expression. It restores the
journaled values without evaluating the author's expression again. Style is
compared by value. For opaque localized text only presence can be checked.
A QuickJS fixture ran the generated validators through 100 cycles with two
remapped seats, including empty captions, missing entries and changed styles.
This fixture supplies the journal and does not simulate the SC2 renderer.

Combining this focused result with the eleven unchanged R1088 reports gives
450 Partial. A new complete batch and gameplay checks remain outstanding.

## R1088 full batch

The local R1088 batch used compiler revision `46ea3b7`. All 12 maps built, and the packed Galaxy checks passed on all 12. This is a static inventory. No claim of successful gameplay follows from these counts.

| Map | Supported | Partial | External skipped |
| --- | ---: | ---: | ---: |
| Star Party | 1279 | 103 | 0 |
| Ultimate Boss Battles | 1336 | 82 | 0 |
| Roleplaying | 1629 | 16 | 0 |
| Mercs Episode 3 | 853 | 34 | 0 |
| Zombie Fallen | 708 | 42 | 0 |
| Unitazophobia | 618 | 59 | 1 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | 277 | 34 | 0 |
| Ice Baneling Escape 2 | 549 | 24 | 2 |
| Zombie World | 302 | 1 | 0 |
| Mining Station Rescue | 143 | 2 | 0 |
| StarCraft Fortress | 181 | 1 | 0 |
| Probes vs Zealot 2 | 912 | 54 | 0 |
| **Total** | **8,787** | **452** | **3** |

Compared with R1085, two registered Star Party vote lists gained support. Neither fields nor UI bindings were lost across the twelve maps. No fields were classified as Blocked, Unsupported or Unstable.

The compiler checks localized row creation, initial selection and the exact SelectionChanged callback. The packed verifier checks the row sequence, capture guard and reader. Before committing a live or recovery snapshot, the adapter requires a complete label journal for active players. After loading, it checks the row count and selection on each mapped seat. Galaxy exposes no direct readback of the localized captions. Their order is checked against the constructor and the saved journal.

The R1088 regression run passed 169 distinct Python scripts (170 invocations including one repeat). Separate Node simulations ran the Galaxy list and edit-box functions with mock natives for 100 rollback cycles each. Negative tests included missing labels, mismatched selection, corrupt seat records, altered call targets and conditional cursor escapes. Native compilation, offline play and multiplayer remain unverified.

### R1085 startup dialog checks

In R1085 compared with R1083, two Boss dialogs gained support and six UI records were added. No tracked fields or UI bindings disappeared. No fields were classified as Blocked, Unsupported or Unstable.

The startup analysis now follows typed decoration calls before the script stores a handle. It rejects ambiguous calls and duplicate children. For presets, the packed check compares the original sibling order with the actual parent and child calls in the preparation function. The first R1084 check exposed a mismatch in how the verifier handled separate child functions. The corrected verifier passed all three targeted maps and the full R1085 batch. Tests include swapped calls, equal member names on separate records and foreign anchors.

The R1085 regression run had 169 invocations including a repeated preset test. The full batch checked generated archives. Native compilation, offline play and Battle.net have not been verified for R1085.

## Remaining work

- 223 controls and 113 dialogs still need evidence for lifetime, properties or references. The largest map inventories are Star Party and Ultimate Boss Battles.
- 116 other partial fields include 23 triggers, 22 sounds and 14 actors. The three external omissions need separate review.
- A timed ping now checks duration data and readback. The remaining lifetime of a finite marker still requires an engine test.
- The later runtime revision `8ea8aa8` was embedded and checked separately on Roleplaying, Unitazophobia and Mercs. All 3,210 field verdicts matched R1062. The SC2 editor reopened and compiled the mod, with 437 function bodies compared and zero differences.
- The Station offline probe exited during graphics device creation before any evidence bank was written. Purchases, marker behavior and continued gameplay remain unverified. No Battle.net run was performed.

## Targeted follow-up builds

The following comparisons use R1062 as the baseline. Each packaged map passed inspection. No field or UI binding evidence disappeared.

| Build | Map | Partial before | Partial after | New evidence |
| --- | --- | ---: | ---: | --- |
| R1065 | Ultimate Boss Battles | 89 | 86 | Voting controls retain their parent through synchronous portrait setup |
| R1065 | Probes vs Zealot 2 | 54 | 54 | Regression check |
| R1065 | Zombie Fallen | 43 | 43 | Regression check |
| R1066 | Unitazophobia | 60 | 59 | The final shared window in a startup callback can be retired safely |

R1065 includes `b7c4302`. R1066 includes `d4e334e`. The latter checks that each script consumer replaces the engine cursor before reading it. A conditional allocation alone does not establish ownership. The regression run completed 149 scripts with 525 PASS messages, including simulations of repeated retirement and recreation.

## R1067 full rebuild

All twelve maps built from `f65e468` and passed packed-script inspection. Against R1062 the same four fields changed to Supported, with zero missing fields and zero lost UI evidence. The inventory contains 8,767 Supported, 472 Partial, 3 ExternalSkipped, zero Blocked and zero Unsupported. This measures compiler coverage. In-game verification is still outstanding.

| Map | Partial |
| --- | ---: |
| Star Party | 118 |
| Ultimate Boss Battles | 86 |
| Unitazophobia | 59 |
| Probes vs Zealot 2 | 54 |
| Zombie Fallen | 43 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | 34 |
| Mercs | 34 |
| Ice Baneling Escape 2 | 24 |
| Roleplaying | 16 |
| Mining Station | 2 |
| Zombie World | 1 |
| StarCraft Fortress | 1 |

## R1069 chained animation workers

Star Party, Ultimate Boss Battles and Unitazophobia passed packed inspection with the compiler changes in `7c77cc2`. Against R1067 the counts were 117, 86 and 59 partial fields respectively. The combined inventory with the nine unchanged R1067 reports is 471. No field or UI evidence was lost in the three comparisons.

The new evidence covers a repeated image with explicit rotation. Both creation sites have an owned reconstruction route. The compiler checks the trigger handles, callbacks and nested arguments leading to each next allocation. It excludes the original animation workers from the reconstruction code. The regression fixture also rejects an earlier cursor read in a worker. Actual animation timing remains unverified in SC2.

Star Party still has 46 registered fields without a reconstruction route, comprising 36 controls and 10 dialogs. Matching their report paths against the Recovery tree found 29 fields with one registration site, 16 with multiple sites and one without a direct registration. Twenty-seven of the 46 are indexed. Site counts alone do not prove stable ownership or safe replay. In particular, the character selection loop interleaves controls belonging to different windows and uses live record fields for artwork and labels.

## R1072 full rebuild

All twelve packaged maps passed inspection using the compiler in `2e1db3f`. The inventory has 8,771 Supported, 468 Partial and 3 ExternalSkipped, with zero Blocked or Unsupported. Star Party has 114 partial fields. The other eleven totals match R1067.

The options panel now supports independent button and image reconstruction in slots 1 through 6. The highlight uses the proven final loop index of 7. Both stock layout checks and per-seat validation run for each cell. The packed click and hover checks require the original callbacks and their exact subscript expressions. The bank schema signature includes the repair interval and constructor. Maps using these new recipes require a compatible checkpoint.

The R1067 comparison found zero missing fields and flagged one missing UI evidence row. The highlight moved from DirectClaim48 to ScalarWidgetFactory. A separate inspection of the Galaxy files inside both archives found the same original claim with key `A615de3e2f9e610ab`. The R1067 DirectClaim48 check passed against both archives. The comparison warning remains visible for review.

All 149 selected regression scripts exited successfully. The simulated loop fixture retired one child at a time for 100 cycles, prepared each checkpoint twice, checked the surviving siblings and positions, then retired and recreated the parent. This run did not test SC2 rendering or gameplay. Star Party has 43 registered fields without a reconstruction route.

## R1074 startup dialog verification

All 12 maps built from the compiler at `ef427ca` and passed packed Galaxy inspection. The stricter sibling-order verifier at `e21281c` was also run on the affected Zombie Fallen archive. Compared with R1072, the inventory gained one supported dialog and three entries documenting its restoration. No fields or UI evidence disappeared.

| Map | Supported | Partial | External skipped |
| --- | ---: | ---: | ---: |
| Star Party | 1268 | 114 | 0 |
| Ultimate Boss Battles | 1332 | 86 | 0 |
| Roleplaying | 1629 | 16 | 0 |
| Mercs Episode 3 | 853 | 34 | 0 |
| Zombie Fallen | 708 | 42 | 0 |
| Unitazophobia | 618 | 59 | 1 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | 277 | 34 | 0 |
| Ice Baneling Escape 2 | 549 | 24 | 2 |
| Zombie World | 302 | 1 | 0 |
| Mining Station Rescue | 143 | 2 | 0 |
| StarCraft Fortress | 181 | 1 | 0 |
| Probes vs Zealot 2 | 912 | 54 | 0 |
| **Total** | **8772** | **467** | **3** |

Zombie Fallen's camera lock window now requires a complete constructor roster, a valid saved layout and a successful live readback. The original constructor remains responsible for allocation. The new negative fixtures reject unbound children, escaped handles, destruction, incomplete child evidence, altered guards and reordered siblings. The selected regression suite passed all 149 scripts. The new builder fixture also passed separately.

The strict coverage check still fails on 467 partial fields and three external omissions. There are no Blocked, Unsupported or Unstable verdicts in the field inventory. Gameplay, native compilation of these maps and network behavior have not been verified by this batch.

## R1075 worker checks

Revision `bb68117` follows a scalar UI handle across a private worker, trigger dispatch and the next synchronous factory. The analysis checks nested arguments, all uses of the worker handle and early exits. It never schedules a second movement worker during reconstruction.

Three rebuilt archives passed inspection. Star Party moved from 114 to 113 partial fields. Its blue team score label has a registered constructor, an initial all-player style, tracked text writes, seat checks and owned placement. Text verification checks payload presence only. Rendering and actual scores after a game reload still need in-game checks. Ultimate Boss Battles stayed at 86 and Unitazophobia at 59. No field or UI binding was lost. All 149 selected regression scripts exited successfully, including negative tests for cursor reads hidden in helper arguments and private callbacks.

Combining these three reports with the other nine from R1074 gives 8,773 supported fields, 466 partial fields and three external omissions. This is a mixed-revision estimate. The full-release check remains open.

## Vision and exploration (R1076–R1078)

R1077 (`167a415`) packaged and inspected all 12 maps at one revision. The reports contain 8,773 Supported, 466 Partial, 3 ExternalSkipped and no Blocked, Unsupported or Unstable fields. Compared with R1074 no field or UI binding was lost. The only verdict change is the Star Party score label above. The full-release check still fails. Eleven revealer fields stay partial because engine exploration history is sampled.

- The last live revealer is stored by slot. A failed allocation restores the previous script cursor. The registry now changes the field schema signature on affected maps. Existing bank files are left in place.
- Packed scripts routed all 68 source calls to VisExploreArea through the observer. StarCraft Fortress contributed 57, Probes vs Zealot 2 contributed 5, Ice Baneling Escape 2 contributed 3, Mercs contributed 2 and Star Party contributed 1.
- The SC2 editor reopened and compiled the mod. All 437 generated GUI bodies matched, and the 144 action adapter signatures and parameter references passed the SDK check.
- R1078 (`2afc296`) rebuilt Mining Station Rescue and Roleplaying to include fieldless revealers. Both packed checks passed with the same field inventories. The Station has six direct placed-region creators. Roleplaying has one playable-area creator, replayed as estimated rectangular bounds.
- Simulation covered 100 cycles each of allocation failure, cursor reuse, area expansion and partial exploration across a 30-bit word boundary with seat remapping. The labels reflect static verification and simulations only. They do not establish native map compilation, engine rendering, fog accuracy during movement, cliff-level fidelity or online play.

## R1081 — detached controls and startup bindings

Compiler revision `1452aa8` built all 12 maps. All 12 packed scripts passed static inspection. Compared with R1077, six fields moved from Partial to Supported, with no fields added or removed. The inventory has 8,779 Supported, 460 Partial and three ExternalSkipped entries. No Blocked, Unsupported or Unstable entries were reported.

| Map | Partial before | Partial after |
| --- | ---: | ---: |
| Star Party | 113 | 109 |
| Ultimate Boss Battles | 86 | 84 |
| Unitazophobia | 59 | 59 |
| Probes vs Zealot 2 | 54 | 54 |
| Zombie Fallen | 42 | 42 |
| Mercs | R1204 | 887 | 34 | 33 |
| KSP 3 | 34 | 34 |
| Mercs Episode 3 | 34 | 34 |
| Ice Baneling Escape 2 | 24 | 24 |
| Roleplaying | 16 | 16 |
| Mining Station Rescue | 2 | 2 |
| Zombie World | 1 | 1 |
| StarCraft Fortress | 1 | 1 |

The report comparison exited with one UI mechanism loss. Star Party's `gv_introTitleTextatthetop` changed from DirectClaim48 to an independent scalar factory with parent and generation checks. Running the previous DirectClaim48 writer assertion against the new packed MapScript verified the same slot. A negative regression test rejects a redirected assignment. The original comparison remains unchanged.

The other three Star Party fields use indexed repair of rows created after their parent. Boss uses a fixed panel hook and a minimap that also anchors another control. The AST excludes calls with unknown effects. The 150 targeted scripts passed, including 100-cycle simulations of child and parent loss. These checks do not establish native game behavior.

The Probes vs Zealot 2 source references region name `24` in two event registrations. Its Regions file contains no such name. The original listeners remain unchanged and Partial. Do not substitute an ID for a missing name.

## R1083 — indexed windows with dynamic content

All 12 maps built with the compiler in `40272af` and passed packed Galaxy inspection. Star Party moved from 109 to 105 Partial. The other 11 counts in R1081 are unchanged. The batch totals are 8,783 Supported, 456 Partial, three ExternalSkipped, zero Blocked, zero Unsupported and zero Unstable. No fields disappeared.

The AST recognizes constant positive-step editor loops that populate multiple windows. The parent factory restores its own controls in the original row order. Indexed repairs restore a missing cell using its saved artwork or caption. The parent is ineligible if any of the row claims cannot be verified. No foreign window actions, fades or source data getters are copied into the factory.

The comparison with R1081 reported one removed DirectClaim48 for the character information dialog. The archived writer check below passed for both that dialog and the earlier title label against R1077. The raw comparison still reports the mechanism change.

```sh
python tools/check_compiled.py Party_UMS.SC2Map report.tsv --previous previous-report.tsv
```

All 151 targeted scripts passed. The new simulation alternated between window destruction and single-image loss for 100 cycles, with a second preparation pass each cycle. It verified ordering and intentional empty captions. Negative tests covered corrupt or missing payloads, unproven loops and a missing claim. Native map compilation, offline gameplay and multiplayer remain unverified for this batch.

## Recovering an interrupted QA batch

When one worker fails and the remaining workers finish, `batch_recovery.py`
returns an error and writes the source paths of failed jobs to `retry.json`.
If any archives passed their individual checks, `verified-subset.csv` lists
those archives with report and archive digests. Recheck that subset without
running map preparation again.

```sh
python tools/recheck_archives.py run/verified-subset.csv --out subset-check.json
```

A subset does not certify the full baseline. Keep the retry in a separate
output directory. Changes to shared compiler rules still require a matching
full run before release.

## Reproduction

Use a CSV manifest with columns `map,revision,report,sha256` for each run. Each report path is relative to its manifest. Keep map identifiers stable and use one revision for the candidate run.

```sh
python tools/compare_scenario_reports.py previous.csv candidate.csv changes.json --require-full
python tools/partial_audit.py candidate.csv remaining
```

The full-coverage check is expected to fail until the partial and external inventories are resolved. Preserve the reports and compiled copies locally for further testing.
