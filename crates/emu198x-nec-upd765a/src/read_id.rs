//! Read ID execution against clocked sector order.

use super::{
    Command, DiskSector, MSR_CB, MSR_DIO, MSR_RQM, Phase, Upd765a, fdc_trace_enabled, fmt_bytes,
};

const REVOLUTIONS_PER_SECOND: u64 = 5;

/// Save state for a host that opts in to clocked Read ID.
///
/// Serialize this alongside the controller. The controller's original Serde
/// payload excludes this state so callers can still decode earlier snapshots.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ReadIdTiming {
    pub(super) spindles: [Option<Spindle>; 4],
    pub(super) head_load: u8,
    pub(super) active: Option<Search>,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Spindle {
    running: bool,
    phase: u64,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(super) enum Search {
    HeadLoad(u64),
    Id { index_pulses: u8 },
}

impl Upd765a {
    /// Supply the motor level for a physical 300 RPM drive and opt it in to
    /// clocked Read ID. READY is supplied independently via [Self::set_ready].
    /// The phase starts at index and holds when stopped. Unknown drives are
    /// ignored. Hosts which omit this input retain command-count Read ID.
    pub fn set_read_id_motor(&mut self, drive: usize, running: bool) {
        if let Some(spindle) = self.read_id_timing.spindles.get_mut(drive) {
            spindle.get_or_insert(Spindle { running, phase: 0 }).running = running;
        }
    }

    /// Capture the clocked Read ID state for use alongside the controller's
    /// original Serde payload.
    #[must_use]
    pub fn read_id_timing(&self) -> ReadIdTiming {
        self.read_id_timing
    }

    /// Restore [Self::read_id_timing] on top of the corresponding controller
    /// payload. Return false and leave the timing state untouched if invalid.
    pub fn restore_read_id_timing(&mut self, timing: ReadIdTiming) -> bool {
        let active = self.phase == Phase::Execution && self.command == Command::ReadId;
        if active != timing.active.is_some()
            || timing.head_load > 127
            || timing
                .spindles
                .iter()
                .flatten()
                .any(|spindle| spindle.phase >= self.spindle_period())
        {
            return false;
        }
        if let Some(search) = timing.active {
            if self.cmd_buf.len() != 2
                || self.main_status != MSR_CB
                || timing.spindles[self.read_id_drive()].is_none()
            {
                return false;
            }
            match search {
                Search::HeadLoad(left)
                    if left == 0 || left > self.read_id_load_ticks(timing.head_load) =>
                {
                    return false;
                }
                Search::Id { index_pulses } if index_pulses > 1 => return false,
                _ => {}
            }
        }
        self.read_id_timing = timing;
        true
    }

    pub(super) fn reset_read_id_phase(&mut self, drive: usize) {
        if let Some(spindle) = &mut self.read_id_timing.spindles[drive] {
            spindle.phase = 0;
        }
    }

    fn spindle_period(&self) -> u64 {
        // One host tick adds five phase units. Keeping the remainder avoids
        // rounding a revolution to a whole number of host ticks.
        self.host_tick_hz.max(REVOLUTIONS_PER_SECOND)
    }

    fn read_id_load_ticks(&self, programmed: u8) -> u64 {
        // MAME's first Read ID search waits 1000 / 250 kHz per HLT unit.
        // Zero follows the model's immediate-load fallback, with no HUT yet.
        (u128::from(programmed) * u128::from(self.host_tick_hz)).div_ceil(250) as u64
    }

    pub(super) fn read_id_drive(&self) -> usize {
        usize::from(self.cmd_buf[1] & self.drive_select_mask)
    }

    fn read_id_sectors(&self) -> Option<&[DiskSector]> {
        let drive = self.read_id_drive();
        let head = usize::from((self.cmd_buf[1] >> 2) & 1);
        let track = usize::from(self.track[drive]);
        Some(
            &self.disks[drive]
                .as_ref()?
                .tracks
                .get(head)?
                .get(track)?
                .sectors,
        )
    }

    pub(super) fn start_read_id(&mut self) {
        if !self.drive_ready(self.read_id_drive()) {
            self.finish_read_id_missing(0x48, 0);
            return;
        }
        let drive = self.read_id_drive();
        if self.read_id_timing.spindles[drive].is_some() {
            self.phase = Phase::Execution;
            self.main_status = MSR_CB;
            let load = self.read_id_load_ticks(self.read_id_timing.head_load);
            self.read_id_timing.active = Some(if load == 0 {
                Search::Id { index_pulses: 0 }
            } else {
                Search::HeadLoad(load)
            });
            return;
        }

        let cursor = self.read_id_index[drive];
        if let Some(sectors) = self.read_id_sectors().filter(|sectors| !sectors.is_empty()) {
            let (st1, id) = id_fields(&sectors[cursor % sectors.len()]);
            self.read_id_index[drive] = cursor.wrapping_add(1);
            self.finish_read_id(if st1 == 0 { 0 } else { 0x40 }, st1, id);
        } else {
            self.finish_read_id_missing(0x40, 0x05);
        }
    }

    pub(super) fn tick_read_id(&mut self) {
        let period = self.spindle_period();
        for spindle in self.read_id_timing.spindles.iter_mut().flatten() {
            if spindle.running {
                let before_index = period - REVOLUTIONS_PER_SECOND;
                if spindle.phase >= before_index {
                    spindle.phase -= before_index;
                } else {
                    spindle.phase += REVOLUTIONS_PER_SECOND;
                }
            }
        }
        let Some(search) = self.read_id_timing.active else {
            return;
        };
        if !self.drive_ready(self.read_id_drive()) {
            self.finish_read_id_missing(0x48, 0);
            return;
        }
        let Search::Id { mut index_pulses } = search else {
            if let Search::HeadLoad(left) = search {
                self.read_id_timing.active = Some(if left == 1 {
                    Search::Id { index_pulses: 0 }
                } else {
                    Search::HeadLoad(left - 1)
                });
            }
            return;
        };

        let Some(spindle) = self.read_id_timing.spindles[self.read_id_drive()] else {
            return;
        };
        if !spindle.running {
            return;
        }
        let crossed_index = spindle.phase < REVOLUTIONS_PER_SECOND;
        let after = u128::from(spindle.phase) + if crossed_index { u128::from(period) } else { 0 };
        let before = after - u128::from(REVOLUTIONS_PER_SECOND);
        if crossed_index {
            index_pulses += 1;
            if index_pulses == 2 {
                self.finish_read_id_missing(0x40, 0x05);
                return;
            }
            self.read_id_timing.active = Some(Search::Id { index_pulses });
        }
        if let Some(sectors) = self.read_id_sectors().filter(|sectors| !sectors.is_empty()) {
            // A sector image has no angular positions. Put each ID at the
            // midpoint of an equal share of the revolution, in recorded order.
            let count = sectors.len() as u128;
            let period = u128::from(period);
            let passed = |phase| (2u128 * phase * count + period) / (2 * period);
            let first = passed(before);
            if first != passed(after) {
                let (st1, id) = id_fields(&sectors[(first % count) as usize]);
                self.finish_read_id(if st1 == 0 { 0 } else { 0x40 }, st1, id);
            }
        }
    }

    pub(super) fn finish_read_id_missing(&mut self, status: u8, st1: u8) {
        let drive = self.read_id_drive();
        let head = (self.cmd_buf[1] >> 2) & 1;
        // CHRN on failure is unspecified. Keep the established filler bytes.
        self.finish_read_id(status, st1, [self.track[drive], head, 1, 2]);
    }

    fn finish_read_id(&mut self, status: u8, st1: u8, id: [u8; 4]) {
        self.read_id_timing.active = None;
        self.st0 = (self.cmd_buf[1] & 7) | status;
        self.st1 = st1;
        self.st2 = 0;
        self.result_buf.clear();
        self.result_buf.extend([self.st0, self.st1, self.st2]);
        self.result_buf.extend(id);
        self.result_pos = 0;
        self.phase = Phase::Result;
        self.main_status = MSR_RQM | MSR_DIO | MSR_CB;
        self.interrupt = true;
        if fdc_trace_enabled() {
            eprintln!("[FDC-RES] ReadId result=[{}]", fmt_bytes(&self.result_buf));
        }
    }
}

fn id_fields(sector: &DiskSector) -> (u8, [u8; 4]) {
    // DE without DD marks an ID-field CRC error. Read ID never visits data.
    let status = if sector.st1 & 0x20 != 0 && sector.st2 & 0x20 == 0 {
        0x24
    } else {
        0
    };
    (status, [sector.c, sector.h, sector.id, sector.n])
}
