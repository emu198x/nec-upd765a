# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.11](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.10...emu198x-nec-upd765a-v0.1.11) - 2027-01-01

### Fixed

- accept a command after a seek that nobody acknowledged

## [0.1.10](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.9...emu198x-nec-upd765a-v0.1.10) - 2026-12-31

### Fixed

- carry on an old Read Track from the right sector
- make every disk command wait for the disk to turn

## [0.1.9](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.8...emu198x-nec-upd765a-v0.1.9) - 2026-12-30

### Fixed

- keep the step rate and head load time across a reset

## [0.1.8](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.7...emu198x-nec-upd765a-v0.1.8) - 2026-12-30

### Performance

- run the disk controller many ticks at once

## [0.1.7](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.6...emu198x-nec-upd765a-v0.1.7) - 2026-12-24

### Added

- offer the crate under MIT or Apache-2.0

## [0.1.6](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.5...emu198x-nec-upd765a-v0.1.6) - 2026-12-24

### Fixed

- stop altering sectors that are longer than a track

## [0.1.5](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.4...emu198x-nec-upd765a-v0.1.5) - 2026-12-07

### Fixed

- *(fdc)* clock the initial MFM Write Data search

## [0.1.4](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.3...emu198x-nec-upd765a-v0.1.4) - 2026-12-07

### Fixed

- *(fdc)* search for later sectors on the spindle clock

## [0.1.3](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.2...emu198x-nec-upd765a-v0.1.3) - 2026-12-07

### Fixed

- *(fdc)* wait for the first Read Data ID to rotate under the head

## [0.1.2](https://github.com/emu198x/nec-upd765a/compare/emu198x-nec-upd765a-v0.1.1...emu198x-nec-upd765a-v0.1.2) - 2026-12-07

### Fixed

- *(fdc)* clock Read ID searches against spindle phase

## [0.1.1] - 2026-12-01

### Added

- A `dsk` feature. `dsk::parse` and `dsk::encode_extended` load and save
  CPCEMU DSK and EDSK images as the controller's `DiskImage`, through
  `format198x-amstrad-cpc-dsk`. The adapter moved here, with its history, from
  Emu198x's unpublished `format-amstrad-dsk`.

### Changed

- Released from its own repository,
  [emu198x/nec-upd765a](https://github.com/emu198x/nec-upd765a), with its
  history. The controller itself is unchanged since 0.1.0.

## 0.1.0

### Added

- First release under the `emu198x-nec-upd765a` name. Until now the crate was
  `nec-upd765a`, versioned with the Emu198x suite and unpublished; the entries below are from that name.

## [0.2.0](https://github.com/emu198x/emu198x/releases/tag/nec-upd765a-v0.2.0) - 2026-06-04

### Other

- *(release)* independent per-machine versioning, baseline 0.2.0
- cargo fmt --all across the workspace
- Open Emu198x for public release
- µPD765A FDC: 11 new tests covering simpler-command paths
- FDC disk survives snapshot restore + serde_skip audit (Seam 3)
- Restore CI: cargo fmt + clippy --all-targets clean across the workspace
- model exec-phase read timeout + rotational ReadID
- model marginal-encoding physics on CRC-erred sectors
- result-phase R reflects abort sector vs EOT+1 correctly
- Carry per-sector ST1/ST2 + DDAM through the EDSK pipeline
- Chase H.Q. (+3) title screen now loads end-to-end
- +3 disk Loader now runs end-to-end (architecturally)
- model MSR drive-busy bits + seek-completion timing
- drain seek interrupts per-drive, fail empty-drive Recalibrate
- Fix more clippy lints from Rust 1.95.0
- Run rustfmt across the workspace
- Add ZX Spectrum +2A/+2B/+3 + Amstrad 40077 + NEC µPD765A + DSK
