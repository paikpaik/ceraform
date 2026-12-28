//! 기물의 안쪽을 실제 표면에서 알아낸다. 만든 방법을 모르는 조각 메시에도 쓸 수 있다.

use crate::bvh::Bvh;
use crate::mesh::{cross, sub};
use crate::TriangleMesh;
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f64::consts::TAU;

type V = [f64; 3];

/// 세로 기둥 하나에서 흙이 없는 구간.
struct Gap {
    lo: f64,
    hi: f64,
    /// 이 구간에 부은 물이 밖으로 넘치기 시작하는 높이.
    level: f64,
}

/// 가득 채운 물.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Water {
    /// mm³
    pub volume: f64,
    /// 가장 깊은 곳의 수면 높이. 여기서부터 넘친다.
    pub level: f64,
}

/// 똑바로 세워 가득 채웠을 때 담기는 물.
///
/// 위에서 본 격자마다 흙이 없는 구간을 정확히 구하고, 밖에서부터 가장 낮은 길을 찾아 들어온다.
/// 그래서 입구가 고르지 않거나 벽에 구멍이나 물대가 있으면 그 높이까지만 센다.
pub fn water(mesh: &TriangleMesh) -> Water {
    let Some((lo, hi)) = mesh.bounds() else {
        return Water::default();
    };
    let widest = (hi[0] - lo[0]).max(hi[2] - lo[2]);
    let cell = (widest / 320.0).max(0.25);
    // 둘레에 빈 칸을 한 줄 둔다.
    let origin = [lo[0] - 1.5 * cell, lo[2] - 1.5 * cell];
    let count = |axis: usize| ((hi[axis] - lo[axis]) / cell).ceil() as usize + 4;
    let (nx, nz) = (count(0), count(2));
    let columns = gaps(mesh, origin, cell, nx, nz);
    // 기둥마다 구간의 시작 번호
    let mut start = Vec::with_capacity(columns.len() + 1);
    let mut all = Vec::new();
    for column in columns {
        start.push(all.len());
        all.extend(column);
    }
    start.push(all.len());

    let mut queue = BinaryHeap::new();
    for column in 0..nx * nz {
        let (x, z) = (column % nx, column / nx);
        if x == 0 || z == 0 || x == nx - 1 || z == nz - 1 {
            for (i, gap) in all[start[column]..start[column + 1]].iter_mut().enumerate() {
                gap.level = f64::NEG_INFINITY;
                queue.push(Step(gap.level, column, start[column] + i));
            }
        }
    }
    while let Some(Step(level, column, gap)) = queue.pop() {
        if level > all[gap].level {
            continue;
        }
        let (x, z) = (column % nx, column / nx);
        let neighbours = [
            (x > 0).then(|| column - 1),
            (x + 1 < nx).then(|| column + 1),
            (z > 0).then(|| column - nx),
            (z + 1 < nz).then(|| column + nx),
        ];
        for next_column in neighbours.into_iter().flatten() {
            for next in start[next_column]..start[next_column + 1] {
                let sill = all[gap].lo.max(all[next].lo);
                if sill >= all[gap].hi.min(all[next].hi) {
                    continue;
                }
                let reached = level.max(sill);
                if reached < all[next].level {
                    all[next].level = reached;
                    queue.push(Step(reached, next_column, next));
                }
            }
        }
    }
    let mut water = Water::default();
    let mut deepest = 0.0;
    let filled = all
        .iter()
        // 밖에서 닿지 못한 구간은 갇힌 빈 공간이라 물을 부을 수 없다.
        .filter(|gap| gap.level.is_finite() && gap.lo.is_finite())
        .map(|gap| (gap.level, gap.level.min(gap.hi) - gap.lo));
    for (level, depth) in filled {
        water.volume += depth * cell * cell;
        if depth > deepest {
            (deepest, water.level) = (depth, level);
        }
    }
    water
}

/// 낮은 높이부터 꺼내는 순서.
struct Step(f64, usize, usize);

impl Ord for Step {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0)
    }
}
impl PartialOrd for Step {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Step {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Step {}

fn gaps(mesh: &TriangleMesh, origin: [f64; 2], cell: f64, nx: usize, nz: usize) -> Vec<Vec<Gap>> {
    // 기둥마다 표면을 지나는 높이와, 위로 갈 때 흙으로 들어가면 +1, 나오면 -1
    let mut hits: Vec<Vec<(f64, i32)>> = vec![Vec::new(); nx * nz];
    for t in &mesh.indices {
        let p = t.map(|i| mesh.positions[i as usize]);
        let up = cross(sub(p[1], p[0]), sub(p[2], p[0]))[1];
        if up == 0.0 {
            continue;
        }
        let range = |axis: usize, from: f64, limit: usize| {
            let (a, b) = p
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                    (a.min(v[axis]), b.max(v[axis]))
                });
            let first = ((a - from) / cell).floor().max(0.0) as usize;
            first..=(((b - from) / cell).ceil() as usize).min(limit - 1)
        };
        for z in range(2, origin[1], nz) {
            for x in range(0, origin[0], nx) {
                let at = [origin[0] + x as f64 * cell, origin[1] + z as f64 * cell];
                let inside = (0..3).all(|k| {
                    let side = edge_side(p[k], p[(k + 1) % 3], at);
                    side == (up > 0.0)
                });
                if inside {
                    let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
                    let y = p[0][1] - (n[0] * (at[0] - p[0][0]) + n[2] * (at[1] - p[0][2])) / n[1];
                    hits[z * nx + x].push((y, if up > 0.0 { -1 } else { 1 }));
                }
            }
        }
    }
    hits.into_iter()
        .map(|mut column| {
            column.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut open, mut from, mut out) = (0, f64::NEG_INFINITY, Vec::new());
            let mut push = |lo: f64, hi: f64| {
                if lo < hi {
                    let level = f64::INFINITY;
                    out.push(Gap { lo, hi, level });
                }
            };
            for (y, turn) in column {
                let before = open;
                open += turn;
                if before <= 0 && open > 0 {
                    push(from, y);
                } else if before > 0 && open <= 0 {
                    from = y;
                }
            }
            push(from, f64::INFINITY);
            out
        })
        .collect()
}

/// 위에서 봤을 때 점이 `a→b`의 어느 쪽에 있는지. 두 삼각형이 공유하는 변에서는 항상 반대 답이
/// 나와서 변 위의 점도 정확히 한 삼각형에만 속한다.
fn edge_side(a: V, b: V, at: [f64; 2]) -> bool {
    let key = |v: V| (v[0], v[2]);
    let flipped = key(a) > key(b);
    let (a, b) = if flipped { (b, a) } else { (a, b) };
    let side = (b[2] - a[2]) * (at[0] - a[0]) - (b[0] - a[0]) * (at[1] - a[2]);
    (side >= 0.0) != flipped
}

/// `vessel`의 벽에 둘러싸인 곳에 있는 조각인지. 벽에 난 구멍 몇 개는 상관없다.
pub fn enclosed(vessel: &TriangleMesh, pieces: &[TriangleMesh]) -> Vec<bool> {
    const POINTS: usize = 48;
    const RAYS: usize = 24;
    let tree = Bvh::new(&vessel.positions, &vessel.indices);
    pieces
        .iter()
        .map(|piece| {
            let step = piece.positions.len().div_ceil(POINTS).max(1);
            let (mut blocked, mut total) = (0, 0);
            for p in piece.positions.iter().step_by(step) {
                for ray in 0..RAYS {
                    // 격자에 나란한 면을 스치지 않게 살짝 돌린다.
                    let a = TAU * (ray as f64 + 0.37) / RAYS as f64;
                    let direction = [a.cos(), 0.0, a.sin()];
                    let hit = tree.first_hit(&vessel.positions, &vessel.indices, *p, direction);
                    blocked += usize::from(hit.is_some());
                    total += 1;
                }
            }
            // 바깥에 붙은 조각은 기껏해야 절반 남짓만 막힌다.
            blocked * 4 > total * 3
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{boolean, cup, cylinder, open_box, tube, BooleanOp};
    use std::f64::consts::PI;

    #[test]
    fn water_fills_to_the_lowest_opening() {
        let vessel = cup(40.0, 90.0, 4.0, 256).unwrap();
        let full = PI * 36.0 * 36.0 * 86.0;
        assert!((water(&vessel).volume / full - 1.0).abs() < 0.003);

        // 높이 50mm 벽에 지름 10mm 구멍을 뚫으면 구멍 아래쪽(45mm)까지만 찬다.
        let mut drill = tube(&[[20.0, 50.0], [60.0, 50.0]], 5.0, 64).unwrap();
        let side = boolean(&vessel, &drill, BooleanOp::Difference, false).unwrap();
        let ratio = water(&side).volume / (PI * 36.0 * 36.0 * 41.0);
        assert!((ratio - 1.0).abs() < 0.005, "{ratio}");
        assert!((water(&side).level - 45.0).abs() < 0.1);

        drill = cylinder(3.0, 20.0, 32, 1).unwrap();
        drill.positions.iter_mut().for_each(|p| p[1] -= 5.0);
        let drained = boolean(&vessel, &drill, BooleanOp::Difference, false).unwrap();
        assert!(water(&drained).volume < 1.0);
    }

    #[test]
    fn water_is_exact_for_boxes_and_zero_for_solids() {
        let vessel = open_box(120.0, 80.0, 60.0, 5.0).unwrap();
        let ratio = water(&vessel).volume / (110.0 * 70.0 * 55.0);
        assert!((ratio - 1.0).abs() < 0.01, "{ratio}");
        assert_eq!(
            water(&cylinder(30.0, 20.0, 64, 1).unwrap()),
            Water::default()
        );
    }
}
