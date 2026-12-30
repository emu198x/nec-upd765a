//! Digital timing on sector-only media, using the public register and tick API.

use emu198x_nec_upd765a::{DiskImage, DiskSector, DiskTrack, ReadIdTiming, Upd765a};

const HOST_HZ: u64 = 10_000;

fn controller(ids: &[u8]) -> Upd765a {
    let mut fdc = Upd765a::new(HOST_HZ);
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
    fdc
}

fn command(fdc: &mut Upd765a, bytes: &[u8]) {
    for &byte in bytes {
        fdc.write_data(byte);
    }
}

fn tick(fdc: &mut Upd765a, ticks: usize) {
    for _ in 0..ticks {
        fdc.tick();
    }
}

fn start(fdc: &mut Upd765a) {
    command(fdc, &[8]); // Acknowledge any attention from the motor and mount.
    while fdc.read_status() & 0x80 != 0 && fdc.read_status() & 0x40 != 0 {
        fdc.read_data();
    }
    command(fdc, &[0x4a, 0]);
    assert_eq!(fdc.read_status(), 0x10);
    assert!(!fdc.interrupt);
}

fn result(fdc: &mut Upd765a, after_ticks: usize) -> [u8; 7] {
    tick(fdc, after_ticks - 1);
    assert_eq!(
        fdc.read_status(),
        0x10,
        "still searching before the boundary"
    );
    assert!(!fdc.interrupt);
    fdc.tick();
    assert_eq!(fdc.read_status(), 0xd0);
    assert!(fdc.interrupt);
    let bytes = std::array::from_fn(|_| fdc.read_data());
    assert!(!fdc.interrupt);
    assert_eq!(fdc.read_status(), 0x80);
    bytes
}

#[test]
fn elapsed_time_selects_the_next_recorded_id_and_repeats_after_one_turn() {
    let replay = |initial, wait| {
        let mut fdc = controller(&[4, 7, 9, 2]);
        fdc.set_read_id_motor(0, true);
        tick(&mut fdc, initial);
        start(&mut fdc);
        result(&mut fdc, wait)
    };

    assert_eq!(replay(100, 150), [0, 0, 0, 0, 0, 4, 2]);
    assert_eq!(replay(850, 400), [0, 0, 0, 0, 0, 9, 2]);
    assert_eq!(replay(2100, 150), replay(100, 150));
}

#[test]
fn head_load_can_advance_past_an_id_before_search_starts() {
    let mut fdc = controller(&[4, 7, 9, 2]);
    fdc.set_read_id_motor(0, true);
    // HLT=4 is 16 ms, which puts the first ID behind the head.
    command(&mut fdc, &[3, 0xdf, 8]);
    tick(&mut fdc, 100);
    start(&mut fdc);
    assert_eq!(result(&mut fdc, 650), [0, 0, 0, 0, 0, 7, 2]);
}

/// The µPD765A/B data sheet (printed 5-4) says RESET does not affect HLT.
#[test]
fn reset_keeps_the_programmed_head_load_time() {
    let mut fdc = controller(&[4, 7, 9, 2]);
    fdc.set_read_id_motor(0, true);
    command(&mut fdc, &[3, 0xdf, 8]);
    fdc.reset();
    tick(&mut fdc, 100);
    start(&mut fdc);
    assert_eq!(result(&mut fdc, 650), [0, 0, 0, 0, 0, 7, 2]);
}

#[test]
fn missing_id_waits_for_two_index_crossings_after_head_load() {
    let replay = |initial, wait, hlt: u8| {
        let mut fdc = controller(&[]);
        fdc.set_read_id_motor(0, true);
        command(&mut fdc, &[3, 0xdf, hlt << 1]);
        tick(&mut fdc, initial);
        start(&mut fdc);
        result(&mut fdc, wait)
    };
    assert_eq!(&replay(1000, 3000, 0)[..3], &[0x40, 0x05, 0]);
    assert_eq!(&replay(1750, 2250, 0)[..3], &[0x40, 0x05, 0]);
    assert_eq!(replay(3000, 3000, 0), replay(1000, 3000, 0));
    // This search starts after the first index has already passed.
    assert_eq!(replay(1900, 4100, 4), replay(1000, 3000, 0));
}

#[test]
fn ready_loss_or_eject_ends_a_search_with_not_ready_and_result_irq() {
    for eject in [false, true] {
        let mut fdc = controller(&[4]);
        fdc.set_read_id_motor(0, true);
        start(&mut fdc);
        tick(&mut fdc, 100);
        if eject {
            fdc.eject_disk(0);
        } else {
            fdc.set_ready(0, false);
            fdc.tick();
        }
        assert_eq!(fdc.read_status(), 0xd0);
        assert!(fdc.interrupt);
        let bytes: [u8; 7] = std::array::from_fn(|_| fdc.read_data());
        assert_eq!(&bytes[..3], &[0x48, 0, 0]);
        assert!(!fdc.interrupt);
        assert_eq!(fdc.read_status(), 0x80);
    }
}

#[test]
fn timing_restore_checks_that_an_in_flight_search_matches_the_controller() {
    let mut fdc = controller(&[]);
    fdc.set_read_id_motor(0, true);
    start(&mut fdc);
    tick(&mut fdc, 2100);
    assert!(!fdc.restore_read_id_timing(ReadIdTiming::default()));
    let mut idle = controller(&[]);
    assert!(!idle.restore_read_id_timing(fdc.read_id_timing()));
    let mut restored = fdc.clone();
    assert!(restored.restore_read_id_timing(fdc.read_id_timing()));
    assert_eq!(result(&mut restored, 1900), result(&mut fdc, 1900));
}
