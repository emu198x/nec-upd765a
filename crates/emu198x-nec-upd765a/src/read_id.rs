//! Sector ID searches against clocked sector order.

use super::{
    Command, DiskSector, MSR_CB, MSR_DIO, MSR_RQM, Phase, Upd765a, fdc_trace_enabled, fmt_bytes,
};

const REVOLUTIONS_PER_SECOND: u64 = 5;

/// Save state for a host that opts in to clocked ID searches.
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
    /// clocked Read ID, MFM Read Data and initial standard MFM Write Data
    /// searches. READY is supplied
    /// independently via [Self::set_ready].
    /// The phase starts at index and holds when stopped. Unknown drives are
    /// ignored. Hosts which omit this input retain unclocked searches.
    pub fn set_read_id_motor(&mut self, drive: usize, running: bool) {
        if let Some(spindle) = self.read_id_timing.spindles.get_mut(drive) {
            spindle.get_or_insert(Spindle { running, phase: 0 }).running = running;
        }
    }

    /// Capture clocked search state for use alongside the controller's
    /// original Serde payload.
    #[must_use]
    pub fn read_id_timing(&self) -> ReadIdTiming {
        self.read_id_timing
    }

    /// Restore [Self::read_id_timing] on top of the corresponding controller
    /// payload. Return false and leave the timing state untouched if invalid.
    pub fn restore_read_id_timing(&mut self, timing: ReadIdTiming) -> bool {
        let read_data = self.command == Command::ReadData;
        let write_data = self.command == Command::WriteData;
        let data_search = read_data || write_data;
        let active = self.phase == Phase::Execution
            && (self.command == Command::ReadId
                || (data_search
                    && self.main_status == self.execution_status()
                    && (!write_data || self.exec_buf.is_empty())));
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
            if self.cmd_buf.len() != if data_search { 9 } else { 2 }
                || (!data_search && self.main_status != MSR_CB)
                || timing.spindles[self.read_id_drive()].is_none()
                || (data_search
                    && (self.cmd_buf[0] & 0x40 == 0
                        || self.cmd_buf[5] > 7
                        || self.exec_pos != 0
                        || self.exec_timeout != 0
                        || !self.exec_buf.is_empty()
                        || self.write_start_pending))
                || (write_data && (self.cmd_buf[0] != 0x45 || self.read_progress.is_some()))
                || (read_data
                    && !self.read_progress.as_ref().is_some_and(|progress| {
                        progress.pending_st1 == 0
                            && progress.pending_st2 == 0
                            && (progress.completed == 0
                                || (self.cmd_buf[0] & 0x20 == 0
                                    && !matches!(search, Search::HeadLoad(_))))
                    }))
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

    /// Whether an ID search is running, which has to be ticked.
    pub(super) const fn searching(&self) -> bool {
        self.read_id_timing.active.is_some()
    }

    /// Turn every running spindle by `ticks` host ticks.
    pub(super) fn turn_spindles(&mut self, ticks: u32) {
        let period = self.spindle_period();
        for spindle in self.read_id_timing.spindles.iter_mut().flatten() {
            if spindle.running {
                spindle.phase += u64::from(ticks) * REVOLUTIONS_PER_SECOND;
                spindle.phase %= period;
            }
        }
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
        if self.begin_clocked_search(MSR_CB, true) {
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

    pub(super) fn begin_clocked_search(&mut self, status: u8, load_head: bool) -> bool {
        if self.read_id_timing.spindles[self.read_id_drive()].is_none() {
            return false;
        }
        self.phase = Phase::Execution;
        self.main_status = status;
        let load = if load_head {
            self.read_id_load_ticks(self.read_id_timing.head_load)
        } else {
            0
        };
        self.read_id_timing.active = Some(if load == 0 {
            Search::Id { index_pulses: 0 }
        } else {
            Search::HeadLoad(load)
        });
        true
    }

    pub(super) fn abort_clocked_search(&mut self) {
        self.read_id_timing.active = None;
        match self.command {
            Command::ReadId => self.finish_read_id_missing(0x48, 0),
            Command::WriteData => {
                self.st0 |= 0x08;
                self.write_result(0, 0);
            }
            _ => {
                self.st0 |= 0x48;
                self.read_result();
            }
        }
    }

    /// Return whether the search owned this tick, including its final tick.
    pub(super) fn tick_clocked_search(&mut self) -> bool {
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
            return false;
        };
        let drive = self.read_id_drive();
        if !self.drive_ready(drive) {
            self.abort_clocked_search();
            return true;
        }
        if self.command == Command::WriteData && self.writes_inhibited(drive) {
            self.read_id_timing.active = None;
            self.write_result(0x02, 0);
            return true;
        }
        let Search::Id { mut index_pulses } = search else {
            if let Search::HeadLoad(left) = search {
                self.read_id_timing.active = Some(if left == 1 {
                    Search::Id { index_pulses: 0 }
                } else {
                    Search::HeadLoad(left - 1)
                });
            }
            return true;
        };

        let Some(spindle) = self.read_id_timing.spindles[drive] else {
            return true;
        };
        if !spindle.running {
            return true;
        }
        let crossed_index = spindle.phase < REVOLUTIONS_PER_SECOND;
        let after = u128::from(spindle.phase) + if crossed_index { u128::from(period) } else { 0 };
        let before = after - u128::from(REVOLUTIONS_PER_SECOND);
        if crossed_index {
            index_pulses += 1;
            if index_pulses == 2 {
                self.finish_clocked_search_missing();
                return true;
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
            let end = passed(after);
            if first == end {
                return true;
            }
            if self.command == Command::ReadId {
                let (st1, id) = id_fields(&sectors[(first % count) as usize]);
                self.finish_read_id(if st1 == 0 { 0 } else { 0x40 }, st1, id);
                return true;
            }
            // Write mutation selects the first represented R. Keep this
            // selection aligned with the existing sector writer on duplicate
            // IDs. Reads select the first complete CHRN match.
            let slot = if self.command == Command::WriteData {
                sectors
                    .iter()
                    .position(|sector| sector.id == self.sector)
                    .filter(|&slot| self.matches_read_id(&sectors[slot]))
            } else {
                sectors
                    .iter()
                    .position(|sector| self.matches_read_id(sector))
            };
            if let Some(slot) = slot
                && (first..end).any(|index| index % count == slot as u128)
            {
                self.read_id_timing.active = None;
                if self.command == Command::WriteData {
                    self.start_write_sector();
                } else if self.prepare_read_sector() {
                    self.start_read_preamble();
                }
            }
        }
        true
    }

    fn finish_clocked_search_missing(&mut self) {
        self.read_id_timing.active = None;
        if self.command == Command::ReadId {
            self.finish_read_id_missing(0x40, 0x05);
            return;
        }
        let sectors = self.read_id_sectors().unwrap_or_default();
        if self.command == Command::WriteData {
            let st2 = sectors
                .iter()
                .find(|sector| sector.id == self.sector)
                .map_or(0, |sector| {
                    super::wrong_cylinder_status(std::slice::from_ref(sector), self.cmd_buf[2])
                });
            self.write_result(0x04, st2);
            return;
        }
        let st1 = if sectors.is_empty() { 0x01 } else { 0x04 };
        self.st2 |= super::wrong_cylinder_status(sectors, self.cmd_buf[2]);
        self.st1 |= st1;
        self.read_result();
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
