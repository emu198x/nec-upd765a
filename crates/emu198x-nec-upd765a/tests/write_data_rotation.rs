use emu198x_nec_upd765a::{DiskImage, DiskSector, DiskTrack, Upd765a};

fn start(phase: usize, sector: u8, writable: bool) -> Upd765a {
    let mut fdc = Upd765a::new(1_000_000);
    let media = DiskImage {
        sides: 1,
        tracks_per_side: 1,
        tracks: vec![vec![DiskTrack {
            sectors: [4, 7, 9, 2]
                .into_iter()
                .map(|id| DiskSector {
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
    };
    fdc.insert_disk_with_writable(0, media, writable);
    fdc.set_read_id_motor(0, true);
    tick(&mut fdc, phase);
    fdc.write_data(8); // Drain drive attention before observing execution IRQ.
    while fdc.read_status() & 0xc0 == 0xc0 {
        fdc.read_data();
    }
    for command in [
        &[3, 0xdf, 1][..],
        &[0x45, 0, 0, 0, sector, 2, sector, 0x2a, 0xff],
    ] {
        for &byte in command {
            fdc.write_data(byte);
        }
    }
    fdc
}

fn tick(fdc: &mut Upd765a, count: usize) {
    for _ in 0..count {
        fdc.tick();
    }
}

fn field(fdc: &Upd765a) -> &DiskSector {
    fdc.disk_for_export(0)
        .expect("mounted fixture")
        .sector(0, 0, 7)
        .expect("sector 7")
}

fn result(fdc: &mut Upd765a) -> [u8; 7] {
    assert_eq!(fdc.read_status(), 0xd0);
    assert!(fdc.interrupt);
    let bytes = std::array::from_fn(|_| fdc.read_data());
    assert_eq!(fdc.read_status(), 0x80);
    bytes
}

#[test]
fn first_write_request_waits_for_the_id_and_keeps_the_byte_cadence() {
    for (phase, wait) in [(10_000, 65_000), (80_000, 195_000), (210_000, 65_000)] {
        let mut fdc = start(phase, 7, true);
        let request = wait + 38 * 32;
        tick(&mut fdc, request - 1);
        assert_eq!(fdc.read_status(), 0x30);
        assert!(!fdc.interrupt);
        assert!(fdc.disk_for_export(0).is_err());
        fdc.tick();
        assert_eq!(fdc.read_status(), 0xb0);
        fdc.write_data(0x71);
        tick(&mut fdc, 31);
        assert_eq!(fdc.read_status(), 0x30);
        fdc.tick();
        assert_eq!(fdc.read_status(), 0xb0);
        fdc.write_data(0x72);
        tick(&mut fdc, 64);
        assert_eq!(result(&mut fdc), [0x40, 0x10, 0, 0, 0, 7, 2]);
        assert_eq!(&field(&fdc).data[..3], &[0x71, 0x72, 7]);
        assert_eq!((field(&fdc).st1, field(&fdc).st2), (0x20, 0x20));
    }
}

#[test]
fn missing_write_id_reaches_the_second_index_without_changing_the_image() {
    let mut fdc = start(100_000, 10, true);
    tick(&mut fdc, 299_999);
    assert_eq!(fdc.read_status(), 0x30);
    assert!(!fdc.interrupt);
    fdc.tick();
    assert_eq!(result(&mut fdc), [0x40, 4, 0, 0, 0, 10, 2]);
    assert_eq!(field(&fdc).data, vec![7; 512]);
    assert_eq!((field(&fdc).st1, field(&fdc).st2), (0, 0));
}

#[test]
fn protection_and_ready_changes_abort_before_any_media_mutation() {
    let mut protected = start(10_000, 7, false);
    assert_eq!(result(&mut protected), [0x40, 2, 0, 0, 0, 7, 2]);
    for ready in [true, false] {
        let mut fdc = start(10_000, 7, true);
        tick(&mut fdc, 100);
        if ready {
            fdc.set_write_protect(0, true);
        } else {
            fdc.set_ready(0, false);
        }
        fdc.tick();
        let expected = if ready { [0x40, 2] } else { [0x48, 0] };
        assert_eq!(result(&mut fdc), [expected[0], expected[1], 0, 0, 0, 7, 2]);
        assert_eq!(field(&fdc).data, vec![7; 512]);
        assert_eq!((field(&fdc).st1, field(&fdc).st2), (0, 0));
    }
}
