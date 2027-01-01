//! Commands sent after a seek without Sense Interrupt Status (SIS).
//!
//! NEC, uPD765 data sheet, December 1978, printed p16, calls the next command
//! invalid. Ocean's Spectrum +3 disks of Platoon (1988) and The New Zealand
//! Story (1989) never send SIS between Recalibrate, Seek and Read Track, so the
//! controller in that machine accepts them.
use emu198x_nec_upd765a::{DiskImage, DiskSector, DiskTrack, Upd765a};

/// The +3's CPU clock, which these cases were written against: the +3
/// ticks the controller once per T-state.
const SPECTRUM_128_CPU_HZ: u64 = 3_546_895;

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

/// Drive 0 on a disk of eight tracks, with one sector each. It steps at the
/// fastest rate, 2 ms.
fn controller() -> Upd765a {
    let mut fdc = Upd765a::new(SPECTRUM_128_CPU_HZ);
    send(&mut fdc, &[3, 0xf0, 3]);
    let track = |c| DiskTrack {
        sectors: vec![DiskSector {
            c,
            h: 0,
            id: 1,
            n: 2,
            st1: 0,
            st2: 0,
            data: vec![c; 512],
        }],
    };
    fdc.insert_disk(
        0,
        DiskImage {
            sides: 1,
            tracks_per_side: 8,
            tracks: vec![(0..8).map(track).collect()],
        },
    );
    fdc
}

#[test]
fn a_command_is_accepted_before_a_seek_is_acknowledged() {
    let mut fdc = controller();
    send(&mut fdc, &[0x0f, 0, 7]);
    tick(&mut fdc, 200_000);
    assert_eq!(fdc.read_status(), 0x81, "the seek status waits");
    send(&mut fdc, &[4, 0]);
    assert_eq!(fdc.read_status(), 0xd1);
    assert_eq!(fdc.read_data() & 0x30, 0x20, "ready, and off track zero");
    assert_eq!(fdc.read_status(), 0x81, "the seek status still waits");
    send(&mut fdc, &[8]);
    assert_eq!([fdc.read_data(), fdc.read_data()], [0x20, 7]);
    assert_eq!(fdc.read_status(), 0x80);
}

#[test]
fn a_loader_can_recalibrate_seek_and_read_without_sense_interrupt() {
    let mut fdc = controller();
    send(&mut fdc, &[0x0f, 0, 4]);
    tick(&mut fdc, 200_000);
    send(&mut fdc, &[7, 0]);
    tick(&mut fdc, 200_000);
    send(&mut fdc, &[0x0f, 0, 6]);
    // SIS finds nothing to report while the second seek is under way, so the
    // status of the recalibrate cannot pass for it.
    tick(&mut fdc, 1_000);
    send(&mut fdc, &[8]);
    assert_eq!(fdc.read_data(), 0x80);
    assert_eq!(fdc.read_status(), 0x81);
    tick(&mut fdc, 200_000);
    send(&mut fdc, &[0x42, 0, 6, 0, 1, 2, 1, 0x2a, 0xff]);
    for byte in 0..512 {
        while fdc.read_status() & 0x80 == 0 {
            fdc.tick();
        }
        assert_eq!(fdc.read_data(), 6, "byte {byte}");
    }
    let result: [u8; 7] = std::array::from_fn(|_| fdc.read_data());
    assert_eq!(result[..4], [0x40, 0x80, 0, 6]);
    send(&mut fdc, &[8]);
    assert_eq!([fdc.read_data(), fdc.read_data()], [0x20, 6]);
}
