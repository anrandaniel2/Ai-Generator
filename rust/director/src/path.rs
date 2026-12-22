//! Walking routes around a set's furniture: A* on a one-stud grid, then the
//! corners it doesn't need are pulled out.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A box on the floor: `[min x, min z, max x, max z]`.
pub type Block = [f32; 4];

/// Half a character's width, plus a little.
const CLEAR: f32 = 1.1;

fn blocked(blocks: &[Block], x: f32, z: f32) -> bool {
    blocks.iter().any(|b| x > b[0] - CLEAR && x < b[2] + CLEAR && z > b[1] - CLEAR && z < b[3] + CLEAR)
}

pub fn clear_line(blocks: &[Block], a: [f32; 2], b: [f32; 2]) -> bool {
    let d = (b[0] - a[0]).hypot(b[1] - a[1]);
    let n = (d / 0.25).ceil().max(1.0) as usize;
    (0..=n).all(|i| {
        let t = i as f32 / n as f32;
        !blocked(blocks, a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
    })
}

#[derive(PartialEq)]
struct Node(f32, (i32, i32));
impl Eq for Node {}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then_with(|| o.1.cmp(&self.1))
    }
}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// The points to walk through from `from` to `to`, both included. Ends may be
/// inside furniture (a seat): the route leaves and enters at the nearest free
/// floor. `bounds` is the walkable area.
pub fn route(blocks: &[Block], bounds: Block, from: [f32; 2], to: [f32; 2]) -> Vec<[f32; 2]> {
    if clear_line(blocks, from, to) {
        return vec![from, to];
    }
    let cell = |p: [f32; 2]| (p[0].round() as i32, p[1].round() as i32);
    let free = |c: (i32, i32)| {
        let (x, z) = (c.0 as f32, c.1 as f32);
        x >= bounds[0] && x <= bounds[2] && z >= bounds[1] && z <= bounds[3] && !blocked(blocks, x, z)
    };
    let nearest = |p: [f32; 2]| {
        let c = cell(p);
        (0i32..=12).find_map(|r| {
            let mut best: Option<(f32, (i32, i32))> = None;
            for x in -r..=r {
                for z in -r..=r {
                    let n = (c.0 + x, c.1 + z);
                    if x.abs().max(z.abs()) == r && free(n) {
                        let d = (n.0 as f32 - p[0]).hypot(n.1 as f32 - p[1]);
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, n));
                        }
                    }
                }
            }
            best.map(|b| b.1)
        })
    };
    let (Some(start), Some(goal)) = (nearest(from), nearest(to)) else { return vec![from, to] };

    let h = |c: (i32, i32)| ((c.0 - goal.0) as f32).hypot((c.1 - goal.1) as f32);
    let mut cost = std::collections::HashMap::from([(start, 0.0f32)]);
    let mut prev = std::collections::HashMap::new();
    let mut open = BinaryHeap::from([Node(h(start), start)]);
    let mut found = false;
    while let Some(Node(_, c)) = open.pop() {
        if c == goal {
            found = true;
            break;
        }
        let g = cost[&c];
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let n = (c.0 + dx, c.1 + dz);
            if !free(n) || !free((c.0 + dx, c.1)) || !free((c.0, c.1 + dz)) {
                continue;
            }
            let ng = g + (dx as f32).hypot(dz as f32);
            if cost.get(&n).is_none_or(|o| ng < *o) {
                cost.insert(n, ng);
                prev.insert(n, c);
                open.push(Node(ng + h(n), n));
            }
        }
    }
    if !found {
        return vec![from, to];
    }
    let mut cells = vec![goal];
    while let Some(p) = prev.get(cells.last().unwrap()) {
        cells.push(*p);
    }
    let mut pts = vec![from];
    pts.extend(cells.into_iter().rev().map(|c| [c.0 as f32, c.1 as f32]));
    pts.push(to);

    let mut out = vec![pts[0]];
    let mut i = 0;
    while i + 1 < pts.len() {
        let j = (i + 1..pts.len()).rev().find(|j| *j == i + 1 || clear_line(blocks, pts[i], pts[*j])).unwrap();
        out.push(pts[j]);
        i = j;
    }
    out.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.05);
    out
}

pub fn length(pts: &[[f32; 2]]) -> f32 {
    pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_around_a_desk() {
        let desk = [-3.0, -1.0, 3.0, 1.0];
        let r = route(&[desk], [-20.0, -20.0, 20.0, 20.0], [0.0, -8.0], [0.0, 8.0]);
        assert!(r.len() >= 3, "{r:?}");
        assert!(r.windows(2).all(|w| clear_line(&[desk], w[0], w[1])), "{r:?}");
        assert_eq!((r[0], *r.last().unwrap()), ([0.0, -8.0], [0.0, 8.0]));
        assert_eq!(route(&[], [-9.0; 4], [0.0, 0.0], [5.0, 0.0]).len(), 2);
    }

    #[test]
    fn a_seat_inside_furniture_is_still_reachable() {
        let chair = [4.0, 4.0, 6.0, 6.0];
        let r = route(&[chair], [-20.0, -20.0, 20.0, 20.0], [-5.0, 5.0], [5.0, 5.0]);
        assert_eq!(*r.last().unwrap(), [5.0, 5.0]);
    }
}
