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

Two differences are on record. First, the A/B data sheet says a drive that
is ready during reset causes an interrupt within 1.024 ms (printed 5-4),
and its HTML transcription is recorded as saying polling starts after
reset. The 1979 application note (printed p5) and the NEC APC System
Reference Guide (printed A3-12) say polling starts once Specify has been
sent. The crate follows the A/B text. Second, the A/B data sheet (printed
5-7) says the µPD765A does not set OR for an overrun on the last byte of a
sector, except in Read ID and Scan, while the µPD765B does; the crate does
not model that difference.

**To settle:** a side-by-side reading of the two data sheets, and
identification of the part fitted to each machine.

### Power-on values, and what a reset keeps

A new controller holds step rate 0, head load time 0 and non-DMA mode.
These are defaults of the crate. No power-on value is established.

A reset keeps the step rate and head load time, as the A/B data sheet says
(printed 5-4), and returns the transfer mode to non-DMA. The data sheet
does not say what a reset does to the transfer mode. The crate also keeps
the present cylinder numbers; whether a real part does has not been
checked. Hosts should issue Specify after power-on and after every reset.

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
and clock in each machine. The A/B data sheet (printed 5-7) says the
µPD765A does not set OR for an overrun on the last byte of a sector,
except in Read ID and Scan; the µPD765B does. The crate sets OR on any
byte, so it behaves like the µPD765B here.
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

Commands wait for the disk to turn only when the host supplies a motor
level. Without one nothing waits, and Read ID steps through sectors by call
count.

With one, sector positions are worked out from the sector sizes, in stored
order. The image holds no real ones, so a loader that measures the time
between two IDs on an unusual track sees the crate's figure, not the
disk's. Where the fields overlap, as on some protected tracks, the
positions are only an equal division of the turn.

Not settled:

- When a Read Track of a track with no IDs ends. The crate ends it one turn
  after the index that started it, following the data sheet. Fuse and MAME
  take about a turn longer.
- A Read Track with EOT above the number of sectors. The crate goes round
  again until it has read EOT sectors, and so does Fuse. MAME stops after
  two more index pulses.
- Whether the head load wait comes before the search for the index, as in
  the crate, Fuse and MAME, or runs alongside it.

**To settle:** time these on a real +3 against the index pulse.

**Issue:** [#2520](https://github.com/emu198x/emu198x/issues/2520).

### Head load and unload

HLT is used only when the host supplies a motor level, at 4 ms a unit.
HUT is ignored. The head is never unloaded, so every command that then
loads the head waits the full HLT, including one issued straight after
another.

The two data sheets count HLT differently. The A/B data sheet gives 2 to
254 ms at 8 MHz, with `01` = 2 ms and `02` = 4 ms, so HLT × 4 ms at 4 MHz.
The crate follows it, because it models the A part. The 1978 data sheet
(printed p16) gives 2 to 256 ms with `00` = 2 ms, so one step longer for
the original µPD765.

The A/B data sheet does not define HLT = 0. The crate waits no time for it.
**To settle:** a measurement on an identified part with HLT = 0.

For HUT, the 1978 data sheet gives 0 to 240 ms in 16 ms steps and the A/B
data sheet (printed 5-13) gives 16 to 240 ms.

### Seek and Recalibrate

The step schedule follows Fuse: first step at once, completion one interval
after the last step. MAME adds 2.5 µs a step and a 10 µs final delay (20 µs
for Recalibrate, from reading its source). No hardware measurement chooses
between them.

Also unverified: when READY is sampled relative to a step; what happens
when two aliased units step one head at the same moment; step pulse width
and settling time. A seek to the current cylinder completes at once in the
crate and in Fuse; MAME showed 10 µs. No reference run timed Recalibrate;
its schedule copies Seek's.

**Issue:** [#1970](https://github.com/emu198x/emu198x/issues/1970).

### The 77-step limit

Recalibrate gives up after 77 steps. The 1978 data sheet gives that limit
(printed p16) and the A/B data sheet repeats it (printed 5-12), but the
crate's tests and code comments do not cite either.

**To pick up:** add the page to the test header of
`recalibrate_checks_t0_before_steps_and_terminates_after_seventy_seven`.

### READY polling

The 2.048 ms figure is recorded from the HTML transcription of the A/B data
sheet, which I could not check; the A/B data sheet's own RESET text gives
only 1.024 ms (printed 5-4). All four units are sampled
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
| Write Data, Write Deleted Data, Scan | Only when the host supplies a motor level; otherwise they test only for a mounted disk |

So with a disk mounted and the READY input false, a write or scan
runs if the host supplies no motor level. The A/B data sheet's ST0 table says a read or write issued when
not ready sets NR (printed 5-12).

During execution, only a wait for the disk to turn, Seek and Recalibrate
watch READY.
A read, write, scan or format that has passed its start carries on if READY
drops.

**To pick up:** add a `drive_ready` check to `start_write_sector` and
`start_scan_sector` in `src/lib.rs`, with tests like those in
`tests/read_ready.rs`.

### Commands before a seek is acknowledged

The crate accepts them, against the 1978 data sheet, because two +3 games
need it. See
[A command after an unacknowledged seek](commands.md#a-command-after-an-unacknowledged-seek).
How long the busy bit and the interrupt output last once such a command
starts is not known.

**To settle:** read the main status register of a real +3 after Recalibrate,
Seek and a read, with no Sense Interrupt Status.

### Losing READY during Format Track

A Format Track refuses to start when READY is false. If READY drops after
it starts, the crate carries on. The A/B data sheet's table of READY
changes does not say when Format samples the line. MAME samples at the
start only. One candidate behaviour is an immediate `C8` result (READY
changed, not ready); no source decides it.

**Issue:** [#1962](https://github.com/emu198x/emu198x/issues/1962).

### Read Data when every sector is skipped

With SK set and every sector up to EOT carrying the wrong data mark, the
crate returns no data and `40 04 00 C H R N` with R as in the command. The
data sheet describes skipping but does not give this final status. Its
Scan text on CM and STP, and its Table 2, cover other cases and do not give
this result either. The four emulators give four different combinations of
data and status; see
[Reference comparisons](reference-comparisons.md#read-data-when-every-sector-is-skipped).

Related: when sectors were read and the last ones are skipped, the crate
ends normally with R one past the last. That too is a kept convention with
no source.

**To settle:** a trace from an identified part that really suppresses the
data, with controls for SK clear and for a matching mark. A search of
published sources in October 2026 found no such trace. That does not show
none exists.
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

The 1978 data sheet's Read Data section (printed p12) says that on a
deleted mark with SK = 0 the controller sets CM and ends the command after
reading all the data in the sector. It gives ST0 bits 7 and 6 as 0 and 1
for the ND, CRC and overrun endings in the same section, but gives no
interrupt code for the CM ending.

**To pick up:** decide whether `read_result` in `src/lib.rs` should leave
ST0 normal when CM is the only bit set.

### N = 0 with DTL = 0

The crate offers all 128 bytes. Fuse and MAME also transfer 128, but
neither is evidence: MAME ignores DTL altogether, and Fuse tests its length
after adding one to the count, so a length of 0 never matches and the read
runs to the end of the field. The data sheets define DTL without saying
what 0 means (1978 data sheet, printed p12; A/B data sheet, printed 5-13).
The NEC text reproduced in the NEC APC System Reference Guide (printed
A3-15) says the controller cannot read, write or format 128-byte sectors in
MFM, which may make the case moot on some parts. The Fuse and MAME runs
were MFM. The crate does not assume this restriction applies to the
µPD765A in the +3 or to other parts.

The crate times an N = 0 field in MFM like any other. Its tests check that
cadence only; they do not show that a real part accepts MFM with N = 0.

Kevin Thacker's CPC test suite and the comments in his Arnold source report
a different rule on his own machine: with N = 0, an even DTL gave 0x50
bytes and an odd one 0x28. His notes call the results inconsistent, and
the test formatted a 512-byte field under an N = 0 ID, so it does not
settle the clean 128-byte case.

Write Data with N = 0 and DTL = 0 is refused with ND, which is not
consistent with the read side.

**To settle:** a manufacturer's statement, or a measurement on an
identified part with a valid N = 0 disk, with nonzero DTL controls.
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
with a CRC error should count as a hit. Scan tests READY only when the host
supplies a motor level (above).

A scan with STP = 2 can step over EOT. The crate ends it there at once, with
ST0 `40`, EN set and SN set. The 1978 data sheet (printed p15) says the
command ends abnormally when it meets the index hole, before EOT can be
read. So with a motor level the crate ends such a scan too soon, by up to
two turns. The sheet does not say how many index holes it takes, or whether
ST1 then shows EN or ND. MAME steps by one whatever STP is, so it is no
guide.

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
survives of the old track after an interrupted format, and anything about a layout too long for the track
beyond refusing it, and when the real part samples write protect during a
format. The result C, H, R and N after an abnormal end has no source.
Fault is not consulted.

## Drive status lines

The inputs are logical levels. The crate does not model the pins the real
part shares between read/write and seek modes, or when it samples them.

**Unknown for the +3:** what the shared write-protect and two-side line
reads with no disk in the internal drive; whether an external drive B with
no disk can be told from no drive at all. Also open: when the part samples
these lines, and whether the mapping holds on every board revision. The
wiring was read from the circuit diagram, not measured.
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
