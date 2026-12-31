//! Commands that wait for the disk to turn, through the public register and
//! tick API.
//!
//! NEC, uPD765 data sheet, December 1978, printed p14: Read Track starts
//! reading, and Format Track starts writing, when the index hole is found, and
//! Format Track ends when it is found again. Read Track reports a missing
//! address mark if it meets the index hole a second time without finding an
//! ID. Printed pp12-15: the other commands search for the ID of each sector.
//!
//! The angles are the crate's own: a sector image records none.

use emu198x_nec_upd765a::{DiskImage, DiskSector, DiskTrack, Upd765a};

/// One byte at 250 kbit/s, in ticks of a 1 MHz host.
const BYTE: usize = 32;
const TURN: usize = 200_000;
const READ_PREAMBLE: usize = 39 * BYTE;
const WRITE_PREAMBLE: usize = 38 * BYTE;
/// Read Data, Read Deleted Data, Read Track, or Scan while searching.
const SEARCHING: u8 = 0x30;

fn sector(id: u8, n: u8) -> DiskSector {
    DiskSector {
        c: 0,
        h: 0,
        id,
        n,
        st1: 0,
        st2: 0,
        data: vec![id; 128 << n],
    }
}

fn deleted(id: u8) -> DiskSector {
    DiskSector {
        st2: 0x40,
        ..sector(id, 2)
    }
}

/// A writable disk of one cylinder, turning from the index with no head load.
fn controller(sides: Vec<Vec<DiskSector>>) -> Upd765a {
    let mut fdc = Upd765a::new(1_000_000);
    fdc.insert_disk_with_writable(
        0,
        DiskImage {
            sides: sides.len() as u8,
            tracks_per_side: 1,
            tracks: sides
                .into_iter()
                .map(|sectors| vec![DiskTrack { sectors }])
                .collect(),
        },
        true,
    );
    fdc.set_read_id_motor(0, true);
    send(&mut fdc, &[3, 0xdf, 1]);
    fdc
}

/// Sectors of 512 bytes, whose IDs pass every quarter turn from an eighth.
fn four(ids: [u8; 4]) -> Vec<DiskSector> {
    ids.into_iter().map(|id| sector(id, 2)).collect()
}

fn send(fdc: &mut Upd765a, bytes: &[u8]) {
    for &byte in bytes {
        fdc.write_data(byte);
    }
}

fn command(fdc: &mut Upd765a, bytes: &[u8]) {
    send(fdc, &[8]); // Acknowledge drive attention after spin-up.
    while fdc.read_status() & 0xc0 == 0xc0 {
        fdc.read_data();
    }
    send(fdc, bytes);
}

fn tick(fdc: &mut Upd765a, count: usize) {
    for _ in 0..count {
        fdc.tick();
    }
}

/// Tick until the controller asks for service, and say how long it took.
fn wait(fdc: &mut Upd765a) -> usize {
    for ticks in 0..=3 * TURN {
        if fdc.read_status() & 0x80 != 0 {
            assert!(fdc.interrupt);
            return ticks;
        }
        assert!(!fdc.interrupt);
        fdc.tick();
    }
    panic!("no request in three turns");
}

/// Take a field at the pace the disk supplies it. The last byte is taken as
/// its slot begins, so this lasts one byte less than the field.
fn read_field(fdc: &mut Upd765a, id: u8, length: usize) {
    for byte in 0..length {
        assert_eq!(wait(fdc), if byte == 0 { 0 } else { BYTE });
        assert_eq!(fdc.read_status(), 0xf0);
        assert_eq!(fdc.read_data(), id, "byte {byte}");
    }
}

/// Supply a field, and stop at the end of its last byte's slot.
fn write_field(fdc: &mut Upd765a, value: u8, length: usize) {
    for byte in 0..length {
        assert_eq!(wait(fdc), if byte == 0 { 0 } else { BYTE });
        assert_eq!(fdc.read_status(), 0xb0);
        fdc.write_data(value);
    }
    tick(fdc, BYTE);
}

fn result(fdc: &mut Upd765a) -> [u8; 7] {
    assert_eq!(fdc.read_status(), 0xd0);
    let bytes = std::array::from_fn(|_| fdc.read_data());
    assert_eq!(fdc.read_status(), 0x80);
    bytes
}

fn track(fdc: &Upd765a, side: usize) -> &[DiskSector] {
    &fdc.disk_for_export(0).expect("mounted").tracks[side][0].sectors
}

#[test]
fn read_deleted_data_waits_for_each_id() {
    let mut fdc = controller(vec![vec![
        deleted(1),
        sector(3, 2),
        deleted(2),
        sector(4, 2),
    ]]);
    tick(&mut fdc, 10_000);
    command(&mut fdc, &[0x4c, 0, 0, 0, 1, 2, 2, 0x2a, 0xff]);
    assert_eq!(fdc.read_status(), SEARCHING);
    assert_eq!(wait(&mut fdc), 15_000 + READ_PREAMBLE);
    read_field(&mut fdc, 1, 512);
    assert_eq!(fdc.read_status(), SEARCHING);
    // Two sectors round, less the 511 bytes already read.
    assert_eq!(wait(&mut fdc), 100_000 - 511 * BYTE);
    read_field(&mut fdc, 2, 512);
    assert_eq!(result(&mut fdc), [0x40, 0x80, 0, 0, 0, 2, 2]);
}

#[test]
fn missing_deleted_sector_ends_at_the_second_index() {
    let mut fdc = controller(vec![four([1, 2, 3, 4])]);
    tick(&mut fdc, 150_000);
    command(&mut fdc, &[0x4c, 0, 0, 0, 9, 2, 9, 0x2a, 0xff]);
    assert_eq!(wait(&mut fdc), 50_000 + TURN);
    assert_eq!(result(&mut fdc), [0x40, 4, 0, 0, 0, 9, 2]);
}

#[test]
fn a_read_looks_for_the_next_id_from_where_it_skipped_a_sector() {
    // Sector 2 is skipped. Sector 3 comes before it on the track.
    let mut fdc = controller(vec![vec![
        sector(1, 2),
        sector(3, 2),
        deleted(2),
        sector(4, 2),
    ]]);
    command(&mut fdc, &[0x66, 0, 0, 0, 1, 2, 3, 0x2a, 0xff]);
    assert_eq!(wait(&mut fdc), 25_000 + READ_PREAMBLE);
    read_field(&mut fdc, 1, 512);
    // The mark of sector 2 is found half a turn on, and then sector 3 passes
    // three quarters of a turn after that.
    assert_eq!(wait(&mut fdc), 250_000 - 511 * BYTE);
    read_field(&mut fdc, 3, 512);
    assert_eq!(result(&mut fdc), [0x40, 0x80, 0, 0, 0, 3, 2]);
}

#[test]
fn multitrack_read_finds_the_second_side_at_the_same_angle() {
    let mut second = four([4, 3, 1, 2]);
    second.iter_mut().for_each(|sector| sector.h = 1);
    let mut fdc = controller(vec![four([1, 2, 3, 4]), second]);
    command(&mut fdc, &[0xc6, 0, 0, 0, 1, 2, 1, 0x2a, 0xff]);
    assert_eq!(wait(&mut fdc), 25_000 + READ_PREAMBLE);
    read_field(&mut fdc, 1, 512);
    assert_eq!(wait(&mut fdc), 100_000 - 511 * BYTE);
    read_field(&mut fdc, 1, 512);
    assert_eq!(result(&mut fdc), [0x44, 0x80, 0, 0, 1, 1, 2]);
}

#[test]
fn read_track_starts_at_the_index_and_takes_ids_as_they_pass() {
    for (phase, to_index) in [(0, 200_000), (30_000, 170_000), (199_999, 1)] {
        let mut fdc = controller(vec![four([7, 1, 9, 2])]);
        tick(&mut fdc, phase);
        command(&mut fdc, &[0x42, 0, 0, 0, 1, 2, 5, 0x2a, 0xff]);
        assert_eq!(wait(&mut fdc), to_index + 25_000 + READ_PREAMBLE);
        for (index, id) in [7, 1, 9, 2, 7].into_iter().enumerate() {
            if index != 0 {
                assert_eq!(fdc.read_status(), SEARCHING);
                assert_eq!(wait(&mut fdc), 50_000 - 511 * BYTE);
            }
            read_field(&mut fdc, id, 512);
        }
        assert_eq!(result(&mut fdc), [0x40, 0x84, 0, 0, 0, 1, 2]);
    }
}

#[test]
fn read_track_loads_the_head_before_it_looks_for_the_index() {
    let mut fdc = controller(vec![four([1, 2, 3, 4])]);
    send(&mut fdc, &[3, 0xdf, 3]); // One unit: 4 ms.
    tick(&mut fdc, 197_000);
    command(&mut fdc, &[0x42, 0, 0, 0, 1, 2, 1, 0x2a, 0xff]);
    // The index 3 ms away passes while the head loads.
    assert_eq!(wait(&mut fdc), 3_000 + TURN + 25_000 + READ_PREAMBLE);
}

#[test]
fn read_track_ends_on_the_second_index_of_a_track_without_ids() {
    let mut fdc = controller(vec![vec![]]);
    tick(&mut fdc, 50_000);
    command(&mut fdc, &[0x42, 0, 0, 0, 1, 2, 9, 0x2a, 0xff]);
    assert_eq!(wait(&mut fdc), 150_000 + TURN);
    assert_eq!(&result(&mut fdc)[..3], [0x40, 1, 0]);
}

#[test]
fn a_long_sector_leaves_time_to_reach_the_short_one_after_it() {
    // Equal shares would be 1,250 bytes each, and the ID after the 4,096-byte
    // field would pass while that field was still being read.
    let track = vec![
        sector(1, 5),
        sector(2, 0),
        sector(3, 0),
        sector(4, 0),
        sector(5, 0),
    ];
    // What is left when every field has its 62 bytes of marks and checks.
    let spare = 6250 - (4096 + 4 * 128 + 5 * 62);
    let short = (128 + 62) * BYTE + spare * BYTE / 5;
    let long = (4096 + 62) * BYTE + spare * BYTE / 5;
    let mut fdc = controller(vec![track]);
    let mut ids = Vec::new();
    let mut waits = Vec::new();
    for _ in 0..6 {
        command(&mut fdc, &[0x4a, 0]);
        waits.push(wait(&mut fdc));
        ids.push(result(&mut fdc)[5]);
    }
    assert_eq!(ids, [1, 2, 3, 4, 5, 1]);
    let expected = [short / 2, long, short, short, short, short];
    for (wait, expected) in waits.into_iter().zip(expected) {
        assert!(wait.abs_diff(expected) <= 1, "{wait} for {expected}");
    }

    command(&mut fdc, &[0x46, 0, 0, 0, 1, 5, 1, 0x2a, 0xff]);
    wait(&mut fdc);
    read_field(&mut fdc, 1, 4096);
    result(&mut fdc);
    command(&mut fdc, &[0x4a, 0]);
    assert!(wait(&mut fdc) < short);
    assert_eq!(result(&mut fdc)[5], 2);
}

#[test]
fn scan_waits_for_each_id() {
    for (opcode, first, second) in [(0x51, 9, 2), (0x59, 0, 2), (0x5d, 9, 2)] {
        let mut fdc = controller(vec![four([2, 1, 3, 4])]);
        tick(&mut fdc, 10_000);
        command(&mut fdc, &[opcode, 0, 0, 0, 1, 2, 4, 0x2a, 1]);
        assert_eq!(fdc.read_status(), SEARCHING);
        assert_eq!(wait(&mut fdc), 65_000 + WRITE_PREAMBLE);
        write_field(&mut fdc, first, 512);
        assert_eq!(fdc.read_status(), SEARCHING);
        assert_eq!(wait(&mut fdc), 150_000 - 512 * BYTE);
        write_field(&mut fdc, second, 512);
        assert_eq!(result(&mut fdc), [0, 0, 8, 0, 0, 2, 2]);
    }
}

#[test]
fn scan_searches_again_after_a_skipped_sector() {
    let mut fdc = controller(vec![vec![
        deleted(1),
        sector(3, 2),
        sector(2, 2),
        sector(4, 2),
    ]]);
    command(&mut fdc, &[0x71, 0, 0, 0, 1, 2, 4, 0x2a, 1]);
    assert_eq!(wait(&mut fdc), 125_000 + WRITE_PREAMBLE);
    write_field(&mut fdc, 2, 512);
    assert_eq!(result(&mut fdc), [0, 0, 0x48, 0, 0, 2, 2]);
}

#[test]
fn scan_without_an_id_ends_at_the_second_index_or_when_the_drive_stops() {
    for (sectors, st1) in [(four([1, 2, 3, 4]), 4), (vec![], 1)] {
        let mut fdc = controller(vec![sectors]);
        tick(&mut fdc, 100_000);
        command(&mut fdc, &[0x51, 0, 0, 0, 9, 2, 9, 0x2a, 1]);
        assert_eq!(wait(&mut fdc), 100_000 + TURN);
        assert_eq!(result(&mut fdc), [0x40, st1, 0, 0, 0, 9, 2]);
    }
    for before in [true, false] {
        let mut fdc = controller(vec![four([1, 2, 3, 4])]);
        fdc.set_ready(0, !before);
        command(&mut fdc, &[0x51, 0, 0, 0, 1, 2, 1, 0x2a, 1]);
        if !before {
            assert_eq!(fdc.read_status(), SEARCHING);
            fdc.set_ready(0, false);
            fdc.tick();
        }
        assert_eq!(result(&mut fdc), [0x48, 0, 0, 0, 0, 1, 2]);
    }
}

#[test]
fn every_write_waits_for_each_id() {
    for (opcode, mark) in [(0x45, 0), (0x49, 0x40)] {
        let mut fdc = controller(vec![four([1, 3, 2, 4])]);
        tick(&mut fdc, 10_000);
        command(&mut fdc, &[opcode, 0, 0, 0, 1, 2, 2, 0x2a, 0xff]);
        assert_eq!(fdc.read_status(), SEARCHING);
        assert_eq!(wait(&mut fdc), 15_000 + WRITE_PREAMBLE);
        write_field(&mut fdc, 0x61, 512);
        assert_eq!(fdc.read_status(), SEARCHING);
        assert!(fdc.disk_for_export(0).is_err());
        assert_eq!(wait(&mut fdc), 100_000 - 512 * BYTE);
        write_field(&mut fdc, 0x62, 512);
        assert_eq!(result(&mut fdc), [0x40, 0x80, 0, 1, 0, 1, 2]);
        let marks: Vec<_> = track(&fdc, 0).iter().map(|s| (s.data[0], s.st2)).collect();
        assert_eq!(marks, [(0x61, mark), (3, 0), (0x62, mark), (4, 0)]);
    }
}

#[test]
fn multitrack_write_waits_on_the_second_side() {
    let mut second = four([4, 3, 1, 2]);
    second.iter_mut().for_each(|sector| sector.h = 1);
    let mut fdc = controller(vec![four([1, 2, 3, 4]), second]);
    command(&mut fdc, &[0xc5, 0, 0, 0, 1, 2, 1, 0x2a, 0xff]);
    assert_eq!(wait(&mut fdc), 25_000 + WRITE_PREAMBLE);
    write_field(&mut fdc, 0x61, 512);
    assert_eq!(wait(&mut fdc), 100_000 - 512 * BYTE);
    write_field(&mut fdc, 0x62, 512);
    assert_eq!(&result(&mut fdc)[..3], [0x40, 0x80, 0]);
    assert_eq!(track(&fdc, 0)[0].data, [0x61; 512]);
    assert_eq!(track(&fdc, 1)[2].data, [0x62; 512]);
}

#[test]
fn missing_later_write_keeps_the_sector_already_written() {
    let mut fdc = controller(vec![four([1, 3, 4, 5])]);
    command(&mut fdc, &[0x45, 0, 0, 0, 1, 2, 2, 0x2a, 0xff]);
    wait(&mut fdc);
    write_field(&mut fdc, 0x61, 512);
    let written = 25_000 + WRITE_PREAMBLE + 512 * BYTE;
    assert_eq!(wait(&mut fdc), 2 * TURN - written);
    assert_eq!(result(&mut fdc), [0x40, 4, 0, 0, 0, 2, 2]);
    assert_eq!(track(&fdc, 0)[0].data, [0x61; 512]);
}

#[test]
fn single_density_commands_wait_for_their_ids() {
    let mut fdc = controller(vec![four([1, 2, 3, 4])]);
    command(&mut fdc, &[0x06, 0, 0, 0, 2, 2, 2, 0x2a, 0xff]);
    assert_eq!(wait(&mut fdc), 75_000 + 19 * 2 * BYTE);
}

#[test]
fn format_runs_from_one_index_to_the_next() {
    for late in [0, 9] {
        let mut fdc = controller(vec![four([1, 2, 3, 4])]);
        tick(&mut fdc, 60_000);
        command(&mut fdc, &[0x4d, 0, 2, 2, 0x52, 0xe5]);
        assert_eq!(fdc.read_status(), SEARCHING);
        assert!(fdc.disk_for_export(0).is_err());
        assert_eq!(wait(&mut fdc), 140_000 + 162 * BYTE);
        let mut elapsed = 162 * BYTE;
        for (byte, value) in [0, 0, 9, 2, 0, 0, 8, 2].into_iter().enumerate() {
            if byte != 0 {
                elapsed += wait(&mut fdc);
            }
            tick(&mut fdc, late);
            elapsed += late;
            fdc.write_data(value);
        }
        assert_eq!(elapsed + wait(&mut fdc), TURN);
        assert_eq!(result(&mut fdc), [0, 0, 0, 0, 0, 9, 2]);
        let ids: Vec<_> = track(&fdc, 0).iter().map(|sector| sector.id).collect();
        assert_eq!(ids, [9, 8]);
    }
}

#[test]
fn format_can_stop_before_the_index_without_touching_the_track() {
    for (stop, status) in [(0, [0x40, 2]), (1, [0x48, 0]), (2, [0x48, 0])] {
        let mut fdc = controller(vec![four([1, 2, 3, 4])]);
        let before = track(&fdc, 0).to_vec();
        command(&mut fdc, &[0x4d, 0, 2, 9, 0x52, 0xe5]);
        tick(&mut fdc, 1_000);
        match stop {
            0 => fdc.set_write_protect(0, true),
            1 => fdc.set_ready(0, false),
            _ => fdc.eject_disk(0),
        }
        fdc.tick();
        assert_eq!(result(&mut fdc), [status[0], status[1], 0, 0, 0, 0, 2]);
        if stop != 2 {
            for (before, after) in before.iter().zip(track(&fdc, 0)) {
                assert_eq!((before.id, &before.data), (after.id, &after.data));
            }
        }
    }
}

#[test]
fn a_host_that_supplies_no_motor_waits_for_nothing() {
    for (bytes, preamble) in [
        (&[0x4c, 0, 0, 0, 3, 2, 3, 0x2a, 0xff][..], READ_PREAMBLE),
        (&[0x42, 0, 0, 0, 1, 2, 1, 0x2a, 0xff], READ_PREAMBLE),
        (&[0x51, 0, 0, 0, 3, 2, 3, 0x2a, 1], WRITE_PREAMBLE),
        (&[0x49, 0, 0, 0, 3, 2, 3, 0x2a, 0xff], WRITE_PREAMBLE),
        (&[0x4d, 0, 2, 2, 0x52, 0xe5], 162 * BYTE),
    ] {
        let mut turning = controller(vec![four([1, 2, 3, 4])]);
        let mut fdc = Upd765a::new(1_000_000);
        let disk = turning.disk_for_export(0).expect("mounted").clone();
        fdc.insert_disk_with_writable(0, disk, true);
        for fdc in [&mut fdc, &mut turning] {
            fdc.set_ready(0, true);
            tick(fdc, 40_000);
            command(fdc, bytes);
        }
        assert_eq!(wait(&mut fdc), preamble);
        assert!(wait(&mut turning) > preamble + 50_000);
    }
}

#[test]
fn a_wait_can_be_saved_and_counted_off_at_once() {
    for (bytes, load) in [
        (&[0x42, 0, 0, 0, 1, 2, 1, 0x2a, 0xff][..], 1),
        (&[0x42, 0, 0, 0, 1, 2, 1, 0x2a, 0xff], 9),
        (&[0x4d, 0, 2, 2, 0x52, 0xe5], 1),
        (&[0x51, 0, 0, 0, 3, 2, 3, 0x2a, 1], 1),
        (&[0x49, 0, 0, 0, 3, 2, 3, 0x2a, 0xff], 1),
        (&[0x6c, 0, 0, 0, 3, 2, 3, 0x2a, 0xff], 1),
    ] {
        let mut fdc = controller(vec![four([1, 2, 3, 4])]);
        send(&mut fdc, &[3, 0xdf, load]);
        command(&mut fdc, bytes);
        tick(&mut fdc, 1_000);
        assert_eq!(fdc.read_status(), SEARCHING);
        assert!(fdc.quiet_ticks() > 900, "{:?}", fdc.quiet_ticks());
        let saved = postcard::to_allocvec(&fdc).expect("save");
        let timing = postcard::to_allocvec(&fdc.read_id_timing()).expect("save");
        let mut restored: Upd765a = postcard::from_bytes(&saved).expect("load");
        // Without its wait, the controller would never finish the command.
        assert!(!restored.restore_read_id_timing(controller(vec![]).read_id_timing()));
        assert!(restored.restore_read_id_timing(postcard::from_bytes(&timing).expect("load")));
        let left = wait(&mut fdc);
        restored.run(left as u32 - 1);
        assert_eq!(restored.read_status() & 0x80, 0);
        restored.run(1);
        assert_eq!(restored.read_status(), fdc.read_status());
        assert_eq!(
            postcard::to_allocvec(&restored.read_id_timing()).expect("save"),
            postcard::to_allocvec(&fdc.read_id_timing()).expect("save"),
        );
    }
}

#[test]
fn an_old_read_track_can_be_put_back_in_step_with_the_disk() {
    for (phase, taken) in [(0, 0), (90_000, 200), (190_000, 700)] {
        let mut fdc = Upd765a::new(1_000_000);
        let disk = controller(vec![four([7, 1, 9, 2])]);
        fdc.insert_disk(0, disk.disk_for_export(0).expect("mounted").clone());
        // A command given before the motor is known starts at once, as every
        // Read Track once did.
        command(&mut fdc, &[0x42, 0, 0, 0, 1, 2, 4, 0x2a, 0xff]);
        let mut bytes = Vec::new();
        for _ in 0..taken {
            wait(&mut fdc);
            bytes.push(fdc.read_data());
        }
        // Give the disk a position that has nothing to do with the read.
        let mut turned = Upd765a::new(1_000_000);
        turned.set_read_id_motor(0, true);
        tick(&mut turned, phase);
        assert!(fdc.restore_read_id_timing(turned.read_id_timing()));
        fdc.align_read_track();
        loop {
            wait(&mut fdc);
            if fdc.read_status() == 0xd0 {
                break;
            }
            bytes.push(fdc.read_data());
        }
        let expected: Vec<_> = [7, 1, 9, 2].into_iter().flat_map(|id| [id; 512]).collect();
        assert!(bytes == expected, "{phase} {taken}");
        assert_eq!(result(&mut fdc)[..3], [0x40, 0x84, 0]);
    }
}
