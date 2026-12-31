# Timing and the drive interface

This page covers how the crate keeps time, which intervals it models, the
drive lines it takes as inputs, and what state it keeps for each drive.
Source names are expanded in [Sources](sources.md).

Every interval here is digital: a count of host ticks derived from a
figure in a document or copied from another emulator. None has been
measured on a real controller. [Known gaps](known-gaps.md#timing) lists
what that leaves open.

## Host ticks and real time

The host tells `Upd765a::new` how many times a second it will call
`tick()`. The crate turns each interval from real time into host ticks at
that rate, so the same Specify gives the same milliseconds on a 3,546,895 Hz
+3 and a 4,000,000 Hz CPC.

Where an interval is not a whole number of ticks the crate carries the
fraction forward for step intervals, READY polling, the read byte clock and
spindle rotation, so they do not drift. Write, Scan and Format byte times
are rounded up to whole ticks one byte at a time, so they run slightly
slow: 114 ticks instead of 113.5 for an MFM byte on the +3.

Tested by `a_programmed_step_takes_the_same_time_at_any_host_clock`,
`polling_uses_the_four_mhz_fdc_interval_without_per_period_rounding_drift`
and `read_requests_follow_absolute_disk_time_without_rounding_drift`.

## The controller clock is fixed at 4 MHz

The 1978 data sheet gives the Specify timers (step rate, head load and head
unload) for an 8 MHz clock and says they double at 4 MHz (printed p16). The crate always uses the 4 MHz figures. It has no parameter for the
controller's own clock, so a board that clocks the part at 8 MHz cannot be
modelled without changing the crate.

For the +3, the suite's records cite page 19 of Amstrad's service manual
(the circuit diagram) for the controller's clock path. That page shows the
controller's clock inputs, but no frequency is legible on the scan
consulted. The records also note that MAME configures the +3's
controller at 16 MHz ÷ 4. I have not confirmed the CPC's controller clock
from a source.

## Intervals

| Interval | Value in the crate | Where the value comes from |
|---|---|---|
| Step interval | (16 − SRT) × 2 ms | 1978 data sheet, printed pp15–16: (16 − SRT) ms at 8 MHz, doubled at 4 MHz |
| READY poll | 2.048 ms | The HTML transcription of the A/B data sheet, polling section, at 4 MHz; not checked |
| MFM byte time | 32 µs | The crate's figure for 250 kbit/s MFM at a 4 MHz controller clock. At its 8 MHz clock the 1979 application note (printed p1) gives 16 µs between interrupts in MFM and 32 µs in FM |
| FM byte time | 64 µs | Twice the MFM byte time |
| Read: ID to first byte | 39 MFM or 19 FM byte times | The write figure below plus one byte. Applies to the first sector and to each sector a clocked search finds. Later sectors of an unclocked read start one byte time after the previous sector's last byte |
| Write and Scan: ID to first byte | 38 MFM or 18 FM byte times | Fuse's count of gap, sync and mark bytes: 22 + 12 + 3 + 1 in MFM, 11 + 6 + 1 in FM |
| Format: start, or the index, to first ID byte | 162 MFM or 80 FM byte times | The crate's track layout; see [Format Track](commands.md#format-track-0d) |
| Head load wait | HLT × 4 ms | The A/B data sheet's 2 ms a unit at 8 MHz (`01` = 2 ms), doubled at 4 MHz. Used only when the host supplies a motor level. The 1978 data sheet differs, and HLT = 0 is not defined; see [Known gaps](known-gaps.md#head-load-and-unload) |
| Head unload | Not modelled | |
| One revolution | 200 ms (300 rpm) | Fixed in the crate |
| Track capacity | 6250 bytes MFM, 3125 FM | One revolution at the byte times above |

### Step rate

SRT is the top four bits of Specify's second byte. A new controller holds
SRT = 0, which gives 32 ms a step. That default is the crate's own, as no
power-on value is established. A reset leaves SRT unchanged, as the A/B
data sheet says (printed 5-4). See
[Known gaps](known-gaps.md#power-on-values-and-what-a-reset-keeps).

A seek of n cylinders takes n step intervals from the command's last byte
to its interrupt: the first step is immediate, and completion comes one
interval after the last step. A seek to the cylinder the unit is already on
completes at once.

Fuse and MAME both space steps by the programmed interval but differ in the
small offsets. See [Reference comparisons](reference-comparisons.md#seek-timing).

Not modelled: step pulse width, head settling time, and anything a drive
does when asked to step faster than it can.

### Byte clock and overrun

During a read the crate offers each byte on a fixed schedule. Reading a
byte late does not delay the next one. If a byte is still unread when the
next is due, the command ends with overrun. So the host has one whole byte
time, 32 µs in MFM, to take each byte.

Writes, Scans and Formats give the host one byte time from each request to
supply the byte.

The chip: the 1978 data sheet asks the processor to service each byte
within 27 µs in FM and 13 µs in MFM when reading or scanning (printed pp12
and 15), and within 31 µs and 15 µs when writing (printed p13). The 1979
application note (printed p1) gives 32 µs (FM) and 16 µs (MFM) between
interrupts normally, and 29 µs and 13 µs at worst. Neither states the
clock beside these figures; both documents specify an 8 MHz clock and a
500 kHz (FM) or 1 MHz (MFM) write clock (data sheet, printed pp1 and 3;
application note, printed p3), so the figures belong to that clock. The crate does not use those figures as a cut-off; its
one-byte-time window is an approximation. MAME's controller has a 16-byte
buffer and Fuse uses a 400 ms timeout, so neither shows the real limit.

### Rotation

The crate models rotation only for a drive whose motor level the host has
supplied with `set_read_id_motor`. For that drive:

- The spindle turns at 300 rpm while the motor level is true and holds its
  position while it is false.
- The index passes once a revolution. Inserting or ejecting a disk resets
  the position to the index.
- A track's sector IDs pass in the order the image stores them. The image
  holds no real angular positions, so the crate works them out. Each sector
  takes 62 bytes for its marks, ID and checks, plus its data, plus an equal
  part of what is left of 6250 bytes. On a track of equal sectors that puts
  each ID at the middle of an equal share. Where the fields add up to more
  than a track, as when sectors overlap, the shares are equal.

Every command that reads or writes a track uses it. Each first waits the
head load time. Then:

| Command | Waits for |
|---|---|
| Read ID | The next ID |
| Read Data, Read Deleted Data, Write Data, Write Deleted Data, Scan | The ID of each sector, including the one after a skipped sector and the first on side 1 of a multi-track command |
| Read Track | The index, then the next ID for each sector |
| Format Track | The index |

A search for an ID gives up when the index has passed twice since it began.
For the first sector of a Read Track the index that starts the command is
the first of the two, so a track with no IDs ends it one turn later. Fuse
and MAME both allow about one more turn. I follow the data sheet, which
starts Read Track "immediately after encountering the index hole" and ends
it when the index is met "for the second time" (1978 data sheet, printed
p14).

Format Track also ends at the next index, as the data sheet says (printed
p14).

A command with N greater than 7, no disk where the command needs one, or a
write to a protected disk ends at once without waiting.

The crate does not model motor spin-up time. A wait on a drive whose
motor level is false lasts without limit until the motor starts, READY
drops, the disk is changed or the controller is reset. A wait to write or
format also ends if Write Protect is asserted.

The spindle state, the programmed head load time and any wait in
progress are saved apart from the rest of the controller. A host
that supplies a motor level must save `read_id_timing()` beside the
controller and give it back with `restore_read_id_timing()`, which refuses
a state that does not fit the controller's.

Version 0.1.9 and earlier started a Read Track at once, wherever the disk was.
A save made by one of them, part-way through that command, would go on with
whichever sector came round next. After restoring one, call
`align_read_track()`, which turns the disk to where that read has it. Tested by
`an_old_read_track_can_be_put_back_in_step_with_the_disk`.

Tested by
`elapsed_time_selects_the_next_recorded_id_and_repeats_after_one_turn`,
`head_load_can_advance_past_an_id_before_search_starts`,
`missing_id_waits_for_two_index_crossings_after_head_load`,
`search_waits_for_the_requested_id_and_repeats_after_one_turn`,
`first_write_request_waits_for_the_id_and_keeps_the_byte_cadence`,
`timing_restore_checks_that_an_in_flight_search_matches_the_controller`,
`a_long_sector_leaves_time_to_reach_the_short_one_after_it`,
`a_host_that_supplies_no_motor_waits_for_nothing`,
`a_wait_can_be_saved_and_counted_off_at_once` and
the rest of `tests/rotation.rs`.

### READY polling

Every 2.048 ms, while no command is in its command, execution or result
phase, the crate compares each unit's READY level with the level it last
saw. A change stores ST0 = `C0` plus the unit number, plus `08` if the
drive is now not ready, in that unit's pending slot and raises the
interrupt. Sense Interrupt Status reports it with the unit's present
cylinder number.

- All four units are sampled at the same instant.
- Polling continues while a seek runs in the background, because the
  controller is idle then.
- If a unit already has status waiting, a further change is not recorded
  as a second event.
- A new or reset controller has seen every unit as not ready. A unit that
  is ready therefore produces one READY-change event at the first poll
  after power-on or reset.

The chip: a READY change is one of the causes Sense Interrupt Status
reports (1978 data sheet, printed p16). The A/B data sheet's RESET text
says a drive that is ready during reset causes an interrupt within
1.024 ms (printed 5-4). The per-drive interval of 1.024 ms at 8 MHz or
2.048 ms at 4 MHz is recorded from the HTML transcription of the A/B data
sheet, which I could not check. The 1979 application note (printed p5) and
the NEC APC System Reference Guide (printed A3-12) say polling starts once
Specify has been sent. The crate follows the A/B text and starts polling
after reset.

Tested by `both_ready_polarities_each_unit_and_unchanged_levels`,
`all_units_drain_in_order_without_reasserting_acknowledged_irq`,
`first_attention_is_not_overwritten_by_a_second_transition`,
`command_and_result_phases_defer_ready_sampling`,
`ready_attention_preserves_nonzero_present_cylinder`,
`reset_discards_pending_records_but_preserves_external_levels` and
`changed_legacy_ready_level_produces_attention_without_a_seek`.

## Drive inputs

The host sets each line as a logical level: true means asserted. The crate
does not model the electrical sense of a pin, the shared pins the real part
multiplexes, or when in a cycle it samples them.

| Line | Setter | Used by |
|---|---|---|
| READY | `set_ready` | Polling; Seek and Recalibrate, at the start and on every tick while moving; Read Data, Read Deleted Data, Read Track, Read ID and Format Track at the start; clocked searches on every tick; Sense Drive Status |
| Track Zero | `set_track_zero` | Recalibrate, before each step; Sense Drive Status |
| Two Side | `set_two_side` | Sense Drive Status only |
| Write Protect | `set_write_protect` | Write Data, Write Deleted Data and Format Track, at the start and at every byte; Sense Drive Status |
| Fault | `set_fault` | Sense Drive Status only |
| Motor | `set_read_id_motor` | Rotation for clocked searches; not a controller pin |

Points to know:

- **READY does not depend on a disk** once the host has set it. With READY
  true and no disk, Read Data, Read Deleted Data and Read ID find no ID
  instead of reporting not ready. Read Track, Write Data, Scan and Format
  Track still report not ready (ST0 `48`) when no disk is mounted.
- **READY is not sampled by every command.** See
  [Known gaps](known-gaps.md#ready-is-not-sampled-by-every-command).
- **Write Protect can only add protection.** Asserting it blocks writes to
  a writable mount. Clearing it does not make a read-only mount writable.
- **Two Side is not geometry.** It does not stop a command addressing
  head 1, and a single-sided image does not clear it.
- **Fault does nothing else.** The crate has no fault reset.

All of these levels survive `reset()` and a disk change. Tests pin this
for Two Side, and for READY across a reset
(`reset_discards_pending_records_but_preserves_external_levels`); for
Track Zero, Write Protect and Fault it rests on the code alone.

### What the +3 wires

These facts are about the machine, recorded here because they shaped the
inputs. Except where noted they come from the suite's decision record on
Sense Drive Status inputs, which cites Amstrad's ZX Spectrum +3 Service
Manual (pages 12–14 and 19) and the 1979 application note (printed p15,
figure 11). Page 19, the circuit diagram, shows the controller's Two Side
and Write Protect pin fed from the inverted write-protect line, and its
Fault and Track Zero pin fed through a gate. I did not read the decision
record itself.

The chip: figure 11 of the 1979 application note (printed p15) shows Sense
Drive Status taking Fault, Write Protect and READY while the RW/SEEK line
selects read/write mode, then Track Zero and Two Side after it switches to
seek mode, each at least 2 µs apart. That is why a pin can carry Write
Protect and Two Side, or Fault and Track Zero, in turn. The crate keeps
them as separate inputs and does not model the sampling.

- Only the first unit-select line reaches the drive selector. (From the
  crate's source comments, which cite Fuse's `specplus3_765_init` but no
  hardware document. On the scan of page 19 of the service manual the
  second select pin appears unconnected, but the scan is too coarse to
  cite.)
- The controller's Two Side input is fed from the drive's write-protect
  line through an inverter, in both modes. So on a +3, Two Side in ST3
  follows write protection. zxsp does the same.
- Fault is suppressed by the board's gating of the fault and track-zero
  lines.
- The +3 adapter supplies READY as the motor bit ANDed with a disk being
  present.

What the write-protect line reads with no disk in the internal drive is not
established. See [Known gaps](known-gaps.md#drive-status-lines).

Tested by `two_side_ready_and_write_protect_are_independent_inputs`,
`two_side_level_survives_reset_and_media_changes`,
`external_protection_inhibits_writes_without_overriding_host_policy`,
`external_protection_rechecks_each_accepted_write_byte` and
`readiness_and_t0_use_logical_samples_while_aliases_move_one_physical_head`.

## What is kept per drive

The crate keeps some state for each of four logical units (the unit number
in a command) and some for each of four physical drives (the unit number
after the drive-select mask).

| State | Kept per | Notes |
|---|---|---|
| Present cylinder number | Logical unit | Four, whatever the mask. Seek steps from this value; Sense Interrupt Status reports it |
| Seek in progress | Logical unit | Two units that alias one drive can seek at once and both move the one head |
| Pending seek or READY status | Logical unit | One slot each |
| Last READY level seen by polling | Logical unit | |
| Busy bit | Logical unit | |
| Head position | Physical drive | Where reads, writes and formats look. Moves one cylinder per step and stops at 0 and 255 |
| Mounted disk and its read-only flag | Physical drive | |
| Two Side, Write Protect and Fault inputs | Physical drive | As read by Sense Drive Status |
| Track Zero input | Both | Sense Drive Status reads the physical drive's; Recalibrate reads the logical unit's |
| READY input | Both | Seek, Recalibrate and polling read the logical unit's; reads, formats and Sense Drive Status read the physical drive's |
| Spindle position and motor level | Physical drive | Only when the host supplies a motor level |
| Read ID cursor | Physical drive | Used when rotation is not clocked; shared by both heads |

Not kept per drive: step rate, head load time and transfer mode are single
values. The record of the last sector read, used for weak sectors, is a
single value for the whole controller.

Because READY and Track Zero are read by logical unit in some places and by
physical drive in others, a host whose units alias must set the same level
on every alias. The +3 adapter does.

The physical head position and the present cylinder number can differ.
Recalibrate zeroes one unit's present cylinder number at once and then
steps the head. A seek through an alias moves the head without changing the
other unit's number. The head position is not limited by the number of
tracks in the image.

The chip: the controller keeps a present cylinder number for each of four
drives, as recorded from the Seek section of the HTML transcription of the
A/B data sheet, which I could not check.

Fuse and MAME also keep four present cylinder numbers when drives alias,
and Fuse keeps four seek records. MAME polls READY through the selected
drive, so it is no guide to how aliased READY lines should behave.

Tested by `alias_pcns_and_pending_statuses_are_independent`,
`alias_seek_steps_from_its_own_pcn_to_physical_track_eight`,
`identity_mask_keeps_independent_physical_drives`,
`concurrent_aliases_keep_independent_pcns_completions_and_fractional_phase`
and `controller_reset_preserves_logical_pcn_and_physical_position`.
