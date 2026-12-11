# Known gaps

This page lists what the crate does not model, what it approximates, and
what nobody has verified. Each entry says what the crate does now, what is
unknown, and what would settle it.

Issue numbers refer to
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues), where every
Emu198x chip shares one tracker. I copied them from the README and the
suite's records and did not check whether each is still open. The README's
Uncertainties section is the list kept current; this page gives the detail
behind it and adds gaps found by reading the code.

## Across the whole crate

### No comparison with hardware

No test compares the crate with a recording from a real µPD765A. Every
behaviour rests on a data sheet, on another emulator, or on a choice made
in the crate. Where sources were silent or emulators disagreed, the pages
say which was followed.

**To settle:** traces from an identified part, with its marking, clock and
the machine it sits in.

### Chip revision

The tests cite the December 1978 µPD765 data sheet and the later µPD765A/B
data sheet as if they described one part. The crate does not distinguish
the µPD765, µPD765A and µPD765B, and nobody has listed where they differ.
Issue [#1831](https://github.com/emu198x/emu198x/issues/1831) says later
A/B differences must not be collapsed.

One difference is on record: the A/B data sheet says READY polling starts
after reset, while the older application note describes it as starting at
Specify. The crate follows the A/B text.

**To settle:** a side-by-side reading of the two data sheets, and
identification of the part fitted to each machine.

### Power-on and reset values

A new or reset controller holds step rate 0, head load time 0 and non-DMA
mode. These are defaults of the crate. None is an established hardware
value. Hosts should issue Specify first.

### No terminal count, no DMA signals

There is no terminal count input and no DMA request or acknowledge. A host
that ends transfers with terminal count, or that uses DMA, cannot be
modelled without adding to the API. In DMA mode the crate changes only EXM
and the per-byte interrupt.

### Fixed clock, data rate and speed

The controller clock is fixed at 4 MHz, the data rate at 250 kbit/s MFM
(125 kbit/s FM) and the drive at 300 rpm. The command's MF bit is trusted;
a density mismatch between command and disk is not detected.

## Timing

### Byte service window

The crate gives the host one whole byte time (32 µs MFM, 64 µs FM) to
service each byte before reporting overrun. The data sheet and application
note give shorter figures (see
[Byte clock and overrun](timing-and-drive-interface.md#byte-clock-and-overrun)),
but as guidance for the original part, not as an exact limit for the A
revision at 4 MHz.

**Unknown:** the real delay from the request to the overrun, for the part
and clock in each machine. Whether the last byte of a sector is treated
differently; the suite's records mention a reported exception for the final
byte and leave it unverified.
**Issue:** [#1831](https://github.com/emu198x/emu198x/issues/1831).

### Time from ID to first byte

39 or 19 byte times for reads and 38 or 18 for writes and scans. The write
figure is Fuse's count of gap, sync and mark bytes. The read figure is that
plus one. Neither is from a data sheet or a measurement. In two reference
runs MAME's first intervals were 30 to 31 µs against the crate's 32.

### Write, Scan and Format byte times are rounded up

These three round each byte time up to a whole host tick, so on a +3 they
run about 0.4% slow. Reads were corrected to use exact boundaries; the
others were left.

**To pick up:** give them the same absolute-boundary schedule as
`read_slot_boundary` in `src/lib.rs`.

### Rotation and ID search

Clocked searches exist only for Read ID, MFM Read Data and the first
sector of a plain MFM Write Data, and only when the host supplies a motor
level. Sector positions are invented: evenly spaced, in stored order.

Not clocked: Read Deleted Data, Read Track, Scan, Format's wait for the
index, FM reads and writes, Write Deleted Data, later sectors of a write,
and later sectors of a read with SK set or after a side change.

Without a motor level nothing is clocked, and Read ID steps through
sectors by call count.

**Issue:** [#2520](https://github.com/emu198x/emu198x/issues/2520).

### Head load and unload

HLT delays only clocked searches, at 4 ms a unit, a figure taken from MAME.
HUT is ignored. The head is never unloaded, so every clocked command that
loads the head waits the full HLT, including one issued straight after
another. Zero values of HLT and HUT have not been checked against a source.

### Seek and Recalibrate

The step schedule follows Fuse: first step at once, completion one interval
after the last step. MAME adds 2.5 µs a step and a 10 µs final delay (20 µs
for Recalibrate, from reading its source). No hardware measurement chooses
between them.

Also unverified: when READY is sampled relative to a step; what happens
when two aliased units step one head at the same moment; step pulse width
and settling time. A seek to the current cylinder completes at once in the
crate and in Fuse; MAME showed 10 µs.

**Issue:** [#1970](https://github.com/emu198x/emu198x/issues/1970).

### The 77-step limit

Recalibrate gives up after 77 steps. I found no citation for that number
in the crate or the suite's records.

**To pick up:** find the page in the data sheet and add it to the test
header of `recalibrate_checks_t0_before_steps_and_terminates_after_seventy_seven`.

### READY polling

The 2.048 ms figure is the A/B data sheet's. All four units are sampled
together; the real part's order and timing within the period are not
modelled. Whether a reset should produce a READY-change event for a ready
drive, as the crate does, was left to be assessed apart from the
conventions of later PC controllers.

## Commands

### READY is not sampled by every command

Found by reading the code; the suite's records do not mention it.

| Command | Tests READY at the start |
|---|---|
| Read Data, Read Deleted Data, Read Track, Read ID, Format Track, Seek, Recalibrate | Yes |
| Write Data, Write Deleted Data | Only when the clocked search is used; otherwise they test only for a mounted disk |
| Scan | No; it tests only for a mounted disk |

So with a disk mounted and the READY input false, an unclocked write or a
scan runs. The A/B data sheet's ST0 table says a read or write issued when
not ready sets NR (printed 5-12).

During execution, only clocked searches, Seek and Recalibrate watch READY.
A read, write, scan or format that has passed its start carries on if READY
drops.

**To pick up:** add a `drive_ready` check to `start_write_sector` and
`start_scan_sector` in `src/lib.rs`, with tests like those in
`tests/read_ready.rs`.

### Losing READY during Format Track

A Format Track refuses to start when READY is false. If READY drops after
it starts, the crate carries on. The A/B data sheet's table of READY
changes does not say when Format samples the line. MAME samples at the
start only.

**Issue:** [#1962](https://github.com/emu198x/emu198x/issues/1962).

### Read Data when every sector is skipped

With SK set and every sector up to EOT carrying the wrong data mark, the
crate returns no data and `40 04 00 C H R N` with R as in the command. The
data sheet describes skipping but does not give this final status. Four
emulators give four answers; see
[Reference comparisons](reference-comparisons.md#read-data-when-every-sector-is-skipped).

Related: when sectors were read and the last ones are skipped, the crate
ends normally with R one past the last. That too is a kept convention with
no source.

**To settle:** a trace from an identified part that really suppresses the
data, with controls for SK clear and for a matching mark.
**Issue:** [#1949](https://github.com/emu198x/emu198x/issues/1949).

### Control mark and abnormal termination

When a read meets a data mark of the other kind with SK clear, the crate
transfers the sector, sets CM and reports abnormal termination: for
example `40 00 40 00 00 01 02`. It does so because it marks any result
with a bit set in ST1 or ST2 as abnormal.

Fuse, MAME and Arnold all returned `00 00 40 00 00 01 02` for that case:
CM with normal termination. Three implementations agreeing is not proof,
but the crate is the odd one out and I found no source for its choice.
The test `crc_and_control_mark_at_eot_do_not_gain_en` holds the current
behaviour. Found while writing this page; no issue is filed.

**To pick up:** read the data sheet's Read Data section on the control
mark, then decide whether `read_result` in `src/lib.rs` should leave ST0
normal when CM is the only bit set.

### N = 0 with DTL = 0

The crate offers all 128 bytes. Fuse and MAME also transfer 128, but
neither is evidence: MAME ignores DTL altogether, and Fuse reaches 128 by
an off-by-one in its length test. The data sheets define DTL without
saying what 0 means. An older NEC text reproduced in the NEC APC System
Reference Guide excludes MFM operation with 128-byte sectors, which may
make the case moot on some parts; that has not been carried over to the A
revision.

Write Data with N = 0 and DTL = 0 is refused with ND, which is not
consistent with the read side.

**To settle:** a manufacturer's statement, or a measurement on an
identified part with a valid N = 0 disk.
**Issue:** [#1947](https://github.com/emu198x/emu198x/issues/1947).

### Result C, H and R when a write ends at EOT

The crate returns C + 1 and R = 1, as Fuse does. MAME returns the original
values. The data sheet's Table 2 covers only commands ended by terminal
count.

The read side is different again: a read that ends at EOT returns the last
sector read, unchanged. Fuse and MAME agree with that for reads.

**Issue:** [#1814](https://github.com/emu198x/emu198x/issues/1814).

### Scan

The crate follows the data sheet and Fuse's byte-by-byte comparison. MAME
0.289 disagrees on four points and Fuse has two faults of its own when a
scan continues past its first sector, so there is no complete reference.

Not verified against anything independent: the result C, H, R and N; the
final status at EOT; STP with N = 0; MT; deleted marks with SK; whether SH
with a CRC error should count as a hit. Scan does not test READY (above).

**Issue:** [#1813](https://github.com/emu198x/emu198x/issues/1813).

### Read Track and raw track content

Read Track returns only stored sector data, padded or cut to the command's
N. A real Read Track of a sector whose recorded size differs from the
command's returns CRC and gap bytes; the crate cannot.

Open questions:

- **DTL.** The crate and MAME ignore DTL for Read Track. Fuse sends 1 or
  127 bytes for those DTL values with N = 0.
- **Size mismatch.** When the command's N differs from the recorded N, the
  crate reports ND and no CRC error. MAME reports a CRC error too.
- **EOT = 0.** The crate reports MA and no data. MAME transferred 1024
  bytes and returned `40 00 00`. Fuse did not finish.
- **How long DE lasts.** The crate and MAME keep it to the end. Fuse clears
  it at the next ID.
- **MT and SK.** The crate and MAME accept and ignore them. Fuse rejects
  MT.
- **Missing marks** cannot be represented at all.

**Issue:** [#1870](https://github.com/emu198x/emu198x/issues/1870).

### Wrong cylinder status on mixed tracks

The crate sets WC and BC only when no sector matches, by looking at the
whole track. On a track where an ID with the wrong C, or C = `FF`, comes
before the matching one, MAME and Fuse disagree about whether BC stays set
after the match. The crate reports neither bit on success. Not settled.

### C, H, R and N after a failed search

When a read or write finds no sector, the result carries the command's
values. When Read ID fails it carries filler. The data sheets do not say
what these bytes hold. The tests' headers say they do not assert them as
hardware behaviour.

### Missing-ID status differs from Fuse

When Read Data finds no matching ID the crate sets ND (`04`). Fuse sets MA
and ND (`05`) for a failed search on H or N. Recorded as a disagreement and
left.

### Size codes above 7

The crate refuses N above 7 on every command. The data sheet does not
define all values. Fuse clamps N at 8; MAME treats anything above 7 as
16384 bytes. This is input checking, not chip behaviour.

### Write Data selects by R alone

Write Data finds the first sector with the right R and then checks its C,
H and N. Read Data looks for the first sector matching all four. On a track
with duplicate R values, a write can fail with ND where a read of the same
ID succeeds. Found by reading the code.

### Format Track

Format commits whole sectors. Not modelled: a partly written ID, what
survives of the old track after an interrupted format, the index pulse that
starts a real format, and anything about a layout too long for the track
beyond refusing it. The result C, H, R and N after an abnormal end has no
source. Fault is not consulted.

## Drive status lines

The inputs are logical levels. The crate does not model the pins the real
part shares between read/write and seek modes, or when it samples them.

**Unknown for the +3:** what the shared write-protect and two-side line
reads with no disk in the internal drive; whether an external drive B with
no disk can be told from no drive at all.
**Issue:** [#1876](https://github.com/emu198x/emu198x/issues/1876).

## Disk model

- **Generated weak-sector variation** is a recipe from another emulator,
  not a model of a read channel. See
  [Weak sectors](disk-model.md#weak-sectors).
- **Protection that depends on track timing or interrupt timing**, not on
  data, is outside the model. The suite's decision record names some
  Alkatraz variants as examples of the first kind; I have not confirmed
  that.
- **A sector with both ID and data CRC errors** cannot be represented.
- **Short and long stored data** are padded or cut. The padding is not what
  a real disk returns.
- **A missing data mark** is taken from bit 0 of the recorded ST2. The
  suite's records note that MAME's and Fuse's DSK loaders ignore that bit,
  so no reference run has exercised it.

## Tests that live elsewhere

Some behaviour in this crate is tested only in the Spectrum runtime crate,
through a +3 machine. See
[Verification](verification.md#behaviour-with-no-test-in-this-repository).
