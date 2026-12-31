# Commands

This page describes each command as the crate implements it. "The chip"
marks what a published source says about the real part. "Tested by" names a
test in `crates/emu198x-nec-upd765a`. Short source names such as "1978 data
sheet" are expanded in [Sources](sources.md).

Byte values are hexadecimal. Result bytes are listed in the order the host
reads them. Status bit names are defined in
[Status registers and interrupts](status-and-interrupts.md).

## How a command runs

The host writes the first byte while the controller is idle. The crate
decodes the low five bits as the opcode and reads three flags from the top
of the byte:

| Bit | Name | Meaning in the crate |
|---|---|---|
| `80` | MT | Continue from side 0 to side 1 at the end of a track |
| `40` | MF | MFM when set, FM when clear |
| `20` | SK | Skip sectors whose data mark does not suit the command |

The second byte of most commands carries the unit select in bits 0 and 1
and the head select (HD) in bit 2.

| Low five bits | Command | Command bytes | Result bytes |
|---|---|---|---|
| `02` | Read Track | 9 | 7 |
| `03` | Specify | 3 | none |
| `04` | Sense Drive Status | 2 | 1 |
| `05` | Write Data | 9 | 7 |
| `06` | Read Data | 9 | 7 |
| `07` | Recalibrate | 2 | none; see Sense Interrupt Status |
| `08` | Sense Interrupt Status | 1 | 2, or 1 |
| `09` | Write Deleted Data | 9 | 7 |
| `0A` | Read ID | 2 | 7 |
| `0C` | Read Deleted Data | 9 | 7 |
| `0D` | Format Track | 6 | 7 |
| `0F` | Seek | 3 | none; see Sense Interrupt Status |
| `11` | Scan Equal | 9 | 7 |
| `19` | Scan Low or Equal | 9 | 7 |
| `1D` | Scan High or Equal | 9 | 7 |
| anything else | Invalid | 1 | 1 |

The crate ignores the top three bits when it picks the command. A Read
Track with MT or SK set is accepted and the bits have no effect.
`track_ignores_mt_and_sk_and_preserves_source` shows that `E2` is accepted
and reads the track; its single-sided image has no deleted marks, so it
cannot show that MT and SK do nothing. The chip: the 1978 data
sheet's command table (printed p8) fixes MT at 0 for Read Track and shows SK
as a variable bit, and its text (printed p14) says multi-track and skip
operations are not allowed. Neither says whether the part rejects or ignores
the bits. Fuse rejects `C2` and `E2` as invalid; MAME accepts them. See
[Reference comparisons](reference-comparisons.md#read-track-opcode-bits).

The seven-byte result is always ST0, ST1, ST2, C, H, R, N.

While a command is in its result phase the crate ignores writes to the data
register. Reading the data register when there is nothing to read returns
`FF`.

### No terminal count

The crate has no terminal count input. A read, write or scan runs until it
reaches the sector named by EOT, or until an error. Read Track instead
counts EOT sectors. The crate's source records that the +3 supplies no
terminal count.

When a read or write reaches EOT without terminal count and no other
status is set, the crate reports abnormal termination with EN: ST0 has `40`
set and ST1 has `80` set. This applies to a single-sector command too. A
skip at EOT, and a Scan whose last sector matched, end without EN.
The chip: the 1978 data sheet explains termination by terminal count
(printed p12), and its Table 2 (printed p13) gives the result C, H, R and N
only for commands the processor terminates. It defines EN as access beyond
the final sector (printed p17). It does not give the result for a command
that reaches EOT with no terminal count.

### An unacknowledged seek blocks other commands

After a Seek or Recalibrate completes, the crate rejects every command
except Sense Interrupt Status until Sense Interrupt Status has been issued.
A rejected command behaves as Invalid: one result byte, `80`. The pending
seek status is kept.

The chip: the 1978 data sheet (printed p16) requires Sense Interrupt Status
after a seek interrupt, and the Invalid section of the HTML transcription
of the A/B data sheet is recorded as saying the same; I could not check the
transcription. The A/B data sheet itself says the controller will not
accept a read or write command while any drive-busy bit is set (printed
5-11). Fuse relaxes
this rule and MAME accepts other commands; the crate does not follow them.
Nobody has measured which the hardware does.

A READY change does not set this block; only a Seek or Recalibrate
completion does. One Sense Interrupt Status lifts the block, even if other
units still have completed seeks waiting.

Tested by `unacknowledged_seek_rejects_other_command_without_losing_status`.

## Invalid

Any unrecognised opcode gives a one-byte result: ST0 = `80`. The controller
then accepts the next command. No interrupt is raised (the code does not
raise one; no test checks it).

The chip: the 1978 data sheet, printed pp9 and 16, gives an invalid command
a one-byte ST0 result with interrupt code 10 in binary: ST0 = `80`.

Tested by
`invalid_command_returns_one_status_byte_and_accepts_next_command`.

## Specify (`03`)

Bytes: `03`, SRT and HUT, HLT and ND.

| Field | Where | What the crate does with it |
|---|---|---|
| SRT | High four bits of byte 2 | Sets the step interval for Seek and Recalibrate |
| HUT | Low four bits of byte 2 | Ignored |
| HLT | High seven bits of byte 3 | Sets the head load wait, but only when the host supplies a motor level |
| ND | Bit 0 of byte 3 | 1 selects non-DMA mode, 0 selects DMA mode |

Specify has no result phase and raises no interrupt. The controller returns
to idle at once. The values persist until the next Specify or a reset.

Changing SRT during a seek changes intervals scheduled afterwards, not the
one in progress (tested by
`reprogramming_preserves_current_interval_and_reset_aborts_without_more_steps`).

Timing detail is in
[Timing and the drive interface](timing-and-drive-interface.md). Transfer
mode is in
[Status registers and interrupts](status-and-interrupts.md#transfer-mode).

Tested by `specify_command_returns_to_idle_without_result_phase`,
`specify_changes_seek_rate_and_distance_using_real_elapsed_ticks`,
`non_dma_mode_sets_execution_bit` and `dma_mode_clears_execution_bit`.

## Sense Drive Status (`04`)

Bytes: `04`, HD and unit. Result: ST3, one byte. No interrupt.

| ST3 bit | Name | Source in the crate |
|---|---|---|
| `80` | Fault | The Fault input; 0 if the host never set it |
| `40` | Write Protect | The Write Protect input; otherwise set when a mounted disk is read-only |
| `20` | Ready | The READY input; otherwise set when a disk is mounted |
| `10` | Track Zero | The Track Zero input; otherwise set when the crate's head counter is 0 |
| `08` | Two Side | The Two Side input; otherwise set when a disk is mounted |
| `04` | HD | Copied from the command |
| `03` | Unit | Copied from the command, before the drive-select mask |

The inputs are read from the physical drive the masked unit selects. The
result is latched when the last command byte arrives; later input changes do
not alter a result waiting to be read.

The inputs are logical levels. The crate does not model how the real part
multiplexes these lines on shared pins or when it samples them. See
[Known gaps](known-gaps.md#drive-status-lines).

Tested by `sds_inputs_are_independent_of_media_head_position_and_each_other`,
`sds_samples_selected_physical_inputs_and_latches_them`,
`two_side_ready_and_write_protect_are_independent_inputs` and
`external_unit_alias_selects_physical_ts_but_echoes_logical_unit`.

## Seek (`0F`)

Bytes: `0F`, HD and unit, NCN (the target cylinder).

The controller returns to idle as soon as the last byte arrives and sets
the unit's busy bit in the main status register. The seek then runs in the
background. Its result is collected with Sense Interrupt Status.

1. If the unit is already seeking, the new command is ignored.
2. If the unit is not ready, the seek ends at once with ST0 = `68` plus the
   HD and unit bits (abnormal termination, seek end, not ready). The present
   cylinder number does not change.
3. If the present cylinder number already equals NCN, the seek ends at once
   with ST0 = `20` plus the HD and unit bits.
4. Otherwise the first step happens immediately. Each step moves the unit's
   present cylinder number and the physical head by one. Further steps
   follow at the programmed step interval. The seek completes one interval
   after the last step.
5. If READY drops while the unit is seeking, the seek ends with ST0 = `68`
   plus the HD and unit bits (pinned by
   `readiness_and_t0_use_logical_samples_while_aliases_move_one_physical_head`).
   No test pins step 1.

Completion raises the interrupt and stores ST0 for Sense Interrupt Status.

A reset abandons a seek in progress: no further steps and no completion
interrupt. The unit keeps its present cylinder number and the head stays
where it is.

The chip: the 1978 data sheet (printed p15) describes stepping by comparing
the new cylinder number with the present one, and specifies not ready with
interrupt code 01 for a seek started on a drive that is not ready. Step
spacing is (16 − SRT) ms at an 8 MHz clock, doubled at 4 MHz (printed
pp15–16).

The crate's schedule (first step immediate, completion one interval after
the last) follows Fuse. MAME's step and completion offsets differ slightly.
No hardware measurement says which is right. See
[Reference comparisons](reference-comparisons.md#seek-timing).

Tested by
`physical_and_logical_position_change_one_step_at_each_rational_boundary`,
`initially_not_ready_seek_reports_error_for_each_drive_and_same_cylinder`,
`initially_not_ready_seek_preserves_last_ready_position`,
`seek_uses_masked_drive_readiness_and_echoes_requested_unit`,
`alias_seek_steps_from_its_own_pcn_to_physical_track_eight` and
`a_programmed_step_takes_the_same_time_at_any_host_clock`.

## Recalibrate (`07`)

Bytes: `07`, unit.

The controller returns to idle and sets the unit's busy bit, as for Seek.
If the unit is already seeking, the command is ignored, as for Seek.
Otherwise the unit's present cylinder number is set to 0 at once.

1. If the unit is not ready, the command ends at once with ST0 = `68` plus
   the unit bits. The physical head does not move.
2. Before each step the crate tests Track Zero: the host's input if set,
   otherwise whether its own head counter is 0. If Track Zero is asserted
   the command ends with ST0 = `20` plus the unit bits.
3. Otherwise the head steps out by one and the crate waits one step
   interval.
4. After 77 steps without Track Zero the command ends with ST0 = `70` plus
   the unit bits (abnormal termination, seek end, equipment check).
5. If READY drops during the search, the command ends with ST0 = `68` plus
   the unit bits.

ST0 carries only the two unit bits for Recalibrate; the head bit is 0.

The chip: the 1978 data sheet (printed p16) applies the Seek rule about
READY to Recalibrate. The same page gives the 77-step limit: if Track Zero
is still low after 77 step pulses, the controller sets SE and EC and ends
the command abnormally. EC is defined on printed p17, and the A/B data
sheet repeats the limit (printed 5-12).

A reset abandons a recalibrate in progress: no further steps and no
completion interrupt. The unit keeps its present cylinder number and the
head stays where it is.

MAME also returns `68` for a Recalibrate on a drive that is not ready. Fuse
reports it as a READY change instead; the crate does not.

Tested by
`recalibrate_checks_t0_before_steps_and_terminates_after_seventy_seven`,
`no_track_zero_search_emits_exactly_seventy_seven_physical_steps`,
`initially_not_ready_recalibrate_returns_abnormal_seek_end_and_retains_busy`,
`initially_not_ready_recalibrate_preserves_physical_position` and
`recalibrate_clears_only_selected_logical_pcn`.

## Sense Interrupt Status (`08`)

Bytes: `08`.

The crate keeps one pending status slot per logical unit. A slot is filled
by a Seek or Recalibrate completion or by a READY change. A READY change
fills only an empty slot. A Seek or Recalibrate completion replaces
whatever the slot holds, so a waiting READY-change status is lost.

- If any slot is full, the result is two bytes: that unit's ST0, then its
  present cylinder number. The lowest-numbered full unit is reported and its
  slot emptied.
- If no slot is full, the result is one byte: ST0 = `80`. There is no
  second byte.

Issuing the command lowers the interrupt output immediately, even when
other units still have status waiting. A later completion raises it again.
It also lifts the block described under
[An unacknowledged seek blocks other commands](#an-unacknowledged-seek-blocks-other-commands).

A unit's busy bit in the main status register stays set from the start of a
seek until the host reads the ST0 byte of the Sense Interrupt Status that
reports it. It is clear by the time the present cylinder number is read.

The chip:

- Sense Interrupt Status returns ST0 and the present cylinder number; an
  invalid command returns ST0 alone (1978 data sheet, printed p9).
- Issuing Sense Interrupt Status resets the interrupt signal (1978 data
  sheet, printed p16).
- The busy bits clear through Sense Interrupt Status. This is recorded
  from the Seek section of the HTML transcription of the A/B data sheet,
  which I could not check; neither held data sheet says it.
- Neither data sheet describes Sense Interrupt Status with nothing pending.
  The crate treats it as Invalid, as Fuse and MAME do. Fuse's own comment
  cites a later Intel controller for this, not the µPD765A.

Reference emulators differ on two points. Fuse keeps the interrupt high
until every pending status is drained, and clears busy when the seek
completes. MAME lowers the interrupt when the command is written and clears
busy after the ST0 byte. The crate matches the data sheet and MAME.

Tested by `no_pending_interrupt_returns_one_byte_then_accepts_a_command`,
`querying_before_seek_completion_keeps_the_seek_active`,
`completed_seeks_keep_two_bytes_and_drain_in_drive_order`,
`sis_acknowledges_irq_without_discarding_other_drive_status`,
`completed_seek_busy_clears_on_st0_before_pcn` and
`sis_clears_only_its_own_logical_drive_busy`.

## Read ID (`0A`)

Bytes: `0A` with MF, then HD and unit. Result: seven bytes. The result
raises the interrupt.

| Case | ST0 | ST1 | C H R N |
|---|---|---|---|
| ID found | `00` + HD, unit | `00` | As recorded in the sector's ID |
| ID found with an ID CRC error | `40` + HD, unit | `24` (DE, ND) | As recorded |
| No ID on the track, no such track or side, or no disk with READY high | `40` + HD, unit | `05` (MA, ND) | Filler: physical cylinder, head, `01`, `02` |
| Drive not ready | `48` + HD, unit | `00` | Filler, as above |

ST2 is always `00`. The filler bytes on failure are not a hardware
promise.

An ID CRC error is a sector whose recorded ST1 has DE set and whose
recorded ST2 has DD clear. A sector with both set has a data CRC error,
which Read ID ignores. See [Disk model](disk-model.md#crc-errors).

### Which ID is returned

It depends on whether the host has supplied a motor level for the drive.

**Without a motor level** the crate keeps one cursor per physical drive,
shared by every track and side. Each Read ID returns the sector at the
cursor, taken modulo the number of sectors on the track under the head, and
advances the cursor. The result is immediate. Inserting or ejecting a disk,
formatting a track or resetting the controller sets the cursor to 0; a Seek
does not.

**With a motor level** the search is clocked:

1. The crate waits the head load time from Specify, if it is not zero.
2. It then waits for the next ID to pass the head. The crate has no angular
   positions for sectors, so it spreads the track's IDs evenly round the
   revolution in recorded order, each at the middle of its share.
3. If the index passes twice without an ID, the result is the "no ID" row
   above.
4. If READY drops or the disk is ejected during the search, the result is
   the "not ready" row.

During a clocked search the main status register reads `10`: busy, with no
request and no execution-mode bit.

The chip: Read ID returns the first ID it meets (1978 data sheet, printed
p14). DE marks a CRC error and ND is set when Read ID cannot read an ID
without error (printed p17). MA means no ID address mark was found before
the index passed twice (A/B data sheet, printed 5-12).

MAME sets MA as well as DE and ND for an ID CRC error. Fuse sets DE and ND.
The crate does not set MA: an ID that was found with a bad CRC is not a
missing mark.

Tested by `read_id_on_empty_track_reports_missing_id`,
`read_id_on_absent_track_reports_missing_id`,
`read_id_on_absent_head_reports_missing_id`,
`read_id_without_image_cannot_report_success`,
`read_id_reports_id_crc_and_keeps_data_errors_out_of_results`,
`ready_low_rejects_a_mounted_id_without_advancing_the_cursor`,
`recorded_order_duplicate_ids_and_physical_drive_cursors_remain_distinct`,
`elapsed_time_selects_the_next_recorded_id_and_repeats_after_one_turn`,
`head_load_can_advance_past_an_id_before_search_starts`,
`missing_id_waits_for_two_index_crossings_after_head_load` and
`ready_loss_or_eject_ends_a_search_with_not_ready_and_result_irq`.

## Read Data (`06`) and Read Deleted Data (`0C`)

Bytes: opcode with MT, MF and SK; HD and unit; C; H; R; N; EOT; GPL; DTL.
GPL is ignored.

Read Data wants sectors with a normal data mark. Read Deleted Data wants
sectors with a deleted data mark. Otherwise the two are the same.

### Starting

1. If the drive is not ready, the command ends at once: ST0 = `48` plus HD
   and unit, ST1 = ST2 = `00`. No data is offered.
2. If N is greater than 7, the command ends with ST1 = `04` (ND). This is a
   limit of the crate, not a claim about the chip; the 1978 data sheet does
   not define every value of N.

The chip: a read issued to a drive that is not ready sets NR (A/B data
sheet, printed 5-12).

### Finding the sector

The crate looks on the physical track under the head, on the side HD
selects, for the first sector whose recorded C, H, R and N all equal the
command's. The command's H is compared with the recorded ID; it does not
choose the side.

| What the crate finds | Result | Data offered |
|---|---|---|
| No sector matches | ST1 `04` (ND). ST2 gains `10` (WC) if any sector on the track records a different C, and `02` (BC) as well if such a sector records C = `FF` | None |
| The matching sector has an ID CRC error | ST1 `20` (DE), ST2 `00` | None |
| The matching sector has no data mark (recorded ST2 bit 0) | ST1 `01` (MA), ST2 `01` (MD) | None |
| The data mark is the wrong kind and SK is set | The sector is skipped; see below | None from this sector |
| The data mark is the wrong kind and SK is clear | The sector is read. ST2 gains `40` (CM) and the command ends after this sector | The whole sector |
| Otherwise | The sector is read | The whole sector |

The checks run in that order. An ID CRC error therefore wins over a wrong
data mark, whatever SK says.

The chip:

- The command's C is compared with the recorded ID, not the head position.
  WC reports a recorded C that differs; BC reports a recorded C of `FF`
  that differs (1978 data sheet, printed p18). The text on printed p12
  speaks of matching the sector number only.
- H is the head number recorded in the ID and HD is the head select. The
  command table says H equals HD in command words (printed p9), so a
  command where they differ is outside what the data sheet describes.
- The data sheet's text speaks of matching the sector number. Fuse and MAME
  both compare all four ID bytes, and the crate does too.
- The data sheet says the controller checks the CRC after reading the ID
  and data fields, and that a CRC error sets DE and ends Read Data
  (printed p12). It does not say whether the controller stops before the
  data field; the crate stops there, as MAME does. DE covers an ID or data
  CRC error (printed p17); DD covers the data field only (printed p18).
- A missing data mark sets both MA and MD (A/B data sheet, printed 5-12).
  MAME also sets MA and MD and stops before any data. Fuse also stops
  before any data but sets only MD (from reading its source, not a run).
- With SK set, Read Data skips a sector with a deleted mark and reads the
  next; Read Deleted Data does the converse (1978 data sheet, printed
  pp12–13).

### Transferring

Each sector offers 128 × 2^N bytes. If the image holds fewer bytes than
that, the crate repeats the last stored byte to fill the sector, or sends
zeros if none are stored. This padding is the crate's invention and says
nothing about what a short field looks like on a real disk.

When N is 0 and DTL is not 0, the host is offered only the first DTL bytes,
to a maximum of 128. The crate then passes over the rest of the 128-byte
field at the normal byte rate without asking the host for anything, and
applies the sector's CRC status when the field ends. When N is not 0, DTL
is ignored. When N is 0 and DTL is 0, the crate offers all 128 bytes; that
case is unresolved (see [Known gaps](known-gaps.md#n--0-with-dtl--0)).

The chip: with N = 0, DTL limits the bytes sent to the host while the
controller still reads the whole field and checks its CRC (1978 data sheet,
printed p12).

If the host misses a byte, the command ends with ST1 gaining `10` (OR). R
in the result is the sector being read at the time. Status from sectors not
yet reached is not reported. A data CRC error is reported only once its
field has been read to the end.

### After each sector

1. If the sector had a data CRC error, the command ends. ST1 and ST2 gain
   the sector's recorded status bits, so ST2 has `20` (DD), and ST1 has
   `20` (DE) only when the recorded ST1 has it. No test covers a sector
   recorded with DD alone.
2. If CM was set, the command ends.
3. If R is less than EOT, R goes up by one and the next sector is sought.
4. If R equals EOT, MT is set and the head is 0, the crate switches to head
   1, sets R to 1, sets the command's H to 1 and sets HD in ST0. The search
   continues on side 1.
5. Otherwise the command ends at EOT. If no status bits are set, ST1 gains
   `80` (EN).

So a clean read that reaches EOT ends with ST0 = `40` plus HD and unit,
ST1 = `80`, ST2 = `00`, then C, H, R and N, where R is the last sector
read. The crate does not advance C or reset R.

If side 1 holds no matching sector, the command ends with ND and HD set,
for example `44 04 00 C 01 01 N`, after side 0's data has been sent
(`absent_recorded_side_fails_after_side_zero_payload_and_recovers`).

The chip: with MT set, the controller continues from the last sector of
side 0 to sector 1 of side 1 (A/B data sheet, printed 5-13).

### Skipped sectors

A skipped sector offers no bytes. After skipping, the crate moves on as in
steps 3 and 4 above. If neither applies, step 5 does not: the command ends
as described below, without EN.

If every sector up to EOT is skipped and nothing was read, the result is
ST0 = `40` plus HD and unit, then `04 00 C H R N`, with R as given in the
command. The tests pin this only with R = EOT, where the two readings of R
coincide. If sectors were read
first and the last ones are skipped, the result is normal termination with
R one past the last sector visited: for example `00 00 00 00 00 03 02`
after reading sector 1 and skipping sector 2 with EOT = 2.

Both results are conventions the crate keeps. The data sheet does not state
them and the reference emulators disagree. See
[Known gaps](known-gaps.md#read-data-when-every-sector-is-skipped).

### Result C, H, R and N

C and N are the command's. R is the sector the command stopped on, except
in the skip cases above. H is the
command's H, which the MT switch may have changed to 1. ST0's HD bit shows
the physical side.

### Read timing

In non-DMA mode the main status register shows `70` while a sector is
being transferred and no byte is waiting, and `F0` when one is. During a
clocked ID search it shows `30`.

Without a motor level, the first
byte of the command's first sector is offered 39 byte times (MFM) or 19
byte times (FM) after the command starts. Later sectors add no gap: the
next sector's first byte is due one byte time after the previous sector's
last byte (`non_opted_in_host_keeps_contiguous_byte_slots`). Bytes then
arrive every
32 µs (MFM) or 64 µs (FM). A late read does not move the next byte. If a
byte is still waiting when the next is due, the command ends with OR.

With a motor level, the command first waits the head load time and
then waits for the wanted ID to rotate under the head. If the index passes
twice first, the command ends with ST1 = `04` (ND), or `01` (MA) when the
track holds no sectors, plus WC and BC as above. Once the ID is found the
39 byte times (19 in FM) above follow. Later sectors are found the same
way, without a second head load wait. That includes the sector after one
that SK skips, and the first on side 1.

While the motor level is low the disk does not turn, so a clocked search
waits until the motor runs again, READY drops or
the disk is ejected.

See [Timing and the drive interface](timing-and-drive-interface.md) for
what these intervals rest on.

### Weak sectors

Re-reading a sector can return different bytes when the image stores
several copies of it, or when it has a recorded data CRC error. See [Disk model](disk-model.md#weak-sectors).

### Tests

- Matching: `read_sector_by_id_not_position`,
  `wrong_recorded_head_is_rejected_and_matching_request_recovers`,
  `wrong_recorded_size_is_rejected_and_matching_request_recovers`,
  `later_exact_duplicate_is_not_hidden_by_wrong_head_or_size`,
  `requested_id_head_does_not_select_the_physical_side`.
- Cylinder: `read_data_rejects_wrong_cylinder`,
  `read_data_rejects_bad_cylinder`,
  `matching_nonphysical_and_ff_headers_are_readable`,
  `absent_requested_r_still_reports_encountered_wrong_cylinder`.
- Marks and skips: `read_deleted_data_matches_dam_then_ddam`,
  `all_skipped_sectors_do_not_become_clean_eot`,
  `skipped_eot_after_data_retains_existing_next_r_result`.
- CRC: `data_reads_reject_id_crc_before_payload_and_recover_without_changing_media`,
  `data_reads_transfer_clean_and_data_crc_fields_before_result`,
  `data_reads_do_not_transfer_later_bad_id_or_publish_its_data_mark`.
- EOT and MT: `read_data_reaches_eot_without_terminal_count`,
  `multisector_read_retains_final_sector_at_eot`,
  `crc_and_control_mark_at_eot_do_not_gain_en`,
  `mt_reads_side_zero_then_sector_one_on_side_one`,
  `mt_off_and_starting_side_one_do_not_wrap_back_to_side_zero`,
  `skipped_side_zero_eot_continues_on_side_one`.
- DTL: `zero_n_sends_dtl_prefix_then_drains_the_complete_field`,
  `crc_status_waits_for_the_unseen_suffix`,
  `nonzero_n_and_full_dtl_keep_the_full_payload`.
- Result H: `completed_read_and_crc_error_return_id_head_while_st0_keeps_physical_head`,
  `interrupted_read_returns_requested_id_head`.
- READY and size: `read_data_samples_physical_ready_and_recovers`,
  `all_out_of_model_sizes_are_rejected_before_payload_or_media_lookup`.
- Pacing and overrun: `first_read_request_waits_for_pre_data_interval`,
  `missing_first_or_later_read_deadline_reports_overrun_not_eot`,
  `interrupted_read_reports_current_sector_instead_of_eventual_eot_or_error`.
- Clocked search: `search_waits_for_the_requested_id_and_repeats_after_one_turn`,
  `missing_sector_and_blank_track_end_at_the_second_index`,
  `later_sector_follows_recorded_order_and_wraps_at_index`,
  `read_deleted_data_waits_for_each_id`,
  `missing_deleted_sector_ends_at_the_second_index`,
  `a_read_looks_for_the_next_id_from_where_it_skipped_a_sector`,
  `multitrack_read_finds_the_second_side_at_the_same_angle`,
  `single_density_commands_wait_for_their_ids`.

The missing data mark case has no test in this repository. See
[Verification](verification.md#behaviour-with-no-test-in-this-repository).

## Read Track (`02`)

Bytes: `02` with MF; HD and unit; C; H; R; N; EOT; GPL; DTL. The crate
ignores MT, SK, GPL and DTL.

Read Track reads sectors in the order the image stores them, starting from
the first. EOT is a count of sectors to read, not a sector number. If EOT
is larger than the number of sectors, the crate wraps to the first sector
again.

| Case | ST0 | ST1 | Data |
|---|---|---|---|
| Drive not ready | `48` + HD, unit | `00` | None |
| No disk, with READY high | `48` + HD, unit | `00` | None |
| N greater than 7, EOT = 0, an empty track, or a track the image does not hold | `40` + HD, unit | `01` (MA) | None |
| EOT sectors read | `40` + HD, unit | `80` (EN) plus the bits below | EOT × 128 × 2^N bytes |

With a motor level, the command waits the head load time, then for the
index, and then takes each ID as it comes round. A track with no IDs ends it
at the next index. A drive that is not ready, an empty drive, N greater than
7 and EOT = 0 end it at once. Without a motor level it starts at the first
stored sector straight away. See
[Rotation](timing-and-drive-interface.md#rotation).

Each sector offers 128 × 2^N bytes, using the command's N whatever the
sector records. Short stored data is padded with zeros and long data is
cut. As for Read Data, this padding is not a model of a real field.

Status builds up as the command runs:

- **ND** (`04`) is recomputed at each sector. It is set when that sector's
  recorded C, H, R and N differ from the command's, and cleared when they
  match. The value in the result reflects the sector the command was on
  when it ended, even if the host had read only part of it.
- Any status bits the image records for a sector, **DE** (`20` in ST1) and
  **DD** (`20` in ST2) included, are added to ST1 and ST2 once that sector
  has been read to the end; only ND is worked out again at the next
  sector. Reading continues past the error.
- **CM** (`40` in ST2) is set when a sector with a deleted mark is read.
- An ID CRC error on the sector being read is kept even if the host then
  misses a byte. A data CRC error on a sector not yet read to the end is
  not reported.

ST0 always has `40` set at the end of a Read Track, including a clean one.
The result C, R and N are the command's. H is the physical head.

A missed byte ends the command with ST1 gaining `10` (OR).

The chip: Read Track keeps reading after CRC errors and stops after the
number of sectors EOT gives (1978 data sheet, printed p14). The data sheet
does not settle how long each status bit lasts or every result byte.

MAME agrees with the crate on every payload and result byte in the cases
compared. Fuse differs on several: it clears DE at the next ID, reports
normal termination, increments R, and honours DTL for N = 0. See
[Reference comparisons](reference-comparisons.md#read-track).

The crate reads only the sector data the image holds. It never makes up
gaps, marks or CRC bytes. See
[Known gaps](known-gaps.md#read-track-and-raw-track-content).

Tested by `track_reads_physical_order_and_eot_count_not_sorted_ids`,
`track_ignores_mt_and_sk_and_preserves_source`,
`track_errors_continue_to_next_sector`,
`empty_and_missing_track_have_bounded_error_results`,
`read_track_samples_physical_ready_and_recovers`,
`track_overrun_keeps_completed_crc_errors_but_not_future_errors`,
`track_interior_overrun_retains_encountered_id_crc`,
`track_interior_overrun_defers_data_crc_until_completion`,
`read_track_keeps_its_existing_full_field_contract`,
`fully_drained_crc_observations_preserve_order_and_recover`,
`field_boundary_observations` and
`missing_track_entry_is_present_media_and_recovers`.

The last three record what the crate does; their own headers say they are
not an oracle for the disputed values.

The wait for the index is tested by
`read_track_starts_at_the_index_and_takes_ids_as_they_pass`,
`read_track_loads_the_head_before_it_looks_for_the_index` and
`read_track_ends_on_the_second_index_of_a_track_without_ids`.

## Write Data (`05`) and Write Deleted Data (`09`)

Bytes: opcode with MT and MF; HD and unit; C; H; R; N; EOT; GPL; DTL. The
crate ignores GPL and SK.

In the crate the two commands differ only in the data mark they leave on the
sector (normal for `05`, deleted for `09`).

### Starting

The crate finds the first sector on the physical track whose recorded R
equals the command's, then checks it.

| Check, in order | Result |
|---|---|
| No disk in the drive | ST0 `48` + HD, unit; ST1 `00` |
| The disk is write-protected | ST1 `02` (NW) |
| No sector with that R | ST1 `04` (ND) |
| Recorded C differs | ST1 `04`, ST2 `10` (WC), plus `02` (BC) if the recorded C is `FF` |
| Recorded H or N differs, or N is greater than 7 | ST1 `04` |
| The sector has an ID CRC error | ST1 `20` (DE) |
| Stored data length is not 128 × 2^N | ST1 `04` |
| N = 0 and DTL = 0 | ST1 `04` |

All of these end the command with ST0 bit `40` set and change nothing on
the disk.

Two of these are limits of the crate. It will not write a sector whose
stored length differs from its size code, because it cannot rewrite a
truncated sector or one holding several copies as if it were ordinary. And
it selects the sector by R first and then checks C, H and N, so a later
sector with the same R and the right C, H and N is not found.

Without a clocked search the crate does not test the READY input here, only
whether a disk is mounted. See
[Known gaps](known-gaps.md#ready-is-not-sampled-by-every-command).

### Transferring

The host supplies 128 × 2^N bytes, or DTL bytes (at most 128) when N is 0.

1. The first byte is requested 38 byte times (MFM) or 18 (FM) after the
   sector is selected. This stands for the gap, sync and data mark between
   the ID and the data.
2. At the end of that wait the crate checks for the disk and write
   protection again. It then records the new data mark and marks the sector
   as having a data CRC error, before asking for any byte.
3. Each byte the host writes goes into the image at once. The host has one
   byte time to supply each. Write protection is checked again at each
   byte; if it is set, the command ends with ST1 = `02` and that byte is not
   written.
4. If the host misses a byte, the command ends with ST1 = `10` (OR). The
   bytes already written stay, with the new mark and the CRC error.
5. At the end of the last byte's slot, the crate checks write protection
   once more. If writing is still allowed, it fills any remainder of an
   N = 0 field with zeros, clears the CRC error and keeps the mark. If not,
   the command ends with ST1 = `02` and the sector keeps the CRC error.

A complete write therefore replaces a deleted mark or a bad data CRC. An
interrupted one leaves a sector that reads back with a data CRC error.

The chip: Write Deleted Data is the same as Write Data except that it
writes a deleted data mark at the start of the data field (1978 data sheet,
printed p13). Fuse and MAME both write the mark before taking the first
host byte.

### After each sector

- If R is less than EOT, R goes up by one and the next sector starts.
- If R has reached EOT, MT is set and the head is 0, the crate moves to
  head 1, sector 1.
- The checks under [Starting](#starting-1) run again for each later
  sector.
- Otherwise the command ends with `40 80 00` and result C + 1, R = 1. With
  MT set, the result H and ST0's HD bit return to 0.

That result follows Fuse. MAME returns the original C, H and R. The data
sheet's Table 2 covers only commands ended by terminal count. See
[Known gaps](known-gaps.md#result-c-h-and-r-when-a-write-ends-at-eot).

### Clocked search

With a motor level for the drive, either command waits the head load time
and then for the wanted ID to rotate under the head before step 1 above.
Later sectors, on either side, are found the same way without a second head
load wait. If the index passes twice
first, the command ends with ST1 = `04`, plus WC and BC in ST2 if the first
sector with that R has the wrong C. A sector whose R matches but whose C, H
or N differs counts as not found, so in a clocked search those cases also
end only at the second index. READY low at the start, or lost during the
search, ends it with ST0 `48`; write protection ends it with ST1 = `02`.
The sector is not written in any of these cases, and sectors before it stay
written.

A write with N greater than 7, no disk or write protection set does not
search. It goes straight to the checks under Starting.

### Tests

`write_data_reads_back_and_preserves_other_sectors`,
`writes_use_physical_track_head_and_drive_alias`,
`write_direction_readiness_and_overrun_are_enforced`,
`write_errors_identify_missing_media_sector_and_wrong_chrn`,
`write_protection_is_reported_and_prevents_mutation`,
`complete_write_replaces_deleted_mark_and_bad_data_crc`,
`multitrack_write_advances_to_second_head`,
`write_rejects_id_crc_and_unrepresentable_sector_lengths`,
`zero_size_code_uses_dtl_and_pads_remaining_data_field`,
`first_write_request_follows_the_pre_data_gap`,
`preamble_rechecks_write_protection_before_changing_the_mark`,
`deleted_write_read_mark_and_skip_matrix`,
`normal_write_replaces_deleted_mark`,
`deleted_partial_overrun_preserves_mark_prefix_and_crc_error`,
`zero_byte_overrun_writes_deleted_mark_before_first_host_byte`,
`first_write_request_waits_for_the_id_and_keeps_the_byte_cadence`,
`missing_write_id_reaches_the_second_index_without_changing_the_image`,
`protection_and_ready_changes_abort_before_any_media_mutation`,
`every_write_waits_for_each_id`,
`multitrack_write_waits_on_the_second_side` and
`missing_later_write_keeps_the_sector_already_written`.

## Format Track (`0D`)

Bytes: `0D` with MF; HD and unit; N; SC (sectors per track); GPL; D (the
fill byte).

The track formatted is the one under the head on the side HD selects.

### Starting

| Check, in order | ST0 | ST1 |
|---|---|---|
| Drive not ready | `48` + HD, unit | `00` |
| No disk | `48` + HD, unit | `00` |
| Write-protected | `40` + HD, unit | `02` (NW) |
| The image has no such track, N is greater than 7, or SC is 0 | `40` + HD, unit | `04` (ND) |
| The layout does not fit one revolution | `40` + HD, unit | `04` (ND) |

A track fits when 146 + SC × (62 + 128 × 2^N + GPL) is at most 6250 bytes
in MFM, or 73 + SC × (33 + 128 × 2^N + GPL) is at most 3125 in FM. These
figures model a 250 kbit/s, 300 rpm track. The rejection is a limit of the
crate; I have no source for what the chip does with a layout that does not
fit.

All of these leave the disk unchanged. The result C, H and R are 0 and N is
the command's.

The chip: a Format Track started when the drive is not ready ends
abnormally (1978 data sheet, printed p14). MAME also checks READY before
write protection and returns ST0 `48`.

### Transferring

With a motor level, a format that passes the checks above waits the head
load time and then for the index. During that wait READY low or an ejected
disk ends it with ST0 = `48`, and write protection ends it with ST1 = `02`,
with the track unchanged. Without a motor level it begins at once.

For each sector the host supplies four bytes: C, H, R and N for that
sector's ID.

1. The first byte is requested after 162 byte times in MFM (146 + 16) or
   80 in FM (73 + 7).
2. The host has one byte time for each of the four bytes. A missed byte
   ends the command with ST1 = `10` (OR).
3. When the fourth byte arrives the crate writes the sector into the image
   at that position on the track: the four ID bytes as given, 128 × 2^N
   bytes of D using the command's N, and no error or deleted status.
4. Each sector's first byte is requested one sector's length after the
   previous sector's first byte was requested, however quickly the host
   answered, so slow service does not stretch the track.
5. After the last sector the crate waits for the next index, or without a
   motor level for the rest of one revolution's bytes,
   then removes any sectors of the old track beyond SC and ends normally.

The N in the command sets the data length. The N the host supplies in each
ID is recorded but does not change the length.

Sectors already written stay written if the command ends early. The crate
commits a sector only when its fourth ID byte arrives; it does not model a
partly written ID or what is left of the old track. No source says when the
real part commits an ID. Fuse also commits after the fourth ID byte.

Write protection is checked again at every byte and every deadline, and
ends the command with ST1 = `02`. Ejecting the disk ends it with ST0 =
`48` + HD, unit.

### Result

| Ending | ST0 | C H R N |
|---|---|---|
| Normal | `00` + HD, unit | The last ID supplied, with R + 1 (`FF` wraps to `00`) |
| Abnormal, after at least one whole ID | `40` or `48` + HD, unit | The last whole ID supplied, R unchanged |
| Abnormal, before any whole ID | `40` or `48` + HD, unit | `00 00 00` and the command's N |

The chip: the command's N sets the data length, each supplied C, H, R and N
is recorded as given, D fills every data field, and the result R is one
more than the last (1978 data sheet, printed p14). OR is defined on printed
p17 and NW on printed p18. The result after an abnormal end has no source; it is what the
crate does.

### Tests

`format_read_id_and_data_agree_and_other_tracks_survive`,
`format_uses_physical_selection_and_command_size_not_id_fields`,
`format_protection_readiness_and_bounds_fail_without_mutation`,
`format_readiness_direction_and_overrun_are_enforced`,
`completed_format_sector_survives_overrun_and_media_ejection`,
`standard_plus3_format_fills_nine_sectors_without_host_latency_drift`,
`fm_format_uses_slower_byte_period_and_preserves_sector_order`,
`external_protection_blocks_format_start_id_mutation_and_final_truncation`,
`not_ready_mounted_image_rejects_format_without_execution`,
`ready_assertion_after_rejection_allows_a_fresh_format`,
`format_success_preserves_authored_ids_and_command_sized_filler`,
`format_runs_from_one_index_to_the_next` and
`format_can_stop_before_the_index_without_touching_the_track`.

## Scan Equal (`11`), Scan Low or Equal (`19`), Scan High or Equal (`1D`)

Bytes: opcode with MT, MF and SK; HD and unit; C; H; R; N; EOT; GPL; STP.
GPL is ignored.

Scan compares a sector on the disk with bytes the host supplies. It never
changes the disk.

### Starting

| Check | Result |
|---|---|
| N greater than 7, or STP not 1 or 2 | ST1 `04` (ND) |
| No disk | ST0 `48` + HD, unit |
| No sector with the command's C, H, R and N | ST1 `04`, plus WC and BC in ST2 as for Read Data |
| The sector has an ID CRC error | ST1 `20` (DE) |
| The sector has a deleted mark and SK is set | The sector is skipped and ST2 gains `40` (CM) |
| Stored data shorter than 128 × 2^N, or recorded ST1 bit 0 set | ST1 `01` (MA), ST2 `01` (MD) |

If skipping carries R past EOT, the command ends with ST0 `40`, ST1 `80`
(EN) and ST2 `44` (CM and SN).

Without a motor level the crate does not test the READY input for Scan, only
whether a disk is mounted.

With a motor level, Scan waits the head load time and then for the ID of
each sector, as Read Data does. If the index passes twice first, the command
ends with ST1 = `04`, or `01` when the track holds no sectors, plus WC and
BC. READY low at the start or during a wait ends it with ST0 `48`. While it
waits the main status register shows `30`.

### Comparing

The host supplies 128 × 2^N bytes for each sector. The first is requested
after 38 byte times (MFM) or 18 (FM); each has one byte time. A missed byte
ends the command with ST1 = `10` (OR).

Two ST2 bits record the comparison for the current sector:

- **SH** (`08`, scan equal hit) starts set and is cleared by the first byte
  where disk and host differ.
- **SN** (`04`, scan not satisfied) starts clear and is set by the first
  byte that breaks the command's condition. A later byte cannot clear it.

| Command | A byte breaks the condition when |
|---|---|
| Scan Equal | disk ≠ host |
| Scan Low or Equal | disk > host |
| Scan High or Equal | disk < host |

A byte of `FF` is compared like any other; the crate treats no value as a
wildcard.

### After each sector

1. If the sector has a recorded CRC error, the command ends abnormally with
   that status.
2. If SN is clear, the condition held for the whole sector. The command
   ends normally and the result R is this sector.
3. If the sector has a deleted mark and SK is clear, the command ends
   normally with CM set, whatever SN says.
4. Otherwise R goes up by STP. If that is at most EOT the next sector is
   compared, after the checks under [Starting](#starting-3) run again for
   it. If R was exactly EOT, MT is set and the head is 0, the scan
   moves to head 1, sector 1.
5. Otherwise the command ends with ST0 `40`, ST1 `80` (EN) and SN set.

With STP = 2, a scan can step over EOT without landing on it. It then ends
at step 5 without the MT switch.

The chip: the 1978 data sheet's Scan section and Table 4 (printed p15)
define the comparison of each disk byte with the processor's byte and the
SH and SN results. Table 4 gives SN and SH for each scan's three outcomes,
and matches the crate's conditions.

Fuse stops after the first sector that satisfies the scan, as the crate
does. MAME 0.289 carries on to EOT, reverses the two inequalities, reports
CM on normal data and ignores STP. The crate does not follow MAME. Fuse has
its own faults when the scan continues past the first sector. Neither is a
complete oracle. See [Reference comparisons](reference-comparisons.md#scan).

Tested by `scan_equal_low_high_truth_table`,
`scan_latches_an_earlier_violating_byte`,
`scan_step_and_hit_terminate_on_the_matched_sector`,
`scan_overrun_is_non_mutating_and_direction_is_enforced`,
`scan_deleted_marks_stop_or_skip_and_remain_observable`,
`scan_missing_and_crc_errors_terminate_abnormally`,
`scan_multitrack_and_missed_eot_are_distinct`,
`scan_ff_is_literal_and_n0_uses_sector_length_not_step`,
`scan_ejection_aborts_without_a_fictitious_comparison`,
`scan_equal_counts_first_later_and_absent_hits_without_mutating_media`,
`scan_waits_for_each_id`, `scan_searches_again_after_a_skipped_sector` and
`scan_without_an_id_ends_at_the_second_index_or_when_the_drive_stops`.
