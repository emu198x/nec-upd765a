# µPD765A behaviour reference

These pages describe how the NEC µPD765A floppy disk controller behaves and
what the `emu198x-nec-upd765a` crate implements. They are for someone using
or maintaining the crate, or trying to understand the chip.

Every page keeps three things apart:

- **The chip**: what a published source says the real part does. Each such
  statement names the source.
- **The crate**: what the code does, checked against the source and tests in
  this repository.
- **Not modelled or not verified**: what the crate leaves out, and what
  nobody has compared with a real controller.

No test in this repository compares the crate with a recording from real
hardware. Where a page says "compared with Fuse" or "compared with MAME", it
means another emulator, which is an implementation and not a measurement.

## Pages

| Page | What it covers |
|---|---|
| [Commands](commands.md) | Each command: bytes in, execution, result bytes, timing and how it ends |
| [Status registers and interrupts](status-and-interrupts.md) | The main status register, ST0 to ST3 as the crate sets them, and the interrupt output |
| [Timing and the drive interface](timing-and-drive-interface.md) | Host clocking, step rate, head load, rotation, READY polling, the drive inputs and what is kept per drive |
| [Disk model](disk-model.md) | The sector image, weak sectors, media changes, writes and save states |
| [Known gaps](known-gaps.md) | What is missing, approximate or unverified, with enough detail to pick each up |
| [Verification](verification.md) | The tests, what each group proves, and how to run them |
| [Reference comparisons](reference-comparisons.md) | Recorded results from Fuse and MAME for the cases where they were run, including where they disagree |
| [Sources](sources.md) | The published documents these pages cite, and the ones I could not fully identify |

## The chip

The µPD765 interfaces a processor to up to four floppy drives. It supports
single density (FM) and double density (MFM) recording, has fifteen commands,
works in three phases (command, execution, result) and has two addressable
registers. (NEC µPD765 data sheet, December 1978; see [Sources](sources.md).)

Among the machines this family emulates, the ZX Spectrum +3 and the Amstrad
CPC 664 and 6128 use the controller. The crate's source also names the
Amstrad PCW as a user of the part.

The crate models one part and calls it the µPD765A. Its tests cite both the
December 1978 µPD765 data sheet and the later µPD765A/B data sheet. The crate
does not distinguish the revisions, and nobody has checked where they differ.
See [Known gaps](known-gaps.md#chip-revision).

## The crate's model

### Registers

The host reaches the chip through three calls on `Upd765a`:

- `read_status()` returns the main status register.
- `read_data()` reads the data register.
- `write_data(byte)` writes the data register.

The chip owns no bus and makes no callbacks. The host decodes whatever ports
its board uses and calls these methods. On the +3 the main status register is
at port `$2FFD` and the data register at `$3FFD`, as the crate's source
comments record.

`interrupt` is a public field the host reads. The crate never calls into the
host when it changes.

### Clocking

The host calls `tick()` at a steady rate and states that rate once, in hertz,
to `Upd765a::new`. The crate converts every modelled interval from real time
to host ticks at that rate. The +3 ticks the chip once per CPU T-state
(3,546,895 Hz); a CPC ticks it at 4 MHz. A rate of zero is treated as one.

One `tick()` does four things, in this order:

1. advances the READY polling timer;
2. advances head motion for every unit that is seeking;
3. advances the spindle of every drive whose motor input the host supplies,
   and any ID search in progress;
4. advances the byte clock of the command in its execution phase, except
   on a tick where a clocked search is in progress.

All intervals assume the timings NEC gives for a 4 MHz controller clock at
250 kbit/s MFM (125 kbit/s FM) and a 300 rpm drive. The crate has no setting
for another controller clock, data rate or spindle speed. See
[Timing and the drive interface](timing-and-drive-interface.md).

### What the host must supply

| Input | Call | If the host never calls it |
|---|---|---|
| Host tick rate | `Upd765a::new(hz)` | Required |
| A disk | `insert_disk`, `insert_disk_with_writable`, `eject_disk` | The drive is empty |
| Unit-select wiring | `set_drive_select_mask` | Both select lines are used: four drives |
| READY | `set_ready(drive, level)` | READY follows whether a disk is mounted |
| Two Side | `set_two_side(drive, level)` | Follows whether a disk is mounted |
| Track Zero | `set_track_zero(drive, level)` | Follows the crate's own head counter |
| Write Protect | `set_write_protect(drive, level)` | Follows the mount's read-only flag |
| Fault | `set_fault(drive, level)` | Reads as not asserted |
| Motor | `set_read_id_motor(drive, running)` | ID searches are not clocked against rotation |

The fall-backs exist so that a host without a drive adapter still works.
They are conveniences, not statements about hardware: an empty drive on a
real machine does not necessarily read as not ready.

The host should issue Specify before relying on step rate, head load time or
transfer mode. The values a new or reset controller holds are the crate's
own defaults, not established power-on values.

### What the crate does not have

- No terminal count input. Only a disk change or `reset()` ends a transfer
  early. Otherwise a read or write runs to its end-of-track sector or to an
  error.
- No DMA request or acknowledge signals. Bytes always move through the data
  register.
- No flux or gaps, and no index signal. The index exists only inside the
  clocked searches described under
  [Rotation](timing-and-drive-interface.md#rotation). A disk is a list of
  sectors per track.

### Unit select and aliasing

`set_drive_select_mask` ANDs the unit-select bits of every command before
the crate picks a physical drive. The default, `0x03`, gives four drives.
The +3 uses `0x01`, so units 2 and 3 reach drives 0 and 1. The crate's source
records that the +3 routes only the first select line to its drive selector,
and that the +3 ROM's second-stage loader issues reads with the second select
bit set.

The controller still keeps four present cylinder numbers, one per logical
unit, whatever the mask. Results echo the unit bits the command gave. See
[Timing and the drive interface](timing-and-drive-interface.md#what-is-kept-per-drive).

### Reset

`reset()` returns the controller to its initial state but keeps:

- the host tick rate;
- mounted disks and their read-only flags;
- the drive-select mask;
- every drive input level the host has set;
- each drive's physical head position and each unit's present cylinder
  number;
- each drive's spindle state.

Everything else is cleared: the phase, any command or result in progress,
pending interrupts, head motion, the step rate, the head load time and the
transfer mode. The crate does not model what a hardware reset does to the
drive lines or how long it takes.

### Diagnostics

Setting the environment variable `EMU198X_FDC_TRACE` makes the crate print
every command, and every result except Invalid's, to standard error. For
Read ID it also prints the sector layout of the track under the head.
