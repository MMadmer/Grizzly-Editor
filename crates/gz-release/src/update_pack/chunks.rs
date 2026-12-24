//! Cuts a file into chunks where its own content says so, so an edit moves only the boundaries
//! beside it. The game cuts the files it has with the same numbers: the two sides find each
//! other only when they cut at the same places. Change none of them.

const SHORTEST: usize = 8 * 1024;
const AVERAGE: u64 = 32 * 1024;
pub(super) const LONGEST: usize = 128 * 1024;

const GEAR: [u64; 256] = gear();

const fn gear() -> [u64; 256] {
    let mut table = [0u64; 256];
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut i = 0;
    while i < table.len() {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        table[i] = state ^ (state >> 31);
        i += 1;
    }
    table
}

/// How long the chunk at the start of `rest` is.
fn boundary(rest: &[u8]) -> usize {
    if rest.len() <= SHORTEST {
        return rest.len();
    }
    let limit = rest.len().min(LONGEST);
    let mut hash = 0u64;
    for (i, &byte) in rest.iter().enumerate().take(limit).skip(SHORTEST) {
        hash = (hash << 1).wrapping_add(GEAR[usize::from(byte)]);
        if hash & (AVERAGE - 1) == 0 {
            return i + 1;
        }
    }
    limit
}

/// The chunks of a file, in order.
pub(super) fn cut(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = data;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let (chunk, tail) = rest.split_at(boundary(rest));
        rest = tail;
        Some(chunk)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lengths are the ones the game's own tool (`GrizzlyDelta --chunk-map`) cuts of the same bytes.
    #[test]
    fn cuts_where_the_game_cuts() {
        assert_eq!((GEAR[0], GEAR[255]), (0x2cea_ee21_e693_6043, 0x131e_537b_57b2_13e3));
        let data = super::super::tests::noise(7, 1 << 20);
        let lengths: Vec<usize> = cut(&data).map(<[u8]>::len).collect();
        assert_eq!(lengths[..8], [32937, 29517, 39899, 131_072, 45974, 10946, 14417, 15188]);
        assert_eq!((lengths.len(), lengths.iter().sum::<usize>()), (29, 1 << 20));
        assert_eq!(cut(&data[..100]).count(), 1);
        assert_eq!(cut(&[]).count(), 0);
    }
}
