# Reference comparisons

This page records what other emulators did when given the same commands as
the crate. The runs were made in October 2026 while the crate was part of
the Emu198x suite.

Read these results with four cautions:

- **An emulator is not hardware.** Agreement between two emulators shows
  that two implementations made the same choice. It proves nothing about
  the chip.
- **The crate has changed since.** The crate's column shows what it
  returned at the time. The tests named on the other pages are what hold
  its behaviour now; I did not re-run these comparisons.
- **The runs drove the controller directly**, writing its registers from a
  test host. None loaded a program through a machine's ROM.
- **The raw records are not in this repository.** The observations, logs
  and scripts were kept beside the working notes in the suite's
  repository. This page carries the results, not the evidence.

The emulators:

| Name here | What ran |
|---|---|
| Fuse | Fuse's controller, drive and CRC source at commit `0ff7fe67`, unmodified, built into a small test host. Not the Fuse application |
| MAME | An installed MAME 0.289 binary emulating the +3, with the CPU parked and the controller's ports driven by script. The binary's source revision is unknown |
| Arnold | Arnold's controller, drive-interface and drive source (`fdc.c`, `fdi.c`, `fdd.c`), unmodified, from Kevin Thacker's archive captured in 2017, built into a test host that supplied only the disk image |
| zxsp | The controller source from zxsp at commit `27d2c30d`, built into a test host |

Result bytes are ST0 ST1 ST2 C H R N in hexadecimal.

## Read Track

### Complete reads with CRC errors

Command `42 00 00 00 01 02 EOT 2A FF`: MFM, C = 0, H = 0, R = 1, N = 2. EOT
is the number of sectors on the track. Each case ran twice with the same
result. "Physical IDs" is the order of sector numbers on the track.

| Physical IDs | Error | Crate | Fuse | MAME |
|---|---|---|---|---|
| 1 | none | `40 80 00 00 00 01 02` | `00 00 00 00 00 02 02` | `40 80 00 00 00 01 02` |
| 1 | ID CRC | `40 A0 00 00 00 01 02` | `00 24 00 00 00 02 02` | `40 A0 00 00 00 01 02` |
| 1 | data CRC | `40 A0 20 00 00 01 02` | `00 20 20 00 00 02 02` | `40 A0 20 00 00 01 02` |
| 1, 2 | none | `40 84 00 00 00 01 02` | `00 00 00 00 00 03 02` | `40 84 00 00 00 01 02` |
| 1, 2 | ID CRC, first | `40 A4 00 00 00 01 02` | `00 00 00 00 00 03 02` | `40 A4 00 00 00 01 02` |
| 1, 2 | ID CRC, last | `40 A4 00 00 00 01 02` | `00 24 00 00 00 03 02` | `40 A4 00 00 00 01 02` |
| 1, 2 | data CRC, first | `40 A4 20 00 00 01 02` | `00 00 20 00 00 03 02` | `40 A4 20 00 00 01 02` |
| 1, 2 | data CRC, last | `40 A4 20 00 00 01 02` | `00 20 20 00 00 03 02` | `40 A4 20 00 00 01 02` |
| 2, 1 | none | `40 80 00 00 00 01 02` | `00 04 00 00 00 03 02` | `40 80 00 00 00 01 02` |
| 2, 1 | ID CRC, first | `40 A0 00 00 00 01 02` | `00 04 00 00 00 03 02` | `40 A0 00 00 00 01 02` |
| 2, 1 | ID CRC, last | `40 A0 00 00 00 01 02` | `00 24 00 00 00 03 02` | `40 A0 00 00 00 01 02` |
| 2, 1 | data CRC, first | `40 A0 20 00 00 01 02` | `00 04 20 00 00 03 02` | `40 A0 20 00 00 01 02` |
| 2, 1 | data CRC, last | `40 A0 20 00 00 01 02` | `00 24 20 00 00 03 02` | `40 A0 20 00 00 01 02` |

All three transferred the same data bytes in the same order.

MAME's column is from raw track images, in which the ID or data CRC bytes
themselves were damaged. An earlier run used DSK images, and there MAME
reported a data CRC error for every ID CRC case, because its DSK loader
turns either recorded flag into a bad data CRC. Those rows are not shown.

What differs in Fuse: it clears DE when it reaches the next ID, reports
normal termination without EN, adds one to R for each sector, and tracks ND
differently.

### An interrupted read

One sector, read with the host stopping after 0, 1 or 17 bytes. Fuse only.

| CRC damage | Fuse, interrupted | Fuse, complete |
|---|---|---|
| none | `40 10 00 00 00 01 02` | `00 00 00 00 00 02 02` |
| ID only | `40 34 00 00 00 01 02` | `00 24 00 00 00 02 02` |
| data only | `40 10 00 00 00 01 02` | `00 20 20 00 00 02 02` |
| both | `40 34 00 00 00 01 02` | `00 24 20 00 00 02 02` |

The point taken from this: an ID CRC error is already known when a read is
interrupted inside the sector, and a data CRC error is not. The crate does
the same. It does not copy Fuse's ND bit in the interrupted result.

### Sizes, DTL and sector layouts

One sector unless the case name says otherwise. "B" is the number of data
bytes transferred.

| Case | Crate | MAME | Fuse |
|---|---|---|---|
| N = 0 to 5, sector recorded with the same N | 128 × 2^N B, `40 80 00 00 00 01 N` | Same | Same B, `00 00 00 00 00 02 N` |
| N = 0, DTL = 0 | 128 B | 128 B | 128 B |
| N = 0, DTL = 1 | 128 B | 128 B | 1 B |
| N = 0, DTL = 127 | 128 B | 128 B | 127 B |
| N = 0, DTL = 128 | 128 B | 128 B | 128 B |
| N = 2, DTL = 1 | 512 B | 512 B | 512 B |
| Command N = 0, recorded N = 2 | 128 B, `40 84 00` | 128 B, `40 A4 20` | 128 B, `00 00 00` |
| Command N = 2, recorded N = 0 | 512 B, `40 84 00` | 512 B, `40 A4 20` | 128 B, `00 00 00` |
| Command N = 1, recorded N = 2 | 256 B, `40 84 00` | 256 B, `40 A4 20` | 256 B, `00 00 00` |
| Command N = 3, recorded N = 2 | 1024 B, `40 84 00` | 1024 B, `40 A4 20` | 512 B, `00 00 00` |
| N = 2, image holds 0, 128 or 768 bytes | 512 B, `40 80 00` | 512 B, `40 A0 20` | 512 B, `00 20 20` |
| Empty track | 0 B, `40 01 00 00 00 01 02` | Same | 0 B, `40 85 00 00 00 01 02` |
| No disk | 0 B, `48 00 00 00 00 01 02` | Not run | Not run |
| Recorded C, H or R differs from the command | 512 B, `40 84 00` | Same | 512 B, `00 04 00`; `00 04 10` for C |
| Recorded N differs, same length | 512 B, `40 84 00` | Same | 512 B, `00 20 20` |
| IDs 1, 2; EOT 1 / 2 / 3 | 512 / 1024 / 1536 B; ST1 `80` / `84` / `80` | Same | Same B; ST1 `00` / `00` / `04`; R = 2 / 3 / 4 |
| IDs 2, 1; EOT 1 / 2 / 3 | 512 / 1024 / 1536 B; ST1 `84` / `80` / `84` | Same | Same B; ST1 `04` throughout |
| IDs 1, 1; EOT 1 / 2 / 3 | 512 / 1024 / 1536 B; ST1 `80` throughout | Same | Same B; ST1 `00` / `04` / `04` |
| EOT = 0 | 0 B, `40 01 00 00 00 01 02` | 1024 B, `40 00 00 00 00 01 02` | Did not finish |
| N = 6, N = 7 | 8192 B, 16384 B, `40 84 00` | Not run | Not run |
| N = 8, N = 255 | 0 B, `40 01 00` | Not run | Not run |

The crate and MAME agreed on every data and result byte in 26 of the 39
cases. Of the other 13, five were run on the crate only (no disk, and
N = 6, 7, 8 and 255). The remaining eight are either differences in what
each emulator was given (a sector image for the crate, a raw track for the
others) or real disagreements. The rows where the image holds the wrong
number of bytes compare unlike things: the crate pads a short sector with
zeros and cuts a long one to 512 bytes, while the others read the real
track, where the CRC follows the actual field length.

### Read Track opcode bits

Opcodes `42`, `62` (SK), `C2` (MT) and `E2` (MT and SK), on tracks with IDs
1, 2 and 2, 1 and on an empty track.

- The crate and MAME accepted all four and gave the same result as for
  `42`.
- Fuse accepted `42` and `62`. It rejected `C2` and `E2` after the first
  byte with a one-byte `80` result.

A track missing from an otherwise present image gave `40 01 00 00 00 01 02`
in the crate. The other emulators cannot be given that condition.

## Waiting for the disk to turn

I ran these on 31 December 2026, against this crate and MAME 0.289's +3. The
track has nine 512-byte sectors numbered 1 to 9. The motor ran for 500 ms, or
575 ms, from the index before each command, so the next index was 100 or 25 ms
away. The head load time was 4 ms. Times are in milliseconds from the last
command byte.

| Command | Event | Crate, 500 | MAME, 500 | Crate, 575 | MAME, 575 |
|---|---|---|---|---|---|
| Read Deleted Data, sectors 4 and 5 | First byte of each | 179.0, 201.2 | 162.6, 181.4 | 104.0, 126.2 | 87.6, 106.4 |
| Read Track, three sectors | First byte of each | 112.4, 134.6, 156.8 | 106.3, 125.1, 143.9 | 37.4, 59.6, 81.8 | 31.3, 50.1, 68.9 |
| Read Track, no IDs | Result | 300.0 | 500.0 | 225.0 | 425.0 |
| Scan Equal, sectors 4 and 5 | First request of each | 179.0, 201.2 | 161.4, 180.2 | 104.0, 126.2 | 86.4, 105.2 |
| Write Deleted Data, sectors 4 and 5 | First request of each | 179.0, 201.2 | 161.4, 180.2 | 104.0, 126.2 | 86.4, 105.2 |
| Format Track, two sectors | First request | 105.2 | 100.0 | 30.2 | 25.0 |
| Format Track, two sectors | Result | 300.0 | 300.0 | 225.0 | 225.0 |

Every one of them moves by the 75 ms the disk turned, in both. Both start Read
Track and Format Track from the index, and end Format Track on the next one.

What differs: MAME lays the sectors out with the image's gap length, so they
are 18.8 ms apart, where the crate shares the turn equally and has them
22.2 ms apart. MAME ends the Read Track with no IDs a turn later. It asks for
the first ID of a format at the index, before writing the gap that precedes
it.

## Read Data and Read Deleted Data

### CRC errors

One sector. Fuse and MAME read raw tracks with the real CRC bytes damaged;
the crate read a sector image with the matching CRC flags set. The crate
and Fuse columns show ST1 ST2; the MAME column shows ST0 ST1 ST2.

| Damage | Crate before the fix | Fuse | MAME |
|---|---|---|---|
| none | 512 B, ST1 ST2 `80 00` | 512 B, `80 00` | 512 B, `40 80 00` |
| ID CRC | 512 B, `20 00` | 0 B, `05 00` | 0 B, `40 20 00` |
| data CRC | 512 B, `20 20` | 512 B, `20 20` | 512 B, `40 20 20` |

The crate now returns no data and ST1 = `20` for the ID CRC case, as MAME
does. Fuse's `05` is its search giving up without keeping DE.

### Matching H and N

Fuse, 36 runs. A sector whose recorded H or N differs from the command's
is not read. A later sector that matches exactly is found. A sector
recorded with H = 1 on physical side 0 is read when the command asks for
H = 1. A data CRC error is reported after the data. The crate does the
same, except that Fuse reports ST1 = `05` for a failed search where the
crate reports `04`.

### Result H

Fuse, 36 runs. When the command's H differs from the physical side, the
result H is the command's H, for a complete read, an overrun, a missing ID
and a CRC error. The crate does the same.

### Pacing

MAME, each of the three read commands, twice.

| Host behaviour | MAME |
|---|---|
| Reads every byte promptly | 512 B, `40 80 00 00 00 01 02` |
| Pauses for 1 ms | 495 B delivered, `40 90 00 00 00 01 02` |

MAME reports OR with EN and goes on delivering from its buffer after the
pause. The crate stops at the first missed byte and reports OR without EN.
MAME's intervals before the first bytes were 30 to 31 µs.

### DTL with N = 0

Command `46 00 00 00 01 00 01 2A DTL` for Read Data and `4C` for Read
Deleted Data: MFM, C = 0, H = 0, R = 1, N = 0, EOT = 1. MFM with N = 0 is
the combination the NEC text in the APC guide says the controller cannot
perform (see [Known gaps](known-gaps.md#n--0-with-dtl--0)). Bytes the host
received, both read commands, each twice.

| DTL | Fuse | MAME |
|---|---|---|
| 0 | 128 | 128 |
| 1 | 1 | 128 |
| 127 | 127 | 128 |
| 128 | 128 | 128 |
| 255 | 128 | 128 |

A clean read returned `40 80 00 00 00 01 00`. With the data CRC damaged
and DTL = 0, both transferred 128 bytes and returned `40 20 20 00 00 01 00`.

MAME ignores DTL, so its 128 at DTL = 0 is not independent support. Fuse
reaches 128 at DTL = 0 because it sets the wanted length to zero and then
tests for equality after adding one. The crate agrees with Fuse for DTL
from 1 to 255.

### Read Data when every sector is skipped

R = 1, EOT = 1, N = 2, MFM, drive 0, non-DMA (Specify `03 DF 03`).
Command `66 00 00 00 01 02 01 2A FF` for Read Data with SK; `46` without
SK; `6C` and `4C` for Read Deleted Data. No terminal count. Each case ran
on a track holding only sector 1, with the data mark the command does not
want, and on one that also holds sector 2 with the wanted mark beyond EOT.
The results were the same, and sector 2's data was never sent. Fuse was
configured as a µPD765A at 8 MHz for these runs.

| Emulator | SK set | SK clear |
|---|---|---|
| Crate | 0 B, `40 04 00 00 00 01 02` | 512 B, `40 00 40 00 00 01 02` |
| Arnold | 0 B, `40 80 40 00 00 01 02` | 512 B, `00 00 40 00 00 01 02` |
| zxsp | 0 B, `00 80 00 01 00 01 02` | 0 B, `40 00 40 00 00 01 02` |
| Fuse | 512 B, `00 00 40 00 00 01 02` | 512 B, `00 00 40 00 00 01 02` |
| MAME | 512 B, `40 80 40 00 00 01 02` | 512 B, `00 00 40 00 00 01 02` |

The crate's row is the result its tests hold, not a fresh run.

No two agree on both data and result in the SK row. Arnold and MAME return
the same result bytes, but MAME transferred the sector:

- Fuse and MAME did not skip at all. In the Fuse source that ran, a later
  line overwrites the SK flag with bit 5 of the second command byte, which
  is 0 in these commands. MAME's source, read at commit `9391e1ef`, sends
  the data without checking SK when there is no terminal count. The MAME
  binary that ran may not have been built from that source. Both
  explanations cover these runs only.
- zxsp skipped, but also sent no data with SK clear, which is wrong by the
  data sheet's own description. So its SK result cannot be trusted. Its
  status for the skipped read, `00 80 00 01 00 01 02`, is the same as for
  a normal read of a matching sector, and its source says its end-of-track
  ST0 is chosen for +3DOS compatibility, so that status reflects a choice
  rather than a measurement.
- Arnold skipped, and behaved correctly with SK clear and with a matching
  mark. It is the only one that both skipped and passed its controls. It
  reports EN and CM where the crate reports ND.

With the skipped sector's data CRC bytes really damaged, zxsp sent no data
and returned `40 20 20 00 00 01 02`, so it checks the CRC of a sector it
skips. Arnold, given only a recorded CRC error (last row below), did not
report one. The inputs differ, so this is not a disagreement on the same
case.

Arnold's other results, for comparison with the crate's behaviour:

| Case | Arnold |
|---|---|
| Matching mark, EOT = 1 | 512 B, `40 80 00 00 00 01 02` |
| Skip sector 1, read sector 2, EOT = 2 | 512 B, `40 80 40 00 00 02 02` |
| Matching mark, recorded data CRC error | 512 B, `40 20 20 00 00 01 02` |
| Skipped sector with a recorded CRC error | 0 B, `40 80 40 00 00 01 02` |

Arnold's CRC cases set the error in the image's recorded status. The CRC
bytes themselves were not damaged.

The SK-clear column shows a second difference. Fuse, MAME and Arnold all
report normal termination (`00`) with CM set when a sector with the wrong
mark is read. The crate reports abnormal termination (`40`) with CM. See
[Known gaps](known-gaps.md#control-mark-and-abnormal-termination).

When Arnold skips sector 1 and then reads sector 2, it keeps CM set from
the skipped sector. The crate does not set CM for a skipped sector.

## Scan

### Stopping at the first match

Two normal 512-byte sectors, filled with `21` and `22`. Command
`51 00 00 00 01 02 02 2A 01`: Scan Equal from sector 1, EOT = 2, STP = 1.
The table shows how many bytes the host supplied before the result.

| Host sends | Expected | Crate | Fuse | Fuse, patched | MAME |
|---|---|---|---|---|---|
| `21` (matches sector 1) | 512 | 512 | 512 | 512 | 1024 |
| `22` (matches sector 2) | 1024 | 1024 | 512 | 1024 | 1024 |
| `23` (matches neither) | 1024 | 1024 | 512 | 1024 | 1024 |

"Expected" is a reading of the 1978 data sheet, printed p15: a scan that
is satisfied stops after that sector.

- MAME does not stop at the first match. Its result there was
  `40 80 04 00 00 02 02`.
- Unmodified Fuse stops too early when the first sector does not match: it
  adds STP to R before calling its shared read helper, which tests EOT
  against that value and only then adds one again. Its not-satisfied flag
  also carries over between sectors.
- "Fuse, patched" is Fuse with a four-line local fix for those two faults.
  It was never sent upstream and is not a reference.

The result R differs as well: on a first-sector match the crate returns
R = 1 and Fuse R = 2. Not settled.

### MAME's other differences

From two earlier runs of sixteen cases, MAME 0.289 also: reports CM on
sectors with a normal mark when bit `08` of the opcode is set; reverses
Scan Low or Equal and Scan High or Equal; never fires the hit condition;
and ignores STP.

## Write Deleted Data

MAME agreed with the crate that data written with Write Deleted Data reads
back with Read Deleted Data and carries the deleted mark.

## Seek timing

Four step rates, with the controller at 4 MHz. Fuse's figures are host
ticks at 3,546,895 a second between steps; MAME's are the time from the
command to completion, polled every microsecond. Journeys were 0→1, 1→3,
3→1 and 1→1. Fuse ran each twice; MAME ran each at 1 µs and 32 µs polling,
which bracketed the same times. Every completion returned Sense Interrupt
Status `20` and the target cylinder. Fuse truncates each interval to whole
host ticks, so 32 ms (113,500.64 ticks) shows as 113,500.

| SRT | Data sheet interval | Fuse, between steps | MAME, one step | MAME, two steps (1→3 or 3→1) |
|---|---|---|---|---|
| `0` | 32 ms | 113,500 ticks | 32.013 ms | 64.015 ms |
| `1` | 30 ms | 106,406 ticks | 30.013 ms | 60.015 ms |
| `E` | 4 ms | 14,187 ticks | 4.013 ms | 8.015 ms |
| `F` | 2 ms | 7,093 ticks | 2.013 ms | 4.015 ms |

- Fuse steps as soon as the last command byte is written, waits the
  interval before the next step, and signals completion one interval after
  the last. The crate does the same, except that it rounds the interval up
  to a whole tick where Fuse truncates (113,501 ticks at SRT 0).
- MAME's totals fit one interval a step, plus 2.5 µs a step, plus 10 µs at
  the end.
- A seek to the current cylinder completed at once in Fuse and after 10 µs
  in MAME.

Before this work the crate completed every seek after a fixed 256 host
ticks, whatever SRT or the distance was. That is why the comparison was made.

## Sense Interrupt Status and READY

No runs; the suite's records compare by reading source.

| Question | Fuse | MAME | Crate |
|---|---|---|---|
| Interrupt after Sense Interrupt Status with other units pending | Stays high until all are drained | Goes low when the command is written | Goes low |
| Busy bit after a seek | Cleared when the seek completes | Cleared after the ST0 byte is read | As MAME |
| Other commands before a seek is acknowledged | Allowed, deliberately | Allowed | Refused |
| Recalibrate on a drive that is not ready | Reported as a READY change | ST0 `68` | ST0 `68` |
| Seek on a drive that is not ready | Interrupt code `C0` | ST0 with NR, abnormal and SE | As MAME |
| Result interrupt cleared at | Last result byte | First result byte | First |

MAME's source comments say its authors were unsure how the interrupt
should behave with more than one event pending.

The suite's records say Fuse relaxes the acknowledgement rule for one game
and name it as The New Zealand Story. I did not check Fuse's source for
that.
