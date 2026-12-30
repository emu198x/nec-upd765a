//! Running many ticks at once has to match ticking, whatever the controller is
//! doing and whenever the host interferes.

use emu198x_nec_upd765a::{DiskImage, DiskSector, DiskTrack, Upd765a};

struct Random(u32);

impl Random {
    fn below(&mut self, limit: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) % limit
    }
}

/// Five 256-byte sectors on each of three cylinders.
fn disk() -> DiskImage {
    let track = |cylinder| DiskTrack {
        sectors: (1..=5)
            .map(|id| DiskSector {
                c: cylinder,
                h: 0,
                id,
                n: 1,
                st1: 0,
                st2: if id == 4 { 0x40 } else { 0 },
                data: vec![id.wrapping_mul(cylinder + 7); 256],
            })
            .collect(),
    };
    DiskImage {
        sides: 1,
        tracks_per_side: 3,
        tracks: vec![(0..3).map(track).collect()],
    }
}

/// A command and its parameters, mostly ones that find their sector.
fn command(random: &mut Random) -> Vec<u8> {
    let unit = u8::from(random.below(8) == 0);
    let cylinder = random.below(3) as u8;
    let sector = 1 + random.below(6) as u8;
    let transfer = |code| vec![code, unit, cylinder, 0, sector, 1, 5, 10, 0xFF];
    match random.below(12) {
        0 => vec![0x03, random.below(256) as u8, random.below(64) as u8 & 0xFE],
        1 | 2 => vec![0x0F, unit, cylinder],
        3 => vec![0x07, unit],
        4 => vec![0x4A, unit],
        5 | 6 => transfer(0x46),
        7 => transfer(0x4C),
        8 => transfer(0x45),
        9 => transfer(0x42),
        // Scan Equal, whose last byte is the step between sectors.
        10 => vec![0x51, unit, cylinder, 0, sector, 1, 5, 10, 1],
        _ => vec![0x4D, unit, 1, 5, 10, 0xE5],
    }
}

#[test]
fn running_matches_ticking() {
    let (mut requests, mut interrupts, mut counted, mut commands) = (0, 0, 0_u64, 0);
    for seed in 1..=40 {
        let mut random = Random(0x9E37_79B1_u32.wrapping_mul(seed));
        let hz = [4_000_000, 3_546_895][seed as usize % 2];
        let mut chips = [Upd765a::new(hz), Upd765a::new(hz)];
        for chip in &mut chips {
            chip.set_drive_select_mask(1);
            chip.insert_disk(0, disk());
            chip.set_ready(0, true);
            chip.set_ready(1, false);
            if seed % 3 == 0 {
                chip.set_read_id_motor(0, true);
            }
        }
        let mut sending: Vec<u8> = Vec::new();
        for step in 0..1_000 {
            let [run, ticked] = &mut chips;
            let status = ticked.read_status();
            assert_eq!(run.read_status(), status, "seed {seed}, step {step}");
            // Serve most requests, and start a command when idle.
            if status & 0xC0 == 0xC0 && random.below(12) != 0 {
                requests += 1;
                assert_eq!(run.read_data(), ticked.read_data());
            } else if status & 0x80 != 0 && status & 0x40 == 0 && random.below(12) != 0 {
                let byte = if status & 0x20 != 0 {
                    random.below(256) as u8
                } else {
                    if sending.is_empty() {
                        sending = command(&mut random);
                        if ticked.interrupt {
                            interrupts += 1;
                            sending = vec![0x08];
                        }
                        commands += 1;
                        sending.reverse();
                    }
                    sending.pop().expect("a command byte")
                };
                run.write_data(byte);
                ticked.write_data(byte);
            }
            if random.below(300) == 0 {
                let ready = random.below(3) != 0;
                run.set_ready(0, ready);
                ticked.set_ready(0, ready);
            }
            if seed % 3 == 0 && random.below(100) == 0 {
                let running = random.below(3) != 0;
                run.set_read_id_motor(0, running);
                ticked.set_read_id_motor(0, running);
            }
            let limit = [8, 200, 3_000, 5_000][random.below(4) as usize];
            let ticks = 1 + random.below(limit);
            let quiet = ticked.quiet_ticks();
            let before = (ticked.read_status(), ticked.interrupt);
            for tick in 0..ticks {
                ticked.tick();
                if tick < quiet {
                    counted += 1;
                    let after = (ticked.read_status(), ticked.interrupt);
                    assert_eq!(after, before, "seed {seed}, step {step}: {tick} of {quiet}");
                }
            }
            run.run(ticks);
            assert!(
                state(run) == state(ticked),
                "seed {seed}, step {step}: state after {ticks} ticks"
            );
        }
    }
    assert!(
        requests > 2_000 && interrupts > 100 && commands > 500 && counted > 10_000_000,
        "too little happened: {requests} {interrupts} {commands} {counted}"
    );
}

fn state(chip: &Upd765a) -> (Vec<u8>, Vec<u8>) {
    (
        postcard::to_allocvec(chip).expect("saves"),
        postcard::to_allocvec(&chip.read_id_timing()).expect("saves"),
    )
}
