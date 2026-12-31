//! Sector ID searches against clocked sector order.

use super::{
    Command, DiskSector, MSR_CB, MSR_DIO, MSR_RQM, Phase, Upd765a, fdc_trace_enabled, fmt_bytes,
};

const REVOLUTIONS_PER_SECOND: u64 = 5;

/// Bytes in one 300 rpm revolution at 250 kbit/s.
const TRACK_BYTES: u128 = 6250;
/// What the System 34 track format puts round each data field: 22 bytes of
/// ID field, 22 of gap 2, 16 of data sync and mark, and 2 of CRC.
const FIELD_OVERHEAD: u128 = 62;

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
    Id {
        index_pulses: u8,
    },
    // Append only: saved searches name these by position.
    /// Read Track and Format Track start at the index.
    Index,
}

impl Upd765a {
    /// Supply the motor level for a physical 300 RPM drive and opt it in to
    /// rotation: every ID search, and the index that starts Read Track and
    /// Format Track. READY is supplied independently via [Self::set_ready].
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
        let read_track = self.command == Command::ReadTrack;
        let read_data =
            read_track || matches!(self.command, Command::ReadData | Command::ReadDeletedData);
        let format = self.command == Command::FormatTrack;
        let data_search =
            read_data || format || matches!(self.command, Command::WriteData | Command::Scan);
        // A transfer from the host waits with a buffer already set up.
        let active = self.phase == Phase::Execution
            && (self.command == Command::ReadId
                || (data_search
                    && self.main_status == self.execution_status()
                    && (read_data || self.exec_buf.is_empty())));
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
            let later = matches!(search, Search::Id { .. });
            if self.cmd_buf.len()
                != if format {
                    6
                } else if data_search {
                    9
                } else {
                    2
                }
                || (!data_search && self.main_status != MSR_CB)
                || timing.spindles[self.read_id_drive()].is_none()
                || (data_search
                    && (self.cmd_buf[if format { 2 } else { 5 }] > 7
                        || self.exec_pos != 0
                        || self.exec_timeout != 0
                        || !self.exec_buf.is_empty()
                        || self.write_start_pending))
                || (data_search && !read_data && self.read_progress.is_some())
                || (read_data
                    && !self.read_progress.as_ref().is_some_and(|progress| {
                        progress.pending_st1 == 0
                            && progress.pending_st2 == 0
                            && (progress.completed == 0 || later)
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
                Search::Id { index_pulses } if index_pulses > 1 || format => return false,
                Search::Index if !read_track && !format => return false,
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

    /// Whether a wait for an ID or the index is running.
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
        self.exec_buf.clear();
        self.exec_pos = 0;
        self.exec_timeout = 0;
        self.write_start_pending = false;
        let load = if load_head {
            self.read_id_load_ticks(self.read_id_timing.head_load)
        } else {
            0
        };
        self.read_id_timing.active = Some(if load != 0 {
            Search::HeadLoad(load)
        } else if load_head {
            self.search_after_head_load()
        } else {
            Search::Id { index_pulses: 0 }
        });
        true
    }

    /// NEC, December 1978, p14: Read Track reads from the index hole and
    /// Format Track writes from it. Other commands take the next ID.
    fn search_after_head_load(&self) -> Search {
        if matches!(self.command, Command::ReadTrack | Command::FormatTrack) {
            Search::Index
        } else {
            Search::Id { index_pulses: 0 }
        }
    }

    /// Host ticks until the drive's index next passes, if the host turns it.
    pub(super) fn ticks_to_index(&self) -> Option<u64> {
        let spindle = self.read_id_timing.spindles[self.read_id_drive()]?;
        Some((self.spindle_period() - spindle.phase).div_ceil(REVOLUTIONS_PER_SECOND))
    }

    /// How many ticks a wait for an ID or the index can count off at once.
    /// None if there is no such wait.
    pub(super) fn quiet_search_ticks(&self) -> Option<u64> {
        let search = self.read_id_timing.active?;
        let drive = self.read_id_drive();
        if !self.drive_ready(drive) || self.write_blocked(drive) {
            return Some(0);
        }
        if let Search::HeadLoad(left) = search {
            return Some(left - 1);
        }
        let spindle = self.read_id_timing.spindles[drive]?;
        if !spindle.running {
            return Some(u64::MAX);
        }
        let mut quiet = self.ticks_to_index()? - 1;
        if matches!(search, Search::Id { .. })
            && let Some(sectors) = self.read_id_sectors()
        {
            let period = u128::from(self.spindle_period());
            let wanted = self.wanted_id(sectors);
            let (turn, angles) = id_angles(sectors);
            let now = u128::from(spindle.phase) * turn;
            if let Some(due) = angles
                .enumerate()
                .filter(|&(slot, _)| wanted.is_none_or(|wanted| wanted == Some(slot)))
                .map(|(_, angle)| angle * period)
                .find(|&due| due > now)
            {
                let ticks = (due - now).div_ceil(turn * u128::from(REVOLUTIONS_PER_SECOND));
                quiet = quiet.min(ticks as u64 - 1);
            }
        }
        Some(quiet)
    }

    /// Count off part of a head load.
    pub(super) fn run_head_load(&mut self, ticks: u32) {
        if let Some(Search::HeadLoad(left)) = &mut self.read_id_timing.active {
            *left -= u64::from(ticks);
        }
    }

    fn write_blocked(&self, drive: usize) -> bool {
        matches!(self.command, Command::WriteData | Command::FormatTrack)
            && self.writes_inhibited(drive)
    }

    /// The ID the command waits for. None means the first to come round, and
    /// Some(None) that this track doesn't hold it.
    fn wanted_id(&self, sectors: &[DiskSector]) -> Option<Option<usize>> {
        match self.command {
            Command::ReadId | Command::ReadTrack => None,
            // Write mutation selects the first represented R. Keep this
            // selection aligned with the existing sector writer on duplicate
            // IDs. Reads select the first complete CHRN match.
            Command::WriteData => Some(
                sectors
                    .iter()
                    .position(|sector| sector.id == self.sector)
                    .filter(|&slot| self.matches_read_id(&sectors[slot])),
            ),
            _ => Some(
                sectors
                    .iter()
                    .position(|sector| self.matches_read_id(sector)),
            ),
        }
    }

    /// Turn the disk to where a Read Track in progress would have it.
    ///
    /// Version 0.1.9 and earlier started Read Track at once, wherever the disk
    /// was. Call this after restoring a save they made, so that the sectors
    /// still to come follow in recorded order. It does nothing when no Read
    /// Track is moving data.
    pub fn align_read_track(&mut self) {
        if self.command != Command::ReadTrack || !self.transferring() {
            return;
        }
        let drive = self.read_id_drive();
        let Some(completed) = self.read_progress.as_ref().map(|read| read.completed) else {
            return;
        };
        let period = self.spindle_period();
        let read = self.read_slot_boundary(self.read_preamble_slots() + self.exec_pos as u64);
        let Some((turn, angle)) = self.read_id_sectors().and_then(|sectors| {
            let (turn, mut angles) = id_angles(sectors);
            let slot = usize::from(completed) % sectors.len().max(1);
            Some((turn, angles.nth(slot)?))
        }) else {
            return;
        };
        if let Some(spindle) = &mut self.read_id_timing.spindles[drive] {
            let id = (angle * u128::from(period) / turn) as u64;
            spindle.phase = (id + u64::from(read) * REVOLUTIONS_PER_SECOND) % period;
        }
    }

    pub(super) fn abort_clocked_search(&mut self) {
        self.read_id_timing.active = None;
        match self.command {
            Command::ReadId => self.finish_read_id_missing(0x48, 0),
            Command::WriteData | Command::Scan => {
                self.st0 |= 0x08;
                self.write_result(0, self.st2 & super::ST2_CM);
            }
            Command::FormatTrack => {
                self.st0 |= 0x08;
                self.format_result(0, true);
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
        if self.write_blocked(drive) {
            self.read_id_timing.active = None;
            if self.command == Command::FormatTrack {
                self.format_result(0x02, true);
            } else {
                self.write_result(0x02, 0);
            }
            return true;
        }
        if let Search::HeadLoad(left) = search {
            self.read_id_timing.active = Some(if left == 1 {
                self.search_after_head_load()
            } else {
                Search::HeadLoad(left - 1)
            });
            return true;
        }

        let Some(spindle) = self.read_id_timing.spindles[drive] else {
            return true;
        };
        if !spindle.running {
            return true;
        }
        let crossed_index = spindle.phase < REVOLUTIONS_PER_SECOND;
        let Search::Id { mut index_pulses } = search else {
            if crossed_index {
                if self.command == Command::FormatTrack {
                    self.read_id_timing.active = None;
                    self.begin_format();
                } else {
                    // NEC, December 1978, p14: a track with no ID ends the
                    // command when the index is met a second time, and this
                    // was the first.
                    self.read_id_timing.active = Some(Search::Id { index_pulses: 1 });
                }
            }
            return true;
        };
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
        let Some((slot, id)) = self.read_id_sectors().and_then(|sectors| {
            let wanted = self.wanted_id(sectors);
            let (turn, angles) = id_angles(sectors);
            let period = u128::from(period);
            let slot = angles
                .enumerate()
                .filter(|&(slot, _)| wanted.is_none_or(|wanted| wanted == Some(slot)))
                .filter_map(|(slot, angle)| {
                    // This turn, or the next if the index has just passed.
                    [angle, angle + turn]
                        .into_iter()
                        .find(|due| before * turn < due * period && due * period <= after * turn)
                        .map(|due| (due, slot))
                })
                .min()?
                .1;
            Some((slot, id_fields(&sectors[slot])))
        }) else {
            return true;
        };
        self.read_id_timing.active = None;
        match self.command {
            Command::ReadId => {
                let (st1, id) = id;
                self.finish_read_id(if st1 == 0 { 0 } else { 0x40 }, st1, id);
            }
            Command::WriteData => self.start_write_sector(),
            Command::Scan => self.start_scan_sector(),
            _ => {
                if self.prepare_read_sector(Some(slot)) {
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
        let st2 = super::wrong_cylinder_status(sectors, self.cmd_buf[2]);
        if self.command == Command::Scan {
            self.write_result(st1, (self.st2 & super::ST2_CM) | st2);
            return;
        }
        self.st2 |= st2;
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

/// Where each ID passes the head, as parts of a turn, with the parts in a turn.
///
/// A sector image has no angular positions, so this shares out the track. Each
/// sector takes the room its fields need and an equal part of what is left
/// over, so an ID never passes while the head is still over the field before
/// it. Where the fields can't all fit, as on a track whose sectors overlap, the
/// shares are equal. The index falls half way through the last share, which on
/// a track of equal sectors puts each ID in the middle of its own.
fn id_angles(sectors: &[DiskSector]) -> (u128, impl Iterator<Item = u128> + '_) {
    let count = sectors.len() as u128;
    let field = |sector: &DiskSector| {
        FIELD_OVERHEAD + (128_u128 << sector.n.min(7)).min(sector.data.len() as u128)
    };
    let spare = TRACK_BYTES.checked_sub(sectors.iter().map(field).sum());
    let share = move |sector| match spare {
        Some(spare) => count * field(sector) + spare,
        None => TRACK_BYTES,
    };
    let first = sectors.last().map_or(0, share);
    let angles = sectors.iter().scan(first, move |next, sector| {
        let angle = *next;
        *next += 2 * share(sector);
        Some(angle)
    });
    (2 * count * TRACK_BYTES, angles)
}
