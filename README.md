# nec-upd765a

The NEC µPD765A floppy disk controller, as a Rust crate you can use on its
own.

| Crate | Registry |
|---|---|
| [`emu198x-nec-upd765a`](https://github.com/emu198x/nec-upd765a/tree/main/crates/emu198x-nec-upd765a) | [crates.io](https://crates.io/crates/emu198x-nec-upd765a) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Amstrad CPC 664 and 6128 and the ZX Spectrum
+3 use it, through the `dsk` feature's CPCEMU image adapter.

## What it models

The controller works in three phases: the host writes a command, the
controller executes it, and the host reads the result. The crate models that
protocol and these commands:

- **Reading:** Read Data, Read Deleted Data, Read Track and Read ID.
- **Writing:** Write Data, Write Deleted Data and Format Track.
- **Comparing:** Scan.
- **Positioning:** Seek and Recalibrate.
- **Status and setup:** Sense Interrupt Status, Sense Drive Status and
  Specify.

The disk is a set of sectors, not raw flux. Each sector keeps the cylinder,
head, sector ID and size code written in its address mark, and the ST1 and
ST2 status recorded when it was dumped. That lets copy-protected disks, which
record values that do not match the sector's position, behave as they do on
the real controller.

The chip owns no bus and makes no callbacks. It exposes its state as public
fields and two registers, read through `read_status`, `read_data` and
`write_data`. The host calls `tick` at a steady rate of its choosing and
states that rate once, to `new`, so the datasheet's timings come out right on
any machine. Drive lines (READY, two-side, track zero, write protect, fault)
are inputs the host sets. `interrupt` is an output it reads.

Enable the `dsk` feature to load and save CPCEMU DSK and EDSK images as the
controller's `DiskImage`, through `dsk::parse` and `dsk::encode_extended`.

The crate models a single µPD765A. The tests cite both NEC's December 1978
data sheet and its A/B version, and issue
[emu198x#1831](https://github.com/emu198x/emu198x/issues/1831) says later A/B
differences must not be collapsed. The crate does not distinguish the two, and
I have not checked where they differ.

## Using it

```rust
use emu198x_nec_upd765a::{DiskImage, Upd765a};

let mut fdc = Upd765a::new(4_000_000);
fdc.set_ready(0, true);
fdc.insert_disk(0, DiskImage::default());
fdc.write_data(0x08); // Sense Interrupt Status
fdc.tick();
let _status = fdc.read_status();
let _st0 = fdc.read_data();
```

The [API documentation](https://docs.rs/emu198x-nec-upd765a) is on docs.rs.

## How it is checked

Each row is a group of tests in
[`tests/`](https://github.com/emu198x/nec-upd765a/tree/main/crates/emu198x-nec-upd765a/tests).
"Data sheet" means NEC's µPD765 data sheet of December 1978, cited by printed
page. "Reference emulators" means behaviour compared with Fuse or MAME, which
are implementations, not measurements of hardware.

| Area | Checked against |
|---|---|
| Format Track | Data sheet, printed p14 |
| Read Data matching, cylinder compare, DTL, EOT | Data sheet, printed pp11-13 and 17-18; Fuse and MAME for the termination cases |
| Multi-track reads | The data sheet's A/B version, printed pp5-7; MAME |
| Read ID | Data sheet, printed p14 and pp17-18 |
| Read Track | Data sheet, printed p14; MAME |
| Scan | Data sheet, printed p15 and Table 4. Stock MAME 0.289 disagrees with it, so MAME is not used as a passing oracle |
| Write Deleted Data | Data sheet, printed p13 |
| Sense Interrupt Status ordering | Data sheet, printed p16 and the A/B version. Fuse relaxes the rule and the test does not follow it |
| Transfer mode and interrupts | NEC's processor interface and Specify sections |
| Real-time intervals on a +3 and a CPC | The data sheet's intervals, at 3.5469 MHz and 4 MHz host clocks |
| READY, two-side, seek and status inputs | The controller's own input contract; the tests say they do not establish the +3's physical wiring or step timing |
| Weak sectors, stored once in the image | The variation is invented, not measured. The tests check that a weak sector changes on every re-read, and that an 8,192-byte sector, which is longer than a track, does not |
| Read pacing, progress and media change | The tests name no outside source |

Several test files say what they do not assert: failed CHRN and physical
search timing, DMA bus transfers, and values the sources dispute.

No test here compares the crate with a recording from a real controller.

## Behaviour reference

[`docs/`](https://github.com/emu198x/nec-upd765a/tree/main/docs) describes
how the controller behaves and what the crate implements, command by
command: [commands](https://github.com/emu198x/nec-upd765a/blob/main/docs/commands.md),
[status registers and interrupts](https://github.com/emu198x/nec-upd765a/blob/main/docs/status-and-interrupts.md),
[timing and the drive interface](https://github.com/emu198x/nec-upd765a/blob/main/docs/timing-and-drive-interface.md),
the [disk model](https://github.com/emu198x/nec-upd765a/blob/main/docs/disk-model.md),
[known gaps](https://github.com/emu198x/nec-upd765a/blob/main/docs/known-gaps.md)
and [verification](https://github.com/emu198x/nec-upd765a/blob/main/docs/verification.md).
Start at the [overview](https://github.com/emu198x/nec-upd765a/blob/main/docs/README.md).

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Anec-upd765a),
where this chip's issues carry the `chip:nec-upd765a` label. This list was
last checked against it on 10 December 2026.

No confirmed accuracy bug is open against this chip. Several accuracy issues
are open as unresolved questions, and they are listed under Uncertainties.

## Uncertainties

These are places where I don't know that the crate is right. Most come from
two reference emulators, or a reference emulator and the data sheet, that
disagree with each other. The data sheet is silent on some of them.

- **Scan.** The crate follows the data sheet and Fuse. Stock MAME 0.289
  disagrees: it reports a control mark on normal data, reverses the
  low and high comparisons, and does not stop on an early equal. I have no
  hardware or independent reference to say which is right.
  ([emu198x#1813](https://github.com/emu198x/emu198x/issues/1813))
- **The result C, H and R when a write ends without terminal count.** The
  crate and Fuse advance C and reset R. MAME returns the original C, H and R.
  The data sheet's Table 2 covers only processor-terminated commands.
  ([emu198x#1814](https://github.com/emu198x/emu198x/issues/1814))
- **N=0 with DTL=0.** At DTL 0, Fuse and MAME both transfer 128 bytes, but they get
  there differently, and the issue says no source fixes the encoding of N=0 on the
  +3's part.
  ([emu198x#1947](https://github.com/emu198x/emu198x/issues/1947))
- **Read Data when every sector is skipped.** The crate returns no data and
  `40 04 00 C H R N`. The data sheet does not state the final status for this
  case, and the reference models differ on the control mark and the
  result CHRN.
  ([emu198x#1949](https://github.com/emu198x/emu198x/issues/1949))
- **Read Track size, DTL and field boundaries.** The comparison matrix is
  only partly done. Raw missing-mark behaviour cannot be judged from a sector
  image.
  ([emu198x#1870](https://github.com/emu198x/emu198x/issues/1870))
- **Read timing.** Request pacing and the nominal-slot deadline are
  approximations. The 39-slot and 19-slot pre-data intervals are approximate.
  The data sheet's 13 and 27 microsecond service figures are guidance, not an
  exact limit. A clock-specific, revision-specific timing source is missing.
  ([emu198x#1831](https://github.com/emu198x/emu198x/issues/1831))
- **Rotational position and ID-search timing.** A sector image holds no
  angular positions, so the crate works out where each ID passes the head
  from the sector sizes. No measurement of a real track or controller backs
  those positions, or the turn on which a Read Track of an empty track ends.
  ([emu198x#2520](https://github.com/emu198x/emu198x/issues/2520))
- **The two-side and write-protect inputs on an empty drive.** Both share one
  pin on the +3. The crate takes TS and WP as inputs the host sets. What the
  real pin shows with no disk in the drive, and how Sense Drive Status
  samples it, are not established.
  ([emu198x#1876](https://github.com/emu198x/emu198x/issues/1876))
- **Losing READY during a Format Track preamble.** A Format Track now
  refuses to start when READY is false. What the controller does when READY
  drops partway through the preamble is unresolved.
  ([emu198x#1962](https://github.com/emu198x/emu198x/issues/1962))
- **Acknowledging a seek interrupt.** NEC's 1978 data sheet says a command is
  invalid until Sense Interrupt Status has acknowledged a seek interrupt. The
  crate accepts it, because two Spectrum +3 games depend on that. I have no
  measurement of the status bits in between.
- **Reset state of the non-DMA flag.** The source says the hardware's
  power-on and reset value of ND is not established by this model. A new
  controller starts in non-DMA mode, and hosts should issue Specify first.

## Not modelled

- **Raw flux, gaps and the missing-mark cases.** Read Track covers only the
  sector payloads the image holds. It never makes up gaps or flux.
  ([emu198x#1870](https://github.com/emu198x/emu198x/issues/1870))
- **A DMA handshake.** Execution-phase interrupts are modelled for non-DMA
  transfers. The crate exposes no DMA bus transfer.
- **Multiplexed pin sampling timing.** The drive-line inputs are logical
  samples. The source says they do not model the timing of the shared pins.

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use this crate on its own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which chip is at fault before filing.

The most useful reports name the machine, the controller's marking and
revision, include the command bytes and disk layout, and say what real
hardware does and how you know: a data sheet page, a recording, or a test
from a suite.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Releases and licence

The crate is versioned on its own and bumps only when it changes; see the
[changelog](https://github.com/emu198x/nec-upd765a/blob/main/crates/emu198x-nec-upd765a/CHANGELOG.md).
Releases go through release-plz: merging its release pull request tags the
crate and publishes it.

Licensed under MIT or Apache-2.0, whichever you prefer. The repository's
`docs/provenance.md` says how we checked the code.
