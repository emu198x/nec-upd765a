//! MFM Read Data searches through the public register and tick API.

use emu198x_nec_upd765a::{DiskImage, DiskSector, DiskTrack, Upd765a};

const PREAMBLE: usize = 39 * 32;

fn controller(ids: &[u8], clocked: bool) -> Upd765a {
    let mut fdc = Upd765a::new(1_000_000);
    fdc.insert_disk(
        0,
        DiskImage {
            sides: 1,
            tracks_per_side: 1,
            tracks: vec![vec![DiskTrack {
                sectors: ids
                    .iter()
                    .map(|&id| DiskSector {
                        c: 0,
                        h: 0,
                        id,
                        n: 2,
                        st1: 0,
                        st2: 0,
                        data: vec![id; 512],
                    })
                    .collect(),
            }]],
        },
    );
    if clocked {
        fdc.set_read_id_motor(0, true);
    }
    send(&mut fdc, &[3, 0xdf, 1]); // HLT=0, non-DMA.
    fdc
}

fn send(fdc: &mut Upd765a, bytes: &[u8]) {
    for &byte in bytes {
        fdc.write_data(byte);
    }
}

fn tick(fdc: &mut Upd765a, count: usize) {
    for _ in 0..count {
        fdc.tick();
    }
}

fn read(fdc: &mut Upd765a, sector: u8) {
    read_through(fdc, sector, sector);
}

fn read_through(fdc: &mut Upd765a, sector: u8, eot: u8) {
    send(fdc, &[8]); // Acknowledge drive attention after spin-up.
    while fdc.read_status() & 0xc0 == 0xc0 {
        fdc.read_data();
    }
    send(fdc, &[0x46, 0, 0, 0, sector, 2, eot, 0x2a, 0xff]);
}

fn result(fdc: &mut Upd765a) -> [u8; 7] {
    assert_eq!(fdc.read_status() & 0xf0, 0xd0);
    assert!(fdc.interrupt);
    let result = std::array::from_fn(|_| fdc.read_data());
    assert_eq!(fdc.read_status(), 0x80);
    assert!(!fdc.interrupt);
    result
}

#[test]
fn search_waits_for_the_requested_id_and_repeats_after_one_turn() {
    for (phase, wait, sector) in [
        (10_000, 65_000, 7),
        (80_000, 195_000, 7),
        (210_000, 65_000, 7),
        (10_000, 15_000, 4),
    ] {
        let mut fdc = controller(&[4, 7, 9, 2], true);
        tick(&mut fdc, phase);
        read(&mut fdc, sector);
        assert_eq!(fdc.read_status(), 0x30);
        assert!(!fdc.interrupt);
        tick(&mut fdc, wait - 1);
        assert_eq!(fdc.read_status(), 0x30);
        fdc.tick();
        assert_eq!(fdc.read_status(), 0x70);
        tick(&mut fdc, PREAMBLE - 1);
        assert_eq!(fdc.read_status(), 0x70);
        fdc.tick();
        assert_eq!(fdc.read_status(), 0xf0);
        assert!(fdc.interrupt);
        // Delay service of the first byte. The next request is still on its
        // original slot and the following overrun has the same deadline.
        tick(&mut fdc, 17);
        assert_eq!(fdc.read_data(), sector);
        tick(&mut fdc, 14);
        assert_eq!(fdc.read_status(), 0x70);
        fdc.tick();
        assert_eq!(fdc.read_status(), 0xf0);
        tick(&mut fdc, 31);
        assert_eq!(fdc.read_status(), 0xf0);
        fdc.tick();
        assert_eq!(result(&mut fdc), [0x40, 0x10, 0, 0, 0, sector, 2]);
    }
}

#[test]
fn non_opted_in_host_keeps_the_existing_preamble() {
    let mut fdc = controller(&[7], false);
    read(&mut fdc, 7);
    assert_eq!(fdc.read_status(), 0x70);
    tick(&mut fdc, PREAMBLE);
    assert_eq!(fdc.read_status(), 0xf0);
    assert_eq!(fdc.read_data(), 7);
}

#[test]
fn missing_sector_and_blank_track_end_at_the_second_index() {
    for (ids, status) in [(&[4, 7, 9, 2][..], 0x04), (&[][..], 0x01)] {
        for (phase, wait) in [(100_000, 300_000), (175_000, 225_000), (300_000, 300_000)] {
            let mut fdc = controller(ids, true);
            tick(&mut fdc, phase);
            read(&mut fdc, 10);
            tick(&mut fdc, wait - 1);
            assert_eq!(fdc.read_status(), 0x30);
            assert!(!fdc.interrupt);
            fdc.tick();
            assert_eq!(result(&mut fdc), [0x40, status, 0, 0, 0, 10, 2]);
        }
    }
}

#[test]
fn ready_loss_or_eject_aborts_before_payload() {
    for eject in [false, true] {
        let mut fdc = controller(&[7], true);
        read(&mut fdc, 7);
        tick(&mut fdc, 100);
        if eject {
            fdc.eject_disk(0);
        } else {
            fdc.set_ready(0, false);
            fdc.tick();
        }
        assert_eq!(result(&mut fdc), [0x48, 0, 0, 0, 0, 7, 2]);
    }
}

fn drain_sector(fdc: &mut Upd765a, sector: u8) {
    for byte in 0..512 {
        if byte != 0 {
            tick(fdc, 32);
        }
        assert_eq!(fdc.read_status(), 0xf0);
        assert!(fdc.interrupt);
        assert_eq!(fdc.read_data(), sector);
    }
}

#[test]
fn later_sector_follows_recorded_order_and_wraps_at_index() {
    for (ids, first_id, id_separation) in [
        ([1, 2, 3, 4], 25_000, 50_000),
        ([1, 3, 2, 4], 25_000, 100_000),
        ([2, 1, 3, 4], 75_000, 150_000),
    ] {
        let mut fdc = controller(&ids, true);
        // Keep head load nonzero so the command uses the initial-load path.
        send(&mut fdc, &[3, 0xdf, 3]);
        read_through(&mut fdc, 1, 2);
        tick(&mut fdc, first_id + PREAMBLE);
        drain_sector(&mut fdc, 1);

        assert_eq!(fdc.read_status(), 0x30);
        assert!(!fdc.interrupt);
        let wait = id_separation - 511 * 32;
        tick(&mut fdc, wait - 1);
        assert_eq!(fdc.read_status(), 0x70);
        assert!(!fdc.interrupt);
        fdc.tick();
        drain_sector(&mut fdc, 2);
        assert_eq!(result(&mut fdc), [0x40, 0x80, 0, 0, 0, 2, 2]);
    }
}

#[test]
fn missing_later_sector_reports_no_data_on_second_index() {
    let mut fdc = controller(&[1, 3, 4, 5], true);
    read_through(&mut fdc, 1, 2);
    tick(&mut fdc, 25_000 + PREAMBLE);
    drain_sector(&mut fdc, 1);
    let first_index = 200_000 - (25_000 + PREAMBLE + 511 * 32);
    tick(&mut fdc, first_index);
    assert_eq!(fdc.read_status(), 0x30);
    assert!(!fdc.interrupt);
    tick(&mut fdc, 199_999);
    assert_eq!(fdc.read_status(), 0x30);
    assert!(!fdc.interrupt);
    fdc.tick();
    assert_eq!(result(&mut fdc), [0x40, 4, 0, 0, 0, 2, 2]);
}

#[test]
fn non_opted_in_host_keeps_contiguous_byte_slots() {
    let mut fdc = controller(&[1, 3, 2, 4], false);
    read_through(&mut fdc, 1, 2);
    tick(&mut fdc, PREAMBLE);
    drain_sector(&mut fdc, 1);
    tick(&mut fdc, 31);
    assert_eq!(fdc.read_status(), 0x70);
    fdc.tick();
    drain_sector(&mut fdc, 2);
    assert_eq!(result(&mut fdc), [0x40, 0x80, 0, 0, 0, 2, 2]);
}
