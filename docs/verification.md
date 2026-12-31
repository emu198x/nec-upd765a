# Verification

This page says what checks exist for the crate, what each one actually
proves, and how to run them.

## What kind of evidence there is

| Kind | What it can show | What it cannot |
|---|---|---|
| Tests in this repository | That the crate does what the test says, today | That the chip does the same |
| A data sheet cited in a test header | Where the expected value came from | That the reading of the data sheet is right, or that it applies to the A revision |
| Recorded comparisons with other emulators | That another implementation made the same choice, on the day it was run | Anything about hardware. They are not re-run by any check here |
| Tests in the machines that use the crate | That the crate works inside a +3 or CPC, including save states | They are outside this repository |

There is no fifth row. Nothing compares the crate with a real controller.

## Running the tests

The Rust toolchain is pinned in `rust-toolchain.toml`. From the repository
root, the three checks to run before pushing are:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Continuous integration runs the same with every feature enabled, on Linux,
macOS and Windows, and fails if test coverage drops below 95%. Add
`--all-features` to include the `dsk` adapter's tests locally.

No test needs a ROM, a disk image file or any other fixture. None is
marked `#[ignore]`. The whole suite takes a few seconds.

To run one group:

```sh
cargo test -p emu198x-nec-upd765a --test read_pacing
```

To see the commands and results a test exchanges with the controller:

```sh
EMU198X_FDC_TRACE=1 cargo test -p emu198x-nec-upd765a --test read_id_errors -- --nocapture --test-threads=1
```

## How the tests work

Almost every test builds a `DiskImage` in memory, drives the controller
through `write_data`, `read_data`, `read_status` and `tick`, and asserts on
the bytes that come back. Tests under `tests/` can use only the public
API. Tests inside `src/lib.rs` and `src/motion_tests.rs` can also reach
private state.

Most tests construct the controller at 3,546,895 ticks a second, the +3's
CPU clock. `tests/host_clock.rs` repeats the step-rate check at 4 MHz.

Because the disks are synthetic, a test can only show that the crate
treats the image as the test's author expected. It cannot show that a real
disk produces that image, or that a real controller would return those
bytes.

## What each group proves

"Source" is what the test file's own header cites. "None" means the file
names no outside source: it holds the crate's behaviour and nothing more.

| File | What it holds | Source it cites |
|---|---|---|
| `src/lib.rs` unit tests | Command entry, Format, Write Data, protection, export, weak sectors, Sense Drive Status, the drive-select mask | None in the tests; comments in the code cite data sheet pages |
| `src/motion_tests.rs` | One step per interval, the 77-step Recalibrate limit, aliased units, reprogramming SRT mid-seek, reset during a seek | None. The 77-step limit is on printed p16 of the 1978 data sheet |
| `src/dsk.rs` unit tests | DSK and extended DSK parsing and encoding | None |
| `tests/format_ready.rs` | Format refuses to start when READY is false | None |
| `tests/format_success.rs` | Format records the supplied IDs and fills by the command's N: MFM N = 0 to 5, FM N = 0 to 4 and a nine-sector track, each in both transfer modes | 1978 data sheet, printed p14 |
| `tests/host_clock.rs` | A step takes the same real time at two host clocks | The data sheet's interval, in a comment |
| `tests/logical_pcn.rs` | Four present cylinder numbers, independent of the drive-select mask | None |
| `tests/read_cylinder.rs` | C is matched against the recorded ID; ND, WC and BC | 1978 data sheet, printed pp11–12 and 17–18 (the matching text is on p12 and the status bits on pp17–18; p11 says nothing about C) |
| `tests/read_data_rotation.rs` | Clocked Read Data search | None |
| `tests/read_dtl.rs` | DTL limits host bytes for N = 0 while the whole field is read | 1978 data sheet, printed p12; Fuse |
| `tests/read_eot.rs` | Reaching EOT without terminal count gives EN and keeps the last R | 1978 data sheet, printed p13, as the case it does not cover; Fuse and MAME |
| `tests/read_id_errors.rs` | Read ID with no ID, and with an ID CRC error | 1978 data sheet, printed p14 and pp17–18 |
| `tests/read_id_match.rs` | Read Data matches all four ID bytes on the side HD selects | None |
| `tests/read_id_rotation.rs` | Clocked Read ID search, head load, two index passes, state restore | None |
| `tests/read_id_signals.rs` | Read ID and READY, the result interrupt, the unclocked cursor | None |
| `tests/read_media_change.rs` | A disk change ends a read without mixing disks | None; the header calls it the crate's policy |
| `tests/read_multitrack.rs` | MT moves from side 0 to side 1, sector 1 | A/B data sheet, printed 5-7; MAME. The MT text is on printed 5-13; 5-7 covers the A/B differences |
| `tests/read_pacing.rs` | The byte clock, overrun, late reads | None |
| `tests/read_progress.rs` | Status reported only for what has been read; ID CRC before data | None |
| `tests/read_ready.rs` | The three read commands refuse to start when READY is false | None |
| `tests/read_result_head.rs` | Result H is the command's H; ST0 HD is the physical side | None |
| `tests/read_size_bound.rs` | N above 7 is refused without a panic | None; the header calls it an input limit |
| `tests/read_track.rs` | Read Track order, EOT as a count, errors do not stop it | 1978 data sheet, printed p14; MAME |
| `tests/read_track_drained.rs` | Thirteen CRC cases read to the end | None; the header says it is not an oracle |
| `tests/read_track_fields.rs` | Sizes, DTL, layouts and a missing track | None; the header says it is not an oracle |
| `tests/ready_attention.rs`, `tests/ready_inputs.rs` | READY polling, events, draining, reset | The poll interval, in a comment |
| `tests/recalibrate_not_ready.rs` | Recalibrate on a drive that is not ready | None |
| `tests/rotation.rs` | Every command's wait for the disk to turn, apart from the three files named for one command | 1978 data sheet, printed pp12–15; the angles are the crate's own |
| `tests/scan.rs` | The three scans, SH and SN, STP, MT, marks, errors | 1978 data sheet, printed p15 and Table 4 |
| `tests/seek_readiness.rs` | Seek on a drive that is not ready | None; the header says it does not establish +3 wiring or step timing |
| `tests/sense_interrupt.rs`, `tests/sis_busy.rs`, `tests/sis_interrupt.rs` | Sense Interrupt Status results, busy bits, the interrupt | None |
| `tests/sis_ordering.rs` | Commands are refused until a seek is acknowledged | 1978 data sheet, printed p16; A/B data sheet, Invalid section (that section exists only in the HTML transcription) |
| `tests/specify_step_rate.rs` | SRT sets the step interval | None |
| `tests/transfer_signals.rs` | Transfer mode, EXM, byte and result interrupts | NEC's processor interface and Specify sections |
| `tests/two_side_inputs.rs` | Two Side, READY and Write Protect are separate inputs | None |
| `tests/write_data_rotation.rs` | Clocked Write Data search | None |
| `tests/write_deleted.rs` | Write Deleted Data and its mark | 1978 data sheet, printed p13 |

Two files deserve a warning. `tests/read_track_drained.rs` and
`tests/read_track_fields.rs` pin the values the crate returned when the
[reference comparisons](reference-comparisons.md#read-track) were made, so
that a change shows up. Some of those values are disputed. A pass means
"unchanged", not "correct".

Their headers, and a comment in `tests/scan.rs`, point at
`docs/plans/2026-10-19-read-track-drained-crc` and
`docs/plans/2026-10-17-scan-early-hit/`. Those are paths in the suite's
repository, not this one. The results they refer to are now on the
[Reference comparisons](reference-comparisons.md) page.

## Where the working records are

These pages replace 83 dated plans and two decision records that were
written in `emu198x/emu198x` while this controller was hardened for the
Spectrum +3, together with about 495 evidence files beside them: run logs,
JSON captures, comparison harnesses and the scripts that produced them.
They are no longer in that repository's working tree. They remain in its
history; commit
[`34d55e0`](https://github.com/emu198x/emu198x/tree/34d55e09d523fb898703e36178ce0b9a70a1242c/docs/plans)
is the last one that holds all of them, under `docs/plans/`. Look there for
the raw output behind a table on these pages.

## Behaviour with no test in this repository

These are implemented in `src/lib.rs` and have no test here. The suite's
records say each was tested in the Spectrum runtime crate, through a +3
machine. I did not check that those tests still exist or pass.

| Behaviour | Where in `src/lib.rs` | What the suite's records say tested it |
|---|---|---|
| Stored copies of a weak sector are returned in rotation | `begin_read_field` | Seven integration tests in the runtime crate's `tests/read_preserved_copies.rs` |
| A sector with no data mark ends a read with MA and MD before any data | `prepare_read_sector` | Sixteen cases in the runtime crate |
| A read, write or format resumes exactly after a save and restore in mid-command | The Serde derives | Checkpoint tests in the runtime crate's `snapshot.rs` |

A coverage figure does not help here: these lines may be executed by
other tests without their results being asserted.

**To pick up:** port the first two as public-register tests under
`tests/`. Both need only a `DiskImage` built in memory.

## Checks on documentation

No workflow checks these pages. The link check I ran when writing them was
by hand: every relative link and every test name quoted was looked up in
the repository at the time.
