use crate::curve::smooth;
use crate::polygon::is_simple;
use crate::{positive, revolve, GeometryError, Master, TriangleMesh};
use std::f64::consts::{PI, TAU};

/// 이웃한 코일 중심의 최대 간격. 코일 지름에 대한 비율이며, 나머지가 눌려 붙는 부분이다.
const MAX_PITCH: f64 = 0.8;
const MAX_COILS: usize = 100;
/// 단면의 원호를 나누는 각도. 원을 24각형으로 볼 때 넓이 오차는 약 1%다.
const ARC_STEP: f64 = PI / 12.0;

type P = [f64; 2];

/// 판 바닥 위에 고리 모양 코일을 쌓은 기물.
#[derive(Debug, Clone, PartialEq)]
pub struct CoilVessel {
    /// 바닥의 축에서 시작해 바깥쪽을 지나 안쪽 바닥의 축에서 끝나는 `[반지름, 높이]` 단면.
    profile: Vec<P>,
    /// 아래에서부터 각 코일 중심선의 반지름.
    pub radii: Vec<f64>,
    coil: f64,
    base: f64,
}

/// 코일이 지나는 벽의 중심선 `path`(`[반지름, 높이]`, 아래에서 위로)를 따라 기물을 만든다.
///
/// 코일을 이어 붙인 단면을 한 번에 회전하므로 결과는 처음부터 하나의 솔리드다.
/// `smoothed`이면 코일 사이의 골에 맞춰 벽을 매끈하게 다듬는다.
pub fn coil_vessel(
    path: &[P],
    coil: f64,
    base: f64,
    smoothed: bool,
) -> Result<CoilVessel, GeometryError> {
    positive(coil, "코일 지름")?;
    positive(base, "바닥 두께")?;
    if path.len() < 2 {
        return Err(GeometryError::InvalidProfile(
            "중심선 점이 2개 이상 필요합니다",
        ));
    }
    if path.iter().flatten().any(|v| !v.is_finite()) {
        return Err(GeometryError::InvalidProfile("유한하지 않은 좌표"));
    }
    if path.windows(2).any(|w| w[0] == w[1]) {
        return Err(GeometryError::InvalidProfile("중심선에 연속으로 겹친 점"));
    }
    let r = coil / 2.0;
    let centers = coil_centers(&smooth(path), coil)?;
    if centers.windows(2).any(|w| w[1][1] <= w[0][1]) {
        return Err(GeometryError::InvalidProfile(
            "코일은 아래에서 위로 쌓아야 합니다",
        ));
    }

    // 이웃한 두 코일이 만나는 바깥쪽, 안쪽 골
    let joints: Vec<(P, P)> = centers
        .windows(2)
        .map(|w| {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let s = dx.hypot(dy);
            let half = (r * r - s * s / 4.0).sqrt();
            let (nx, ny) = (dy / s * half, -dx / s * half);
            let middle = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
            (
                [middle[0] + nx, middle[1] + ny],
                [middle[0] - nx, middle[1] - ny],
            )
        })
        .collect();
    let first = centers[0];
    if base >= joints[0].1[1] {
        return Err(GeometryError::InvalidDimension("바닥 두께"));
    }

    let mut profile = vec![[0.0, 0.0]];
    let last = centers.len() - 1;
    if smoothed {
        let half = (joints[0].0[0] - joints[0].1[0]) / 2.0;
        profile.push([first[0] + half, 0.0]);
        profile.extend(joints.iter().map(|j| j.0));
        arc(&mut profile, centers[last], r, joints[last - 1].1)?;
        profile.extend(joints[..last - 1].iter().rev().map(|j| j.1));
        profile.push([first[0] - half, base]);
    } else {
        profile.push([first[0], 0.0]);
        for (center, joint) in centers.iter().zip(&joints) {
            arc(&mut profile, *center, r, joint.0)?;
        }
        for (center, joint) in centers[1..].iter().zip(&joints).rev() {
            arc(&mut profile, *center, r, joint.1)?;
        }
        let floor = first[0] - (r * r - (base - r).powi(2)).sqrt();
        arc(&mut profile, first, r, [floor, base])?;
    }
    profile.push([0.0, base]);

    if profile[1..profile.len() - 1].iter().any(|p| p[0] <= 0.0) {
        return Err(GeometryError::InvalidProfile(
            "코일이 가운데에서 서로 겹칩니다. 반지름을 늘려 주세요",
        ));
    }
    if !is_simple(&profile) {
        return Err(GeometryError::InvalidProfile(
            "중심선이 코일 지름에 비해 급하게 휩니다",
        ));
    }
    Ok(CoilVessel {
        profile,
        radii: centers.iter().map(|c| c[0]).collect(),
        coil,
        base,
    })
}

/// 중심선을 같은 간격으로 나눈 코일 중심. 첫 코일이 y=0에 닿도록 높이를 맞춘다.
fn coil_centers(line: &[P], coil: f64) -> Result<Vec<P>, GeometryError> {
    let mut lengths = vec![0.0];
    for w in line.windows(2) {
        let step = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        lengths.push(lengths[lengths.len() - 1] + step);
    }
    let total = lengths[lengths.len() - 1];
    let gaps = (total / (MAX_PITCH * coil) - 1e-9).ceil().max(1.0);
    if gaps >= MAX_COILS as f64 {
        return Err(GeometryError::InvalidProfile(
            "코일이 100줄을 넘습니다. 코일 지름을 늘려 주세요",
        ));
    }
    let lift = coil / 2.0 - line[0][1];
    Ok((0..=gaps as usize)
        .map(|i| {
            let at = total * i as f64 / gaps;
            let k = lengths
                .partition_point(|&l| l < at)
                .clamp(1, line.len() - 1);
            let t = ((at - lengths[k - 1]) / (lengths[k] - lengths[k - 1])).clamp(0.0, 1.0);
            [0, 1].map(|c| line[k - 1][c] + t * (line[k][c] - line[k - 1][c]))
        })
        .map(|[x, y]| [x, y + lift])
        .collect())
}

/// 마지막 점에서 `end`까지 원을 따라 반시계 방향으로 점을 잇는다.
fn arc(profile: &mut Vec<P>, center: P, r: f64, end: P) -> Result<(), GeometryError> {
    let start = profile[profile.len() - 1];
    let angle = |p: P| (p[1] - center[1]).atan2(p[0] - center[0]);
    let from = angle(start);
    let sweep = (angle(end) - from).rem_euclid(TAU);
    // 맨 위 코일도 이웃과 닿는 부분을 빼면 약 286도다. 한 바퀴에 가까우면 골의 순서가 뒤집힌 것이다.
    if sweep > 1.8 * PI {
        return Err(GeometryError::InvalidProfile(
            "중심선이 코일 지름에 비해 급하게 휩니다",
        ));
    }
    let steps = (sweep / ARC_STEP).ceil().max(1.0);
    profile.extend((1..steps as usize).map(|i| {
        let a = from + sweep * i as f64 / steps;
        [center[0] + r * a.cos(), center[1] + r * a.sin()]
    }));
    profile.push(end);
    Ok(())
}

impl CoilVessel {
    /// 몰드로 뜰 겉모양. 맨 위 코일의 둥근 윗부분은 곧게 세운다.
    pub fn master(&self) -> Master {
        let height = self.inner()[0][1];
        let top = self.profile.len() - 1 - self.inner().len();
        let outer = &self.profile[1..=top];
        let near = |p: &P| p[1] >= height - self.coil / 2.0 - 1e-6;
        let last = (0..outer.len())
            .filter(|&i| near(&outer[i]))
            .max_by(|&a, &b| outer[a][0].total_cmp(&outer[b][0]))
            .unwrap_or(outer.len() - 1);
        Master {
            contour: outer[..=last].to_vec(),
            height,
            recess: None,
        }
    }

    pub fn mesh(&self, radial: u32) -> Result<TriangleMesh, GeometryError> {
        revolve(&self.profile, radial)
    }

    /// 눌러 붙이고 다듬기 전의 코일과 바닥판 부피(mm³). 완성된 벽보다 크다.
    pub fn raw_clay_volume(&self) -> f64 {
        let section = PI * self.coil * self.coil / 4.0;
        let coils: f64 = self.radii.iter().map(|r| TAU * r * section).sum();
        coils + PI * self.radii[0].powi(2) * self.base
    }

    /// 가장 높은 곳에서 안쪽 바닥까지 내려오는 단면. 축 위의 마지막 점은 뺀다.
    fn inner(&self) -> &[P] {
        let inner = &self.profile[..self.profile.len() - 1];
        let top = (0..inner.len())
            .max_by(|&a, &b| inner[a][1].total_cmp(&inner[b][1]))
            .expect("단면은 비어 있지 않다");
        &inner[top..]
    }

    /// 가장 높은 곳까지 채운 안쪽 공간. 벽과 닿는 면은 기물의 안쪽 면과 정확히 같다.
    pub fn cavity(&self, radial: u32) -> Result<TriangleMesh, GeometryError> {
        let mut profile = vec![[0.0, self.base]];
        profile.extend(self.inner().iter().rev());
        profile.push([0.0, self.inner()[0][1]]);
        revolve(&profile, radial)
    }

    /// 가장 높은 곳까지 채웠을 때의 안쪽 부피(mm³).
    pub fn capacity(&self) -> f64 {
        self.inner()
            .windows(2)
            .map(|w| {
                let (a, b) = (w[0][0], w[1][0]);
                PI / 3.0 * (w[0][1] - w[1][1]) * (a * a + a * b + b * b)
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VASE: [P; 4] = [[38.0, 0.0], [50.0, 35.0], [46.0, 75.0], [32.0, 100.0]];

    #[test]
    fn vessels_are_closed_single_solids() {
        for smoothed in [false, true] {
            let vessel = coil_vessel(&VASE, 9.0, 7.0, smoothed).unwrap();
            let mesh = vessel.mesh(128).unwrap();
            assert_eq!(mesh.validate(), Ok(()));
            let (lo, hi) = mesh.bounds().unwrap();
            assert!(lo[1].abs() < 1e-9);
            // 중심선 높이 100mm에 위아래 코일 반지름이 더해진다.
            assert!((hi[1] - 109.0).abs() < 0.2);
        }
    }

    #[test]
    fn straight_wall_has_expected_coils_and_volumes() {
        // 간격 8mm로 11줄
        let vessel = coil_vessel(&[[40.0, 0.0], [40.0, 80.0]], 10.0, 8.0, false).unwrap();
        assert_eq!(vessel.radii.len(), 11);
        assert!(vessel.radii.iter().all(|r| (r - 40.0).abs() < 1e-9));

        // 이웃과 겹치는 부분을 뺀 원 11개의 단면적 × 2πr
        let lens = 2.0 * 25.0 * 0.8_f64.acos() - 4.0 * 2.0 * 3.0;
        let wall = (11.0 * PI * 25.0 - 10.0 * lens) * TAU * 40.0;
        // 첫 코일의 안쪽까지 채운 두께 8mm 바닥: π∫x(y)²dy
        let steps = 10_000;
        let floor: f64 = (0..steps)
            .map(|i| {
                let y = 8.0 * (i as f64 + 0.5) / steps as f64;
                let x = 40.0 - (25.0 - (y - 5.0).powi(2)).sqrt();
                PI * x * x * 8.0 / steps as f64
            })
            .sum();
        let volume = vessel.mesh(512).unwrap().volume();
        let error = volume / (wall + floor) - 1.0;
        assert!(error.abs() < 0.01, "{error}");

        // 눌러 붙기 전에는 원 11개가 온전하다.
        let raw = 11.0 * PI * 25.0 * TAU * 40.0 + PI * 1600.0 * 8.0;
        assert!((vessel.raw_clay_volume() / raw - 1.0).abs() < 1e-9);

        // 안쪽 반지름은 35~37mm, 깊이는 82mm
        let capacity = vessel.capacity();
        assert!(capacity > PI * 35.0 * 35.0 * 82.0 && capacity < PI * 37.0 * 37.0 * 82.0);
    }

    #[test]
    fn smoothing_removes_only_the_bumps() {
        let volume = |smoothed| {
            let vessel = coil_vessel(&VASE, 9.0, 7.0, smoothed).unwrap();
            vessel.mesh(128).unwrap().volume()
        };
        let ratio = volume(true) / volume(false);
        assert!(ratio > 0.7 && ratio < 0.95, "{ratio}");
    }

    #[test]
    fn rejects_shapes_that_cannot_be_coiled() {
        let straight = [[40.0, 0.0], [40.0, 80.0]];
        assert!(coil_vessel(&straight, 0.0, 5.0, false).is_err());
        assert!(coil_vessel(&straight, 10.0, 12.0, false).is_err());
        assert!(coil_vessel(&straight, 0.5, 0.4, false).is_err());
        assert!(coil_vessel(&straight[..1], 10.0, 8.0, false).is_err());
        // 가운데로 모이거나 아래로 내려가는 벽
        assert!(coil_vessel(&[[40.0, 0.0], [2.0, 80.0]], 10.0, 8.0, false).is_err());
        assert!(coil_vessel(&[[40.0, 80.0], [40.0, 0.0]], 10.0, 8.0, false).is_err());
    }
}
