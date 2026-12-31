//! 세로로 잘라 본 기물.

use crate::mesh::TriangleMesh;
use crate::texture::{half_section_at, slice, ASIDE};

type P = [f64; 2];

/// 세로축을 지나 +X에서 `angle`만큼 돌린 평면으로 자른 단면. 점은 `[축에서 잰 거리, 높이]`다.
pub fn cut_through(mesh: &TriangleMesh, angle: f64) -> Vec<Vec<P>> {
    let (s, c) = (angle + ASIDE).sin_cos();
    slice(mesh, [-s, 0.0, c], 0.0)
        .into_iter()
        .map(|ring| {
            ring.into_iter()
                .map(|p| [p[0] * c + p[2] * s, p[1]])
                .collect()
        })
        .collect()
}

/// 한 높이에서 잰 벽.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallSpot {
    pub thickness: f64,
    pub inside: P,
    pub outside: P,
}

/// `angle` 쪽 벽을 높이 `y`에서 안쪽 면에 직각으로 잰 두께. 속이 찬 곳이면 `None`.
pub fn wall_of(body: &TriangleMesh, angle: f64, y: f64) -> Option<WallSpot> {
    let half = half_section_at(body, angle)?;
    let top = half.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let rim = half.iter().position(|p| p[1] > top - 1e-6)?;
    let inside = half[rim..]
        .windows(2)
        .find(|w| w[0][1] >= y && w[1][1] < y)
        .map(|w| {
            let t = (w[0][1] - y) / (w[0][1] - w[1][1]);
            [w[0][0] + t * (w[1][0] - w[0][0]), y]
        })?;
    half[..=rim]
        .windows(2)
        .map(|w| {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let long = d[0] * d[0] + d[1] * d[1];
            let along = (inside[0] - w[0][0]) * d[0] + (inside[1] - w[0][1]) * d[1];
            let t = if long > 0.0 {
                (along / long).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let outside = [w[0][0] + t * d[0], w[0][1] + t * d[1]];
            WallSpot {
                thickness: (inside[0] - outside[0]).hypot(inside[1] - outside[1]),
                inside,
                outside,
            }
        })
        .min_by(|a, b| a.thickness.total_cmp(&b.thickness))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block, cup};

    #[test]
    fn a_cup_is_cut_into_one_ring_with_its_true_wall() {
        let mesh = cup(40.0, 90.0, 4.0, 128).unwrap();
        let rings = cut_through(&mesh, 0.7);
        assert_eq!(rings.len(), 1);
        let wide = rings[0].iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        assert!((wide - 40.0).abs() < 0.05, "{wide}");
        let wall = wall_of(&mesh, 0.7, 50.0).unwrap();
        assert!((wall.thickness - 4.0).abs() < 0.02, "{wall:?}");
        assert_eq!(wall_of(&mesh, 0.7, 2.0), None, "바닥 속에는 안쪽 면이 없다");
    }

    #[test]
    fn a_solid_block_has_no_wall() {
        let mesh = block(60.0, 40.0, 20.0).unwrap();
        assert_eq!(cut_through(&mesh, 0.0).len(), 1);
        assert_eq!(wall_of(&mesh, 0.0, 10.0), None);
    }
}
