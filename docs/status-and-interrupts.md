# Status registers and interrupts

This page lists the status bits the crate sets, when it sets them, and how
the interrupt output behaves. Byte values are hexadecimal. Source names are
expanded in [Sources](sources.md).

The bit names and positions below match the status tables of the 1978 data
sheet (printed pp17–18) and the A/B data sheet (printed 5-12 and 5-13).
Where the data sheets give a bit a further meaning the crate does not
model, the tables say so.

## Main status register

`read_status()` returns this register. Reading it has no side effects.

| Bit | Name | Meaning in the crate |
|---|---|---|
| `80` | RQM | The data register is ready for the host to read or write |
| `40` | DIO | Direction: set when the controller has a byte for the host |
| `20` | EXM | Execution phase, in non-DMA mode only |
| `10` | CB | A command is in progress |
| `08`–`01` | D3–D0 | Unit 3 to unit 0 is seeking, or has a seek result not yet collected |

Typical values:

| State | Value |
|---|---|
| Idle | `80` |
| Command bytes still expected | `90` |
| Result byte waiting | `D0` |
| Write, Scan or Format executing, no byte wanted yet (non-DMA) | `30` |
| Write, Scan or Format executing, byte wanted (non-DMA) | `B0` |
| Read executing, no byte ready (non-DMA) | `70` |
| Read executing, byte ready (non-DMA) | `F0` |
| Clocked Read ID search | `10` |
| Any other command waiting for an ID or the index (non-DMA) | `30` |

In DMA mode the execution values lose `20`.

The busy bits D0 to D3 are indexed by logical unit, before the
drive-select mask. A unit's bit is set while it is seeking and stays set
after the seek completes, until the host reads the ST0 byte of the Sense
Interrupt Status that reports it. A READY change does not set a busy bit.

The chip: the busy bits clear through Sense Interrupt Status, as recorded
from the Seek section of the HTML transcription of the A/B data sheet,
which I could not check. EXM is set only during execution in non-DMA mode
(A/B data sheet, printed 5-11). The 1978 data sheet (printed p7) instead
calls bit `20` NDM, set whenever the controller is in non-DMA mode. Both
data sheets describe bit `10` (CB) as a read or write command in process.

Tested by `initial_state`, `write_data_enters_host_to_controller_execution`,
`completed_seek_busy_clears_on_st0_before_pcn`,
`recalibrate_busy_survives_completion_and_reset_clears_it`,
`non_dma_mode_sets_execution_bit` and `dma_mode_clears_execution_bit`.

## ST0

| Bits | Name | When the crate sets it |
|---|---|---|
| `C0` | Interrupt code | See below |
| `20` | SE, seek end | A Seek or Recalibrate finished, whether or not it succeeded |
| `10` | EC, equipment check | Recalibrate took 77 steps without Track Zero. The data sheets also set it on a Fault signal, which the crate does not model |
| `08` | NR, not ready | The drive was not ready; Read Track, Write, Scan or Format found no disk mounted; or the disk was changed during a command. The data sheets also set it for a read or write to side 1 of a single-sided drive, which the crate does not model |
| `04` | HD | The head: copied from the command and set when MT moves to side 1. Recalibrate never sets it, and a multi-track write that reaches EOT on side 1 clears it |
| `03` | Unit | Copied from the command, before the drive-select mask |

Interrupt codes:

| Code | Value | When |
|---|---|---|
| `00` | Normal termination | The command finished without error |
| `40` | Abnormal termination | An error, an overrun, or reaching EOT without terminal count |
| `80` | Invalid command | Unknown opcode; Sense Interrupt Status with nothing pending; a command refused because a seek is unacknowledged |
| `C0` | READY changed | Reported through Sense Interrupt Status after polling sees a change |

Three uses of abnormal termination are the crate's reading rather than
something a source states outright:

- A clean read or write that reaches EOT reports `40` with EN, because the
  crate has no terminal count. The exception is a read with SK set whose
  last sectors are skipped after data was read: it ends with `00` and no
  EN. See
  [Commands](commands.md#no-terminal-count).
- Read Track always reports `40`, even when it reads every sector cleanly.
  MAME does the same; Fuse reports normal termination.
- A disk change during a command reports `48`. This is the crate's policy
  for a host action, not a model of a READY transition. Both data sheets
  define code `C0` in ST0 as abnormal termination because READY changed
  during the command (1978 data sheet, printed p17; A/B data sheet,
  printed 5-12).

## ST1

| Bit | Name | When the crate sets it |
|---|---|---|
| `80` | EN, end of cylinder | A read or write reached EOT with no other status set; Read Track read EOT sectors; Scan ran out of sectors |
| `20` | DE, data error | A CRC error in the ID or data field, from the sector's recorded status |
| `10` | OR, overrun | The host missed a byte |
| `04` | ND, no data | No matching sector; Read ID found an ID with a CRC error or found none; Read Track met a sector whose ID differs from the command's; Write met a sector whose stored length is not 128 × 2^N; a parameter the crate cannot handle |
| `02` | NW, not writable | Write or Format on a write-protected disk |
| `01` | MA, missing address mark | Read ID found no ID; a sector has no data mark; Scan met a sector whose stored data is short or whose recorded ST1 has MA; a clocked read or Scan searched an empty track; Read Track on an empty or absent track, or with EOT = 0 or N greater than 7 |

Bit `40` and bit `08` are never set by the crate, except that a sector's
recorded ST1 is ORed into the result when a read finishes that sector, or
copied when Scan compares it. So any bit a disk image records there can
appear. The same goes for the recorded ST2, so a recorded WC or BC can
appear on a read that succeeds.

## ST2

| Bit | Name | When the crate sets it |
|---|---|---|
| `40` | CM, control mark | A read met a data mark of the other kind with SK clear; Read Track read a sector with a deleted mark; Scan met a deleted mark |
| `20` | DD, data error in data field | From the sector's recorded status, once its data has been read |
| `10` | WC, wrong cylinder | With ND: a sector on the track records a C that differs from the command's |
| `08` | SH, scan equal hit | Scan: every byte of the sector equalled the host's |
| `04` | SN, scan not satisfied | Scan: a byte broke the condition, or skipping deleted sectors took it past EOT |
| `02` | BC, bad cylinder | With WC: the differing recorded C is `FF` |
| `01` | MD, missing data mark | A sector has no data mark; for Scan, also stored data shorter than the sector or a recorded ST1 MA |

For reads and Scan, the crate decides WC and BC by looking at every sector
on the track. Write Data looks only at the first sector whose recorded R
matches the command's. A
real controller sets them as IDs pass the head during the search. On a
track where a wrong-cylinder ID comes before the matching one, Fuse and
MAME disagree about whether BC stays set; the crate reports neither bit
when the read succeeds. See
[Known gaps](known-gaps.md#wrong-cylinder-status-on-mixed-tracks).

The chip: WC goes with ND and means the recorded C differs from the one
asked for; BC also requires the recorded C to be `FF` (1978 data sheet,
printed p18). DE covers an ID or data CRC error (printed p17); DD covers
the data field only (printed p18). A missing data mark sets both MA and MD (A/B
data sheet, printed 5-12).

## ST3

See [Sense Drive Status](commands.md#sense-drive-status-04).

## When status becomes visible

A read reports only what it has met so far:

- A data mark mismatch (CM) counts from the moment the sector's first byte
  is offered.
- A data CRC error counts once the sector's last byte has been read or
  passed over.
- An ID CRC error counts before any data. For Read Track it counts once
  the sector's first byte has been offered.
- Nothing from a sector not yet reached is reported, and reaching the
  result early does not count as a re-read for the weak-sector model.

Tested by
`interrupted_read_reports_current_sector_instead_of_eventual_eot_or_error`,
`later_sector_interruption_reports_later_r_and_encountered_mark`,
`overrun_retains_encountered_control_mark_but_not_a_future_one`,
`track_does_not_publish_an_unvisited_later_id_crc` and
`abandoned_read_does_not_count_an_unvisited_future_marginal_sector`.

## The interrupt output

`interrupt` is a public boolean field. The host reads it and wires it to
whatever its board does with the controller's INT pin.

### What raises it

| Event | Notes |
|---|---|
| A seven-byte result becomes ready | Read Data, Read Deleted Data, Read Track, Read ID, Write Data, Write Deleted Data, Format Track and Scan, on success and on every error |
| A byte is wanted or ready during execution | Non-DMA mode only |
| A Seek or Recalibrate completes | Including one that fails at once because the drive is not ready |
| Polling sees a READY change | See [READY polling](timing-and-drive-interface.md#ready-polling) |

Specify, Sense Drive Status, Sense Interrupt Status and Invalid never raise
it.

### What lowers it

| Action | Notes |
|---|---|
| The host reads a data byte during a read's execution | Non-DMA mode |
| The host writes a data byte the controller asked for | Non-DMA mode |
| The host reads the first result byte of a seven-byte result | Not later bytes |
| The host issues Sense Interrupt Status | At once, even if other units have status waiting |

Reading the main status register never lowers it. Reading the one-byte
result of Invalid or Sense Drive Status does not lower it either. While a
seek is unacknowledged, every command except Sense Interrupt Status is
refused as Invalid, so a seek interrupt stays up through those refusals.

In a read, taking the last byte both lowers the byte interrupt and raises
the result interrupt. The crate lowers first, so the output ends high. In a
write, Scan or Format, the last byte lowers the output and the result
raises it again one byte time later.

Polling does not run during a transfer, so a READY change is queued before
one starts. It stays in its pending slot while the transfer runs. Byte
acknowledgements lower the output but do not discard it; Sense Interrupt
Status still reports it afterwards.

The chip:

- In non-DMA mode each byte raises the interrupt and reading the data
  register acknowledges it; the first result byte resets the completion
  interrupt (1978 data sheet, printed p11; NEC APC System Reference Guide,
  printed A3-12).
- Issuing Sense Interrupt Status resets the interrupt (1978 data sheet,
  printed p16).

Fuse clears the result interrupt at the last result byte, not the first.
The crate follows the manufacturer's text.

Tested by `non_dma_byte_request_raises_irq_and_data_read_acknowledges`,
`programmed_dma_mode_has_no_byte_irq`,
`read_data_completion_already_asserts_irq`,
`first_result_byte_acknowledges_completion_irq`,
`every_payload_byte_is_acknowledged_and_final_completion_remains_pending`,
`immediate_error_results_raise_completion_irq_and_acknowledge_on_first_byte`,
`queued_ready_attention_survives_payload_irq_acknowledgements`,
`result_irq_asserts_for_success_and_errors_and_first_byte_acknowledges` and
`sis_acknowledges_irq_without_discarding_other_drive_status`.

## Transfer mode

Bit 0 of Specify's last byte (ND) chooses the mode. It stays in force until
the next Specify or a reset.

| | Non-DMA (ND = 1) | DMA (ND = 0) |
|---|---|---|
| EXM during execution | Set | Clear |
| Interrupt per byte | Yes | No |
| How bytes move | Through the data register, paced by RQM | The same |

The crate has no DMA request, acknowledge or terminal count signals. In DMA
mode it changes only the two status behaviours above; bytes still move
through the data register. A host that uses DMA has no interface to build
on.

A new or reset controller is in non-DMA mode. That is the crate's default,
not an established power-on value. NEC's reset text does not settle it;
it says only that a reset leaves SRT, HUT and HLT unchanged (A/B data
sheet, printed 5-4). Fuse defaults to non-DMA and MAME keeps the last Specify.

The chip: ND selects non-DMA or DMA mode; in DMA mode execution uses the
request and acknowledge lines instead of a byte interrupt (1978 data sheet,
printed pp11 and 16; A/B data sheet, printed 5-4, 5-11 and 5-13).

Tested by `programmed_dma_mode_survives_an_intervening_drive_status_command`
and `shared_payload_engines_honour_programmed_mode_and_request_irq`.
