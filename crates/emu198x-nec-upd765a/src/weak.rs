//! Invented read-to-read variation for weakly recorded floppy sectors.

/// Bytes at the start of the field that always get a change of their own.
const HEAD_LEN: usize = 64;

/// One byte in this many is disturbed, on average. Chosen by eye, not measured.
const NOISE_ONE_IN: u64 = 32;

/// Alters a weak sector's data field the way another read of it might.
///
/// Some copy-protected disks have a sector recorded with very weak
/// magnetisation. The drive's read circuit cannot settle on those bits, so
/// each read returns slightly different bytes. A disk image often holds only
/// one of those readings, so this function makes up the others.
///
/// `field` is the data field as recorded. `rereads` is how many times the
/// sector has been read again in a row. At 0 the field is left as recorded.
///
/// The pattern is invented. It imitates the effect of the noise, and is not
/// measured from a real disk or drive. It depends only on the field's length
/// and `rereads`, so a replay or a restored saved state gives the same bytes.
///
/// Every re-read of a field of at least 65 bytes differs from the recorded
/// bytes, and from the read before it, both within the first 64 bytes and
/// beyond them. A shorter field has only the first part.
pub(crate) fn vary_weak_field(field: &mut [u8], rereads: u32) {
    if rereads == 0 {
        return;
    }

    // Mixing the count first keeps the sequences for nearby counts unrelated.
    let mut noise = SplitMix64(mix(u64::from(rereads)));
    let odd = rereads % 2 == 1;
    let (head, tail) = field.split_at_mut(field.len().min(HEAD_LEN));
    disturb(head, odd, &mut noise);
    disturb(tail, odd, &mut noise);
}

/// Flips a few scattered bits in `part`: an odd number of them if `odd` is
/// set, otherwise an even number, and never none unless `part` is empty.
///
/// Consecutive re-reads alternate between odd and even, so they cannot flip
/// the same set of bits.
fn disturb(part: &mut [u8], odd: bool, noise: &mut SplitMix64) {
    if part.is_empty() {
        return;
    }

    // One byte, the anchor, always changes. The others change by chance.
    let anchor_draw = noise.next();
    let anchor = (noise.next() % part.len() as u64) as usize;
    let mut flipped_odd = false;
    for (index, byte) in part.iter_mut().enumerate() {
        let draw = noise.next();
        if index != anchor && draw.is_multiple_of(NOISE_ONE_IN) {
            *byte ^= bit(draw >> 32);
            flipped_odd = !flipped_odd;
        }
    }

    // One or two flipped bits in the anchor make the total odd or even.
    let first = anchor_draw % 8;
    let mut mask = bit(first);
    if flipped_odd == odd {
        // Moving on by 1 to 7 places always lands on a different bit.
        mask |= bit(first + 1 + (anchor_draw >> 32) % 7);
    }
    if let Some(byte) = part.get_mut(anchor) {
        *byte ^= mask;
    }
}

/// A byte with one bit set, chosen by the low three bits of `choice`.
fn bit(choice: u64) -> u8 {
    1 << (choice % 8)
}

/// The SplitMix64 generator by Steele, Lea and Flood, with the constants from
/// Sebastiano Vigna's public-domain version.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
}

/// SplitMix64's output step: spreads every input bit across the whole result.
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorded(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 7 + i / 256) as u8).collect()
    }

    fn read(len: usize, rereads: u32) -> Vec<u8> {
        let mut field = recorded(len);
        vary_weak_field(&mut field, rereads);
        field
    }

    /// Positions where two reads differ.
    fn changes(a: &[u8], b: &[u8]) -> Vec<usize> {
        (0..a.len()).filter(|&i| a[i] != b[i]).collect()
    }

    fn assert_differs_in_both_parts(a: &[u8], b: &[u8], rereads: u32) {
        let changed = changes(a, b);
        let first = *changed.first().expect("no byte changed");
        let last = *changed.last().expect("no byte changed");
        let len = a.len();
        assert!(first < HEAD_LEN, "head same: len {len}, re-read {rereads}");
        assert!(last >= HEAD_LEN, "tail same: len {len}, re-read {rereads}");
    }

    #[test]
    fn splitmix64_matches_its_published_output() {
        let mut noise = SplitMix64(0);
        assert_eq!(noise.next(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(noise.next(), 0x6E78_9E6A_A1B9_65F4);
    }

    #[test]
    fn first_read_is_as_recorded() {
        for len in [0, 1, 128, 512, 6144] {
            assert_eq!(read(len, 0), recorded(len));
        }
    }

    #[test]
    fn same_arguments_give_the_same_bytes() {
        for rereads in [1, 2, 77, u32::MAX] {
            assert_eq!(read(512, rereads), read(512, rereads));
        }
    }

    #[test]
    fn every_reread_differs_from_the_recording_and_the_read_before() {
        let lengths = (128..=640).step_by(37).chain([128, 129, 512, 1024, 6144]);
        for len in lengths {
            let original = recorded(len);
            for range in [1..=1000, (1 << 31) - 50..=(1 << 31) + 50] {
                check_run(&original, range);
            }
            check_run(&original, u32::MAX - 100..=u32::MAX);
        }
    }

    fn check_run(original: &[u8], range: std::ops::RangeInclusive<u32>) {
        let mut previous = read(original.len(), range.start() - 1);
        for rereads in range {
            let current = read(original.len(), rereads);
            assert_differs_in_both_parts(original, &current, rereads);
            assert_differs_in_both_parts(&previous, &current, rereads);
            previous = current;
        }
    }

    #[test]
    fn short_fields_are_safe_and_still_vary() {
        for len in 0..128 {
            for rereads in (1..=200).chain([u32::MAX - 1, u32::MAX]) {
                let current = read(len, rereads);
                assert_eq!(current.len(), len);
                if len > 0 {
                    assert_ne!(current, recorded(len));
                    assert_ne!(current, read(len, rereads - 1));
                }
            }
        }
    }

    #[test]
    fn only_a_small_minority_of_bytes_change() {
        for (len, low, high) in [(128, 40, 55), (512, 30, 40), (6144, 29, 34)] {
            let original = recorded(len);
            let mut total = 0;
            for rereads in 1..=1000 {
                let changed = changes(&original, &read(len, rereads)).len();
                assert!(changed * 5 < len, "{changed} of {len} changed");
                total += changed;
            }
            let per_thousand = total / len;
            println!("{len} bytes: {per_thousand} per 1000 changed");
            assert!((low..=high).contains(&per_thousand), "{per_thousand}");
        }
    }

    #[test]
    fn changes_reach_every_byte_and_every_bit() {
        let original = recorded(512);
        let mut flipped = vec![0u8; 512];
        for rereads in 1..=4000 {
            let current = read(512, rereads);
            for (seen, (a, b)) in flipped.iter_mut().zip(original.iter().zip(&current)) {
                *seen |= a ^ b;
            }
        }
        assert!(flipped.iter().all(|&seen| seen == 0xFF));
    }

    #[test]
    fn no_spacing_between_changes_is_favoured() {
        let original = recorded(6144);
        let mut gaps = vec![0usize; 6144];
        for rereads in 1..=200 {
            for pair in changes(&original, &read(6144, rereads)).windows(2) {
                gaps[pair[1] - pair[0]] += 1;
            }
        }
        // Independent one-in-32 changes put 1/32 of the gaps at the commonest
        // spacing. A fixed spacing would put far more there.
        let total: usize = gaps.iter().sum();
        let commonest = gaps.iter().max().expect("gaps is not empty");
        assert!(commonest * 25 < total, "{commonest} of {total}");
    }
}
