use crate::curve::smooth;
use crate::loft::{fan, loft, loft_ring};
use crate::sweep::{along, tangents};
use crate::{positive, GeometryError, TriangleMesh};
use std::f64::consts::TAU;

const RADIAL: u32 = 48;
const HOLE_RADIAL: u32 = 24;
/// 거름망 구멍 사이에 남길 흙. 구멍 지름에 대한 비율.
const WEB: f64 = 0.7;

type P = [f64; 2];
type V = [f64; 3];

/// XY 평면의 경로를 따라 굵기가 변하는 속 빈 관. 경로의 첫 점이 몸통에 붙는 쪽이다.
#[derive(Debug, Clone, PartialEq)]
pub struct Spout {
    path: Vec<P>,
    outer: Vec<Vec<V>>,
    inner: Vec<Vec<V>>,
    /// 몸통 안쪽을 향하는 방향
    inward: P,
    /// 뿌리 안쪽 반지름
    bore: f64,
}

/// `base`와 `tip`은 각각 뿌리와 끝의 바깥지름.
pub fn spout(control: &[P], base: f64, tip: f64, wall: f64) -> Result<Spout, GeometryError> {
    positive(wall, "두께")?;
    if base.min(tip) <= 2.0 * wall {
        return Err(GeometryError::InvalidProfile(
            "물대가 막힙니다. 지름을 벽 두께의 두 배보다 크게 해 주세요",
        ));
    }
    if control.windows(2).any(|w| w[0] == w[1]) {
        return Err(GeometryError::InvalidProfile("경로에 연속으로 겹친 점"));
    }
    let path = smooth(control);
    let mut lengths = vec![0.0];
    for w in path.windows(2) {
        lengths.push(lengths[lengths.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
    }
    let total = lengths[lengths.len() - 1];
    let radius = |i: usize| (base + (tip - base) * lengths[i] / total) / 2.0;
    let outer = along(&path, |i| [radius(i); 2], RADIAL)?;
    let inner = along(&path, |i| [radius(i) - wall; 2], RADIAL)?;
    let [x, y] = tangents(&path)?[0];
    Ok(Spout {
        outer,
        inner,
        path,
        inward: [-x, -y],
        bore: base / 2.0 - wall,
    })
}

fn shifted(ring: &[V], by: P) -> Vec<V> {
    ring.iter()
        .map(|p| [p[0] + by[0], p[1] + by[1], p[2]])
        .collect()
}

impl Spout {
    pub fn mesh(&self) -> TriangleMesh {
        let mut rings = self.outer.clone();
        rings.extend(self.inner.iter().rev().cloned());
        loft_ring(&rings)
    }

    pub fn root_diameter(&self) -> f64 {
        2.0 * self.bore
    }

    /// 속을 비우기 전의 겉모양. 뿌리를 몸통 쪽으로 `reach`만큼 늘려 벽과의 틈을 메운다.
    pub fn solid(&self, reach: f64) -> TriangleMesh {
        let mut rings = vec![shifted(&self.outer[0], self.inward.map(|v| v * reach))];
        rings.extend(self.outer.iter().cloned());
        loft(&rings, &fan(RADIAL))
    }

    /// 물길. 뿌리에서 몸통 안쪽으로 `reach`만큼 더 나간다.
    pub fn channel(&self, reach: f64) -> TriangleMesh {
        let last = self.path.len() - 1;
        let [a, b] = [self.path[last - 1], self.path[last]];
        let forward = [b[0] - a[0], b[1] - a[1]].map(|v| v / (b[0] - a[0]).hypot(b[1] - a[1]));
        let mut rings = vec![shifted(&self.inner[0], self.inward.map(|v| v * reach))];
        rings.extend(self.inner.iter().cloned());
        rings.push(shifted(&self.inner[last], forward));
        loft(&rings, &fan(RADIAL))
    }

    /// 뿌리 둘레의 점들과 몸통 안쪽을 향하는 방향. 벽을 얼마나 뚫어야 하는지 잴 때 쓴다.
    pub fn root(&self) -> (Vec<V>, V) {
        let mut points = self.outer[0].clone();
        points.push([self.path[0][0], self.path[0][1], 0.0]);
        (points, [self.inward[0], self.inward[1], 0.0])
    }

    /// 몸통 벽에 낼 거름망 구멍들. 뿌리를 기준으로 안쪽 `back`부터 바깥쪽 `front`까지 뚫는다.
    pub fn strainer(
        &self,
        hole: f64,
        back: f64,
        front: f64,
    ) -> Result<TriangleMesh, GeometryError> {
        positive(hole, "거름망 구멍 지름")?;
        let pitch = hole * (1.0 + WEB);
        let limit = self.bore - hole / 2.0;
        if limit < pitch {
            return Err(GeometryError::InvalidProfile(
                "거름망 구멍이 물대에 비해 큽니다. 구멍을 줄이거나 뿌리 지름을 늘려 주세요",
            ));
        }
        let [ix, iy] = self.inward;
        let root = self.path[0];
        let at = |along: f64, up: f64, side: f64| {
            [
                root[0] + ix * along - iy * up,
                root[1] + iy * along + ix * up,
                side,
            ]
        };
        let mut all = TriangleMesh::default();
        let rows = (limit / pitch).ceil() as i32 + 1;
        for row in -rows..=rows {
            for column in -rows..=rows {
                // 벌집 모양으로 놓으면 같은 넓이에 구멍이 가장 많이 들어간다.
                let up = pitch * 0.75_f64.sqrt() * f64::from(row);
                let side = pitch * (f64::from(column) + 0.5 * f64::from(row.rem_euclid(2)));
                if up.hypot(side) > limit {
                    continue;
                }
                let rings = [-front, back].map(|along| {
                    (0..HOLE_RADIAL)
                        .map(|j| {
                            let (s, c) = (TAU * f64::from(j) / f64::from(HOLE_RADIAL)).sin_cos();
                            at(along, up + hole / 2.0 * c, side + hole / 2.0 * s)
                        })
                        .collect::<Vec<_>>()
                });
                let rod = loft(&rings, &fan(HOLE_RADIAL));
                debug_assert!(rod.volume() > 0.0);
                all.append(&rod);
            }
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teapot_spout() -> Spout {
        let path = [[0.0, 0.0], [25.0, 12.0], [38.0, 40.0], [52.0, 55.0]];
        spout(&path, 30.0, 14.0, 3.0).unwrap()
    }

    #[test]
    fn spouts_are_open_tubes() {
        let s = teapot_spout();
        let tube = s.mesh();
        assert_eq!(tube.validate(), Ok(()));
        assert_eq!(s.solid(5.0).validate(), Ok(()));
        assert_eq!(s.channel(5.0).validate(), Ok(()));
        // 양 끝이 열린 관은 꼭짓점 − 모서리 + 면 = 0이다.
        let (v, f) = (tube.positions.len(), tube.indices.len());
        assert_eq!(v + f, f * 3 / 2);
    }

    #[test]
    fn strainer_holes_are_separate_and_inside_the_channel() {
        let holes = teapot_spout().strainer(3.0, 6.0, 6.0).unwrap();
        assert_eq!(holes.validate(), Ok(()));
        let count = holes.shells().len();
        assert!(count >= 15, "{count}");
        assert!(holes.shell_volumes().iter().all(|&v| v > 0.0));
        assert!(teapot_spout().strainer(20.0, 6.0, 6.0).is_err());
    }

    #[test]
    fn blocked_spouts_are_refused() {
        assert!(spout(&[[0.0, 0.0], [40.0, 30.0]], 20.0, 6.0, 3.0).is_err());
        assert!(spout(&[[0.0, 0.0], [0.0, 0.0]], 20.0, 12.0, 3.0).is_err());
        assert!(spout(&[[0.0, 0.0]], 20.0, 12.0, 3.0).is_err());
    }
}
