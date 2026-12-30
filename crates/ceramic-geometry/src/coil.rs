use crate::curve::smooth;
use crate::loft::loft_between;
use crate::plan::P as Flat;
use crate::polygon::{is_simple, signed_area, triangulate};
use crate::{positive, revolve, GeometryError, Master, Plan, TriangleMesh};
use std::f64::consts::{PI, TAU};

/// 이웃한 코일 중심의 최대 간격. 두 코일 지름의 평균에 대한 비율이며, 나머지가 눌려 붙는 부분이다.
const MAX_PITCH: f64 = 0.8;
const MAX_COILS: usize = 100;
/// 단면의 원호를 나누는 각도. 원을 24각형으로 볼 때 넓이 오차는 약 1%다.
const ARC_STEP: f64 = PI / 12.0;

const TOO_NARROW: GeometryError = GeometryError::InvalidProfile(
    "바닥이 좁아 벽을 안으로 이만큼 들일 수 없습니다. 바닥을 넓히거나 모서리를 더 둥글려 주세요",
);

type P = [f64; 2];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoilSpec<'a> {
    /// 첫 줄이 지나는 바닥 둘레. 없으면 `path`의 반지름대로 둥글게 쌓는다.
    ///
    /// 있으면 `path`의 반지름은 첫 점에서 안팎으로 옮긴 거리로만 쓰인다.
    pub plan: Option<&'a Plan>,
    /// 코일이 지나는 벽의 중심선 `[반지름, 높이]`. 아래에서 위로 간다.
    pub path: &'a [P],
    pub coil: f64,
    /// 맨 윗줄의 지름. 사이의 줄은 고르게 바뀐다.
    pub tip: Option<f64>,
    /// 따로 정한 줄의 `(아래에서부터 0으로 센 번호, 지름)`. 없는 줄의 번호는 쓰지 않는다.
    pub rows: &'a [(usize, f64)],
    pub base: f64,
    pub smoothed: Smoothed,
}

/// 코일 사이의 골에 맞춰 매끈하게 다듬은 면
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Smoothed {
    pub outside: bool,
    pub inside: bool,
}

/// 쌓은 코일 한 줄.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoilRow {
    /// `path`와 같은 좌표의 중심
    pub center: P,
    pub diameter: f64,
    /// 한 바퀴 두르는 길이
    pub length: f64,
}

/// 판 바닥 위에 고리 모양 코일을 쌓은 기물.
#[derive(Debug, Clone, PartialEq)]
pub struct CoilVessel {
    /// 바닥의 축에서 시작해 바깥쪽을 지나 안쪽 바닥의 축에서 끝나는 `[반지름, 높이]` 단면.
    profile: Vec<P>,
    /// 아래에서부터 쌓은 줄
    pub rows: Vec<CoilRow>,
    plan: Option<Plan>,
    base: f64,
}

/// 코일을 이어 붙인 단면을 한 번에 두르므로 결과는 처음부터 하나의 솔리드다.
pub fn coil_vessel(spec: &CoilSpec) -> Result<CoilVessel, GeometryError> {
    let CoilSpec {
        plan,
        path,
        coil,
        tip,
        rows,
        base,
        smoothed,
    } = *spec;
    positive(coil, "코일 지름")?;
    positive(base, "바닥 두께")?;
    for size in tip.iter().chain(rows.iter().map(|(_, size)| size)) {
        positive(*size, "코일 지름")?;
    }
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
    let size = |i: usize, last: usize| {
        let own = rows
            .iter()
            .find(|(row, _)| *row == i)
            .map(|(_, size)| *size);
        own.unwrap_or(coil + (tip.unwrap_or(coil) - coil) * i as f64 / last as f64)
    };
    let (centers, radii) = stack(&smooth(path), size)?;
    if centers.windows(2).any(|w| w[1][1] <= w[0][1]) {
        return Err(GeometryError::InvalidProfile(
            "코일은 아래에서 위로 쌓아야 합니다",
        ));
    }

    // 이웃한 두 코일이 만나는 바깥쪽, 안쪽 골
    let joints: Vec<(P, P)> = centers
        .windows(2)
        .zip(radii.windows(2))
        .map(|(w, r)| {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let s = dx.hypot(dy);
            let along = (s * s + r[0] * r[0] - r[1] * r[1]) / (2.0 * s);
            let half = r[0] * r[0] - along * along;
            if half <= 0.0 {
                return Err(GeometryError::InvalidProfile(
                    "이웃한 코일의 굵기 차이가 너무 큽니다",
                ));
            }
            let half = half.sqrt();
            let (nx, ny) = (dy / s * half, -dx / s * half);
            let middle = [w[0][0] + dx / s * along, w[0][1] + dy / s * along];
            Ok((
                [middle[0] + nx, middle[1] + ny],
                [middle[0] - nx, middle[1] - ny],
            ))
        })
        .collect::<Result<_, _>>()?;
    let first = centers[0];
    if base >= joints[0].1[1] {
        return Err(GeometryError::InvalidDimension("바닥 두께"));
    }

    // 둘레를 따라 쌓으면 축은 단면을 닫는 데에만 쓴다.
    let axis = if plan.is_some() {
        let far = |(c, r): (&P, &f64)| c[0] - 2.0 * r;
        centers.iter().zip(&radii).map(far).fold(0.0, f64::min)
    } else {
        0.0
    };
    let mut profile = vec![[axis, 0.0]];
    let last = centers.len() - 1;
    let half = (joints[0].0[0] - joints[0].1[0]) / 2.0;
    if smoothed.outside {
        profile.push([first[0] + half, 0.0]);
        profile.extend(joints.iter().map(|j| j.0));
    } else {
        profile.push([first[0], 0.0]);
        for (i, joint) in joints.iter().enumerate() {
            arc(&mut profile, centers[i], radii[i], joint.0)?;
        }
    }
    // 맨 윗줄은 어느 쪽을 다듬어도 둥근 입술로 남는다.
    arc(&mut profile, centers[last], radii[last], joints[last - 1].1)?;
    if smoothed.inside {
        profile.extend(joints[..last - 1].iter().rev().map(|j| j.1));
        profile.push([first[0] - half, base]);
    } else {
        for i in (1..last).rev() {
            arc(&mut profile, centers[i], radii[i], joints[i - 1].1)?;
        }
        let r = radii[0];
        let floor = first[0] - (r * r - (base - r).powi(2)).sqrt();
        arc(&mut profile, first, r, [floor, base])?;
    }
    profile.push([axis, base]);

    if plan.is_none() && profile[1..profile.len() - 1].iter().any(|p| p[0] <= 0.0) {
        return Err(GeometryError::InvalidProfile(
            "코일이 가운데에서 서로 겹칩니다. 반지름을 늘려 주세요",
        ));
    }
    if !is_simple(&profile) {
        return Err(GeometryError::InvalidProfile(
            "중심선이 코일 지름에 비해 급하게 휘거나 줄마다 굵기 차이가 큽니다",
        ));
    }
    let thickest = radii.iter().copied().fold(0.0, f64::max);
    let mut vessel = CoilVessel {
        profile,
        rows: Vec::new(),
        plan: plan.map(|plan| bendable(plan, thickest)),
        base,
    };
    let lift = radii[0] - path[0][1];
    vessel.rows = centers
        .iter()
        .zip(&radii)
        .map(|(c, r)| {
            let length = match &vessel.plan {
                Some(_) => around(&vessel.ring(c[0] - first[0])?),
                None => TAU * c[0],
            };
            Ok(CoilRow {
                center: [c[0], c[1] - lift],
                diameter: 2.0 * r,
                length,
            })
        })
        .collect::<Result<_, GeometryError>>()?;
    Ok(vessel)
}

/// 코일은 제 굵기의 절반보다 급하게 꺾이지 않는다.
fn bendable(plan: &Plan, r: f64) -> Plan {
    let mut plan = plan.clone();
    match &mut plan {
        Plan::Polygon { corner, .. }
        | Plan::Rectangle { corner, .. }
        | Plan::Drawn { corner, .. } => *corner = corner.max(r),
        Plan::Ellipse { .. } => {}
    }
    plan
}

fn around(ring: &[Flat]) -> f64 {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum()
}

/// 중심선 위에 고르게 눌러 쌓은 코일의 중심과 반지름. 첫 코일이 y=0에 닿도록 높이를 맞춘다.
///
/// `size`는 `(번호, 맨 윗줄 번호)`에서 지름을 정한다.
fn stack(
    line: &[P],
    size: impl Fn(usize, usize) -> f64,
) -> Result<(Vec<P>, Vec<f64>), GeometryError> {
    let mut lengths = vec![0.0];
    for w in line.windows(2) {
        let step = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        lengths.push(lengths[lengths.len() - 1] + step);
    }
    let total = lengths[lengths.len() - 1];
    // 줄 수를 하나씩 늘려 중심선 끝까지 닿는 가장 적은 줄을 찾는다.
    let (radii, reach) = (1..MAX_COILS)
        .map(|last| {
            let radii: Vec<f64> = (0..=last).map(|i| size(i, last) / 2.0).collect();
            let mut reach = vec![0.0];
            for w in radii.windows(2) {
                reach.push(reach[reach.len() - 1] + MAX_PITCH * (w[0] + w[1]));
            }
            (radii, reach)
        })
        .find(|(_, reach)| reach[reach.len() - 1] >= total * (1.0 - 1e-9))
        .ok_or(GeometryError::InvalidProfile(
            "코일이 100줄을 넘습니다. 코일 지름을 늘려 주세요",
        ))?;
    let lift = radii[0] - line[0][1];
    let squeeze = total / reach[reach.len() - 1];
    let centers = reach
        .iter()
        .map(|far| {
            let at = far * squeeze;
            let k = lengths
                .partition_point(|&l| l < at)
                .clamp(1, line.len() - 1);
            let t = ((at - lengths[k - 1]) / (lengths[k] - lengths[k - 1])).clamp(0.0, 1.0);
            [0, 1].map(|c| line[k - 1][c] + t * (line[k][c] - line[k - 1][c]))
        })
        .map(|[x, y]| [x, y + lift])
        .collect();
    Ok((centers, radii))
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
            "중심선이 코일 지름에 비해 급하게 휘거나 줄마다 굵기 차이가 큽니다",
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
    /// 첫 줄이 지나는 둘레를 `d`만큼 바깥으로 옮긴 고리
    fn ring(&self, d: f64) -> Result<Vec<Flat>, GeometryError> {
        let plan = self.plan.as_ref().expect("둘레를 따라 쌓은 기물이다");
        plan.contour()?.ring(d).ok_or(TOO_NARROW)
    }

    /// 단면을 둘러 만든 솔리드. 첫 점과 끝 점은 축 위에 있다.
    fn swept(&self, profile: &[P], radial: u32) -> Result<TriangleMesh, GeometryError> {
        let Some(plan) = &self.plan else {
            return revolve(profile, radial);
        };
        let contour = plan.contour()?;
        let from = self.rows[0].center[0];
        let rings = profile[1..profile.len() - 1]
            .iter()
            .map(|&[x, y]| Ok((contour.ring(x - from).ok_or(TOO_NARROW)?, y)))
            .collect::<Result<Vec<_>, GeometryError>>()?;
        let cap = |i: usize| triangulate(&rings[i].0);
        let caps = [cap(0)?, cap(rings.len() - 1)?];
        let lifted: Vec<Vec<[f64; 3]>> = rings
            .iter()
            .map(|(ring, y)| ring.iter().map(|p| [p[0], *y, -p[1]]).collect())
            .collect();
        Ok(loft_between(&lifted, [&caps[0], &caps[1]]))
    }

    /// 몰드로 뜰 겉모양. 둥글게 쌓은 기물에만 쓴다. 맨 위 코일의 둥근 윗부분은 곧게 세운다.
    pub fn master(&self) -> Master {
        let height = self.inner()[0][1];
        let top = self.profile.len() - 1 - self.inner().len();
        let outer = &self.profile[1..=top];
        let near = |p: &P| p[1] >= height - self.rows[self.rows.len() - 1].diameter / 2.0 - 1e-6;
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
        self.swept(&self.profile, radial)
    }

    /// 눌러 붙이고 다듬기 전의 코일과 바닥판 부피(mm³). 완성된 벽보다 크다.
    pub fn raw_clay_volume(&self) -> Result<f64, GeometryError> {
        let coils: f64 = self
            .rows
            .iter()
            .map(|row| row.length * PI * row.diameter * row.diameter / 4.0)
            .sum();
        let floor = match &self.plan {
            Some(_) => signed_area(&self.ring(0.0)?).abs(),
            None => PI * self.rows[0].center[0].powi(2),
        };
        Ok(coils + floor * self.base)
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
        self.swept(&profile, radial)
    }

    /// 가장 높은 곳까지 채웠을 때의 안쪽 부피(mm³).
    pub fn capacity(&self) -> Result<f64, GeometryError> {
        if self.plan.is_some() {
            return Ok(self.cavity(0)?.volume());
        }
        Ok(self
            .inner()
            .windows(2)
            .map(|w| {
                let (a, b) = (w[0][0], w[1][0]);
                PI / 3.0 * (w[0][1] - w[1][1]) * (a * a + a * b + b * b)
            })
            .sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::self_intersects;

    const fn finish(outside: bool, inside: bool) -> Smoothed {
        Smoothed { outside, inside }
    }
    const BARE: Smoothed = finish(false, false);
    const BOTH: Smoothed = finish(true, true);
    const FINISHES: [Smoothed; 4] = [BARE, finish(true, false), finish(false, true), BOTH];

    const VASE: [P; 4] = [[38.0, 0.0], [50.0, 35.0], [46.0, 75.0], [32.0, 100.0]];

    fn round<'a>(path: &'a [P], coil: f64, base: f64, smoothed: Smoothed) -> CoilSpec<'a> {
        CoilSpec {
            plan: None,
            path,
            coil,
            tip: None,
            rows: &[],
            base,
            smoothed,
        }
    }

    fn build(
        path: &[P],
        coil: f64,
        base: f64,
        smoothed: Smoothed,
    ) -> Result<CoilVessel, GeometryError> {
        coil_vessel(&round(path, coil, base, smoothed))
    }

    #[test]
    fn a_round_outline_matches_the_turned_vessel() {
        let plan = Plan::Ellipse {
            width: 76.0,
            depth: 76.0,
        };
        for smoothed in FINISHES {
            let turned = build(&VASE, 9.0, 7.0, smoothed).unwrap();
            let laid = coil_vessel(&CoilSpec {
                plan: Some(&plan),
                ..round(&VASE, 9.0, 7.0, smoothed)
            })
            .unwrap();
            let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 1e-3, "{a} {b}");
            near(
                turned.mesh(128).unwrap().volume(),
                laid.mesh(128).unwrap().volume(),
            );
            near(
                turned.cavity(128).unwrap().volume(),
                laid.capacity().unwrap(),
            );
            near(
                turned.raw_clay_volume().unwrap(),
                laid.raw_clay_volume().unwrap(),
            );
        }
    }

    #[test]
    fn any_outline_and_thickness_makes_one_closed_solid() {
        let plans = [
            Plan::Ellipse {
                width: 140.0,
                depth: 80.0,
            },
            Plan::Rectangle {
                width: 140.0,
                depth: 90.0,
                corner: 0.0,
            },
            Plan::Polygon {
                sides: 5,
                diameter: 110.0,
                corner: 12.0,
            },
            Plan::Drawn {
                outline: vec![
                    [-70., -50.],
                    [60., -50.],
                    [70., 40.],
                    [10., 25.],
                    [-60., 55.],
                ],
                corner: 15.0,
            },
        ];
        let paths = [
            vec![[60.0, 0.0], [72.0, 30.0], [66.0, 70.0]],
            vec![[60.0, 0.0], [52.0, 60.0]],
        ];
        let accent = [(0, 13.0), (3, 14.0), (900, 4.0)];
        for plan in &plans {
            for path in &paths {
                for (tip, rows) in [(None, &[][..]), (Some(6.0), &[][..]), (None, &accent[..])] {
                    for smoothed in FINISHES {
                        let case = format!("{plan:?} {path:?} {tip:?} {rows:?} {smoothed:?}");
                        let spec = CoilSpec {
                            plan: Some(plan),
                            tip,
                            rows,
                            ..round(path, 9.0, 6.0, smoothed)
                        };
                        let vessel = coil_vessel(&spec).unwrap_or_else(|e| panic!("{case}: {e}"));
                        let mesh = vessel.mesh(0).unwrap_or_else(|e| panic!("{case}: {e}"));
                        assert_eq!(mesh.validate(), Ok(()), "{case}");
                        assert!(!self_intersects(&mesh).unwrap(), "{case}");
                        assert!(mesh.volume() > 0.0 && vessel.capacity().unwrap() > 0.0);
                        assert!(mesh.bounds().unwrap().0[1].abs() < 1e-9, "{case}");
                    }
                }
            }
        }
    }

    #[test]
    fn rows_taper_and_keep_their_own_thickness() {
        let spec = CoilSpec {
            tip: Some(6.0),
            rows: &[(2, 14.0)],
            ..round(&VASE, 10.0, 7.0, BARE)
        };
        let rows = coil_vessel(&spec).unwrap().rows;
        assert!((rows[0].diameter - 10.0).abs() < 1e-9);
        assert!((rows[2].diameter - 14.0).abs() < 1e-9);
        assert!((rows[rows.len() - 1].diameter - 6.0).abs() < 1e-9);
        assert!(rows[3].diameter > rows[4].diameter);
        // 이웃과 고르게 눌려 붙는다.
        let pressed: Vec<f64> = rows
            .windows(2)
            .map(|w| {
                let gap = (w[1].center[0] - w[0].center[0]).hypot(w[1].center[1] - w[0].center[1]);
                2.0 * gap / (w[0].diameter + w[1].diameter)
            })
            .collect();
        assert!(
            pressed.iter().all(|p| *p < 0.801 && *p > 0.7),
            "{pressed:?}"
        );
    }

    #[test]
    fn vessels_are_closed_single_solids() {
        for smoothed in FINISHES {
            let vessel = build(&VASE, 9.0, 7.0, smoothed).unwrap();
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
        let vessel = build(&[[40.0, 0.0], [40.0, 80.0]], 10.0, 8.0, BARE).unwrap();
        assert_eq!(vessel.rows.len(), 11);
        assert!(vessel
            .rows
            .iter()
            .all(|r| (r.center[0] - 40.0).abs() < 1e-9));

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
        assert!((vessel.raw_clay_volume().unwrap() / raw - 1.0).abs() < 1e-9);

        // 안쪽 반지름은 35~37mm, 깊이는 82mm
        let capacity = vessel.capacity().unwrap();
        assert!(capacity > PI * 35.0 * 35.0 * 82.0 && capacity < PI * 37.0 * 37.0 * 82.0);
    }

    #[test]
    fn smoothing_removes_only_the_bumps() {
        let volume = |smoothed| {
            let vessel = build(&VASE, 9.0, 7.0, smoothed).unwrap();
            vessel.mesh(128).unwrap().volume()
        };
        let ratio = volume(BOTH) / volume(BARE);
        assert!(ratio > 0.7 && ratio < 0.95, "{ratio}");
    }

    #[test]
    fn uneven_neighbours_and_narrow_floors_are_refused() {
        let straight = [[40.0, 0.0], [40.0, 80.0]];
        let hair = CoilSpec {
            rows: &[(4, 0.5)],
            ..round(&straight, 14.0, 6.0, BARE)
        };
        assert!(coil_vessel(&hair).is_err());
        let narrow = Plan::Ellipse {
            width: 200.0,
            depth: 40.0,
        };
        let inward = CoilSpec {
            plan: Some(&narrow),
            ..round(&[[100.0, 0.0], [70.0, 80.0]], 9.0, 6.0, BARE)
        };
        assert!(coil_vessel(&inward).is_err());
    }

    #[test]
    fn rejects_shapes_that_cannot_be_coiled() {
        let straight = [[40.0, 0.0], [40.0, 80.0]];
        assert!(build(&straight, 0.0, 5.0, BARE).is_err());
        assert!(build(&straight, 10.0, 12.0, BARE).is_err());
        assert!(build(&straight, 0.5, 0.4, BARE).is_err());
        assert!(build(&straight[..1], 10.0, 8.0, BARE).is_err());
        // 가운데로 모이거나 아래로 내려가는 벽
        assert!(build(&[[40.0, 0.0], [2.0, 80.0]], 10.0, 8.0, BARE).is_err());
        assert!(build(&[[40.0, 80.0], [40.0, 0.0]], 10.0, 8.0, BARE).is_err());
    }
}
