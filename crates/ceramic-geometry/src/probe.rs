//! 완성된 표면에 광선을 쏘아 벽과 입구를 잰다.

use crate::bvh::Bvh;
use crate::mesh::{cross, dot, sub};
use crate::TriangleMesh;
use std::f64::consts::TAU;

type V = [f64; 3];

pub struct Probe<'a> {
    mesh: &'a TriangleMesh,
    bvh: Bvh,
}

/// 위가 열린 기물의 입구.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mouth {
    pub center: [f64; 2],
    /// 가장 좁은 곳의 안쪽 크기. 둥근 입구에서는 둘 다 지름이다.
    pub size: [f64; 2],
    /// 입구 벽의 평균 두께
    pub wall: f64,
    /// 입구 벽 바깥까지의 평균 거리
    pub outer: f64,
    /// 가장 높은 곳
    pub top: f64,
}

const AROUND: usize = 64;

impl<'a> Probe<'a> {
    pub fn new(mesh: &'a TriangleMesh) -> Self {
        Self {
            bvh: Bvh::new(&mesh.positions, &mesh.indices),
            mesh,
        }
    }

    fn normal(&self, triangle: u32) -> V {
        let [a, b, c] =
            self.mesh.indices[triangle as usize].map(|v| self.mesh.positions[v as usize]);
        cross(sub(b, a), sub(c, a))
    }

    pub fn first(&self, origin: V, direction: V) -> Option<(f64, V)> {
        self.bvh
            .first_hit(&self.mesh.positions, &self.mesh.indices, origin, direction)
            .map(|(distance, t)| (distance, self.normal(t)))
    }

    /// 광선이 흙에서 처음 빠져나오는 거리. 흙 속에서 시작해도 된다.
    pub fn exit(&self, origin: V, direction: V, limit: f64) -> Option<f64> {
        let mut travelled = 0.0;
        while travelled < limit {
            let from = [0, 1, 2].map(|k| origin[k] + direction[k] * travelled);
            let (distance, normal) = self.first(from, direction)?;
            travelled += distance;
            if dot(normal, direction) > 0.0 {
                return (travelled <= limit).then_some(travelled);
            }
            travelled += 1e-6;
        }
        None
    }

    /// `at` 둘레 표면이 향하는 평균 방향. 코일 자국 같은 잔굴곡에 흔들리지 않는다.
    pub fn facing(&self, at: V, normal: V, radius: f64) -> V {
        let n = normal.map(|v| v / dot(normal, normal).sqrt());
        let helper = if n[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let side = cross(n, helper);
        let side = side.map(|v| v / dot(side, side).sqrt());
        let up = cross(n, side);
        let back = n.map(|v| -v);
        let mut sum = n;
        for ring in 1..=3 {
            for i in 0..12 {
                let (s, c) = (TAU * i as f64 / 12.0).sin_cos();
                let r = radius * ring as f64 / 3.0;
                let from = [0, 1, 2].map(|k| at[k] + n[k] * radius + r * (side[k] * c + up[k] * s));
                if let Some((distance, m)) = self.first(from, back) {
                    let m = m.map(|v| v / dot(m, m).sqrt());
                    // 입술을 넘어간 곳이나 옆으로 꺾인 면은 빼고 센다.
                    if distance < 2.0 * radius && dot(m, n) > 0.5 {
                        sum = [0, 1, 2].map(|k| sum[k] + m[k]);
                    }
                }
            }
        }
        sum.map(|v| v / dot(sum, sum).sqrt())
    }

    /// 세로축을 둘러싼 입구를 잰다. `depth`는 뚜껑 턱이 들어갈 깊이, `square`이면 네모난 입구로 본다.
    pub fn mouth(&self, depth: f64, square: bool) -> Option<Mouth> {
        let (lo, hi) = self.mesh.bounds()?;
        let height = hi[1] - lo[1];
        let ring = |c: [f64; 2], y: f64| -> Option<Vec<(V, f64, f64, V)>> {
            (0..AROUND)
                .map(|i| {
                    let (s, c0) = (TAU * (i as f64 + 0.5) / AROUND as f64).sin_cos();
                    let direction = [c0, 0.0, s];
                    let origin = [c[0], y, c[1]];
                    let (inner, normal) = self.first(origin, direction)?;
                    // 흙 속에서 시작했으면 입구가 아니다.
                    if dot(normal, direction) >= 0.0 {
                        return None;
                    }
                    let outer = self.exit(origin, direction, f64::INFINITY)?;
                    Some((direction, inner, outer, normal))
                })
                .collect()
        };
        // 사방이 벽으로 막히는 가장 높은 곳
        const STEPS: usize = 400;
        let step = height / STEPS as f64;
        let level = (1..STEPS)
            .map(|i| hi[1] - (i as f64 - 0.5) * step)
            .find(|&y| ring([0.0; 2], y).is_some())?;
        let mut center = [0.0; 2];
        for _ in 0..4 {
            let hits = ring(center, level)?;
            let span = |axis: usize| {
                let far = |sign: f64| {
                    hits.iter()
                        .map(|(d, inner, ..)| sign * d[axis] * inner)
                        .fold(0.0, f64::max)
                };
                (far(1.0) - far(-1.0)) / 2.0
            };
            center = [center[0] + span(0), center[1] + span(2)];
        }

        const LEVELS: usize = 8;
        // 입술이 둥글면 꼭대기는 얇으므로 조금 내려가며 잰다.
        const LIP_MM: f64 = 5.0;
        let mut wall: f64 = 0.0;
        let mut outer: f64 = 0.0;
        let mut reach: f64 = 0.0;
        let mut size = [f64::INFINITY; 2];
        for i in 0..=LEVELS {
            let Some(hits) = ring(center, level - LIP_MM * i as f64 / LEVELS as f64) else {
                break;
            };
            let mean =
                |of: fn(&(V, f64, f64, V)) -> f64| hits.iter().map(of).sum::<f64>() / AROUND as f64;
            wall = wall.max(mean(|h| h.2 - h.1));
            outer = outer.max(mean(|h| h.2));
            reach = hits.iter().fold(reach, |far, h| far.max(h.2));
        }
        for i in 0..=LEVELS {
            let y = level - depth * i as f64 / LEVELS as f64;
            let Some(hits) = ring(center, y) else {
                break; // 턱보다 얕은 기물
            };
            if square {
                let narrow = |axis: usize| {
                    hits.iter()
                        // 그 축을 마주 보는 면에 닿은 것만 쓴다.
                        .filter(|(.., n)| n[axis].abs() > 0.7 * dot(*n, *n).sqrt())
                        .map(|(d, inner, ..)| 2.0 * (d[axis] * inner).abs())
                        .fold(f64::INFINITY, f64::min)
                };
                size = [size[0].min(narrow(0)), size[1].min(narrow(2))];
            } else {
                let narrow = hits.iter().map(|h| 2.0 * h.1).fold(size[0], f64::min);
                size = [narrow; 2];
            }
        }
        // 손잡이나 물대가 입구보다 높아도 벽 안쪽만 본다.
        let top = self
            .mesh
            .positions
            .iter()
            .filter(|p| (p[0] - center[0]).hypot(p[2] - center[1]) <= reach + 1e-6)
            .map(|p| p[1])
            .fold(level, f64::max);
        (size[0].is_finite() && size[1].is_finite()).then_some(Mouth {
            center,
            size,
            wall,
            outer,
            top,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bowl, cup, cylinder, open_box};

    #[test]
    fn exit_walks_through_the_wall_once() {
        let vessel = cup(40.0, 90.0, 4.0, 256).unwrap();
        let probe = Probe::new(&vessel);
        let out = [1.0, 0.0, 0.0];
        for (x, distance) in [(-50.0, 14.0), (-38.0, 2.0), (0.0, 40.0)] {
            let d = probe.exit([x, 50.0, 0.1], out, 100.0).unwrap();
            assert!((d - distance).abs() < 0.02, "{x}: {d}");
        }
        assert_eq!(probe.exit([0.0, 50.0, 0.1], out, 20.0), None);
    }

    #[test]
    fn mouths_are_measured_from_the_surface() {
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.3, "{a} vs {b}");
        let mut round = cup(40.0, 90.0, 4.0, 256).unwrap();
        round.positions.iter_mut().for_each(|p| p[0] += 6.0);
        let m = Probe::new(&round).mouth(8.0, false).unwrap();
        near(m.center[0], 6.0);
        near(m.size[0], 72.0);
        near(m.wall, 4.0);
        near(m.top, 90.0);

        let square = open_box(120.0, 80.0, 60.0, 5.0).unwrap();
        let m = Probe::new(&square).mouth(8.0, true).unwrap();
        near(m.size[0], 110.0);
        near(m.size[1], 70.0);
        near(m.top, 60.0);

        let round = bowl(110.0, 60.0, 40.0, 6.0).unwrap().mesh(128).unwrap();
        let m = Probe::new(&round).mouth(8.0, false).unwrap();
        // 아래로 갈수록 좁아지므로 턱 끝이 닿는 곳에서 잰다.
        assert!(m.size[0] < 98.0 && m.size[0] > 92.0, "{}", m.size[0]);
        near(m.top, 60.0);

        let solid = cylinder(30.0, 20.0, 64, 1).unwrap();
        assert_eq!(Probe::new(&solid).mouth(8.0, false), None);
    }
}
