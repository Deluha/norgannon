//! Pairs things off so that as many as possible find a partner. Taking the first free partner is
//! not enough: a vague report could then take the only line that a clear one fits.

use std::collections::VecDeque;

/// `fits[left]` lists the right ones that each left one may take, and `room[right]` how many left
/// ones each right one has room for. Returns the partner of each left one. A left one that comes
/// earlier never goes without because of a later one.
pub fn pair_off(fits: &[Vec<usize>], room: &[usize]) -> Vec<Option<usize>> {
    let mut partner = vec![None; fits.len()];
    let mut guests: Vec<Vec<usize>> = vec![vec![]; room.len()];
    for start in 0..fits.len() {
        // Ask everyone it fits. Where there is no room, ask whether a guest could move on.
        let mut asked_by = vec![None; room.len()];
        let mut waiting = VecDeque::from([start]);
        let mut free = None;
        'search: while let Some(left) = waiting.pop_front() {
            for &right in &fits[left] {
                if asked_by[right].is_some() {
                    continue;
                }
                asked_by[right] = Some(left);
                if guests[right].len() < room[right] {
                    free = Some(right);
                    break 'search;
                }
                waiting.extend(&guests[right]);
            }
        }
        // Everyone on the way moves one place on.
        while let Some(right) = free {
            let left = asked_by[right].expect("only those that were asked are on the way");
            free = partner[left].replace(right);
            guests[right].push(left);
            if let Some(old) = free {
                guests[old].retain(|&guest| guest != left);
            }
        }
    }
    partner
}

#[cfg(test)]
mod tests {
    use super::pair_off;

    #[test]
    fn a_guest_moves_on_when_another_needs_the_room() {
        assert_eq!(pair_off(&[vec![0, 1], vec![0]], &[1, 1]), [Some(1), Some(0)]);
        assert_eq!(pair_off(&[vec![0], vec![0], vec![0]], &[2]), [Some(0), Some(0), None]);
        assert_eq!(pair_off(&[vec![], vec![0]], &[1]), [None, Some(0)]);
    }

    /// Compared with trying every way, on all small cases of a fixed shape.
    #[test]
    fn nothing_pairs_off_more() {
        fn most(fits: &[Vec<usize>], room: &mut [usize]) -> usize {
            let Some((first, rest)) = fits.split_first() else { return 0 };
            let mut best = most(rest, room);
            for &right in first {
                if room[right] > 0 {
                    room[right] -= 1;
                    best = best.max(1 + most(rest, room));
                    room[right] += 1;
                }
            }
            best
        }
        for bits in 0..1u32 << 12 {
            let row = |left: usize| (0..3).filter(|r| bits >> (3 * left + r) & 1 == 1).collect();
            let fits: Vec<Vec<usize>> = (0..4).map(row).collect();
            let mut room = [1, 2, 1];
            let found = pair_off(&fits, &room);
            assert!(found.iter().zip(&fits).all(|(x, fits)| x.is_none_or(|x| fits.contains(&x))));
            for (right, &room) in room.iter().enumerate() {
                assert!(found.iter().filter(|&&x| x == Some(right)).count() <= room);
            }
            assert_eq!(found.iter().flatten().count(), most(&fits, &mut room), "{fits:?}");
        }
    }
}
