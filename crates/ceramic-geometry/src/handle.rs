//! 손잡이. 경로를 따라 단면이 가늘어지고, 기물에 닿는 자리는 벽을 따라 퍼진다.

use crate::boolean::self_intersects;
use crate::curve::smooth_by;
use crate::loft::loft_between;
use crate::polygon::{is_simple, signed_area, triangulate};
use crate::sweep::tangents;
use crate::{positive, GeometryError, Probe, TriangleMesh};
use std::f64::consts::{FRAC_PI_2, TAU};

type P = [f64; 2];
type V = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Oval,
    /// 모서리만 둥근 납작한 띠
    Strap,
    /// 바깥 면 가운데가 오목한 띠. 손으로 당겨 뽑은 손잡이의 모양이다.
    Groove,
    /// 손가락이 닿는 안쪽은 평평하고 바깥은 둥근 단면
    Half,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HandleSpec<'a> {
    /// XY 평면에서 지나는 점
    pub control: &'a [P],
    pub section: Section,
    /// 시작과 끝의 `[폭, 두께]`. 폭은 Z 방향, 두께는 경로에 수직인 방향이다.
    pub ends: [[f64; 2]; 2],
    /// 붙는 자리를 벽과 이어 둥글리는 반지름
    pub flare: f64,
}

#[derive(Debug, Clone)]
pub struct Handle {
    path: Vec<P>,
    /// 시작에서 각 점까지의 길이
    lengths: Vec<f64>,
    section: Vec<Point>,
    ends: [[f64; 2]; 2],
    flare: f64,
}

/// 단면의 점. 두께와 폭의 절반을 1로 본다.
#[derive(Debug, Clone, Copy)]
struct Point {
    out: f64,
    side: f64,
    /// 오목하게 파인 깊이. 붙는 자리에서는 메워진다.
    dent: f64,
}

/// 손잡이의 한쪽 끝과 기물이 만나는 곳.
#[derive(Clone, Copy)]
struct Root {
    flare: f64,
    /// 끝에서 벽의 겉면까지 경로를 따라 잰 길이
    surface: f64,
}

const OVAL_RADIAL: usize = 32;
const RADIAL: usize = 56;
const STEPS: usize = 12;
const FINE_STEPS: usize = 24;
/// 퍼지는 구간을 나누는 수의 범위. 작게 퍼지는데 촘촘하면 계산만 느려진다.
const FLARE_RINGS: P = [4.0, 14.0];
/// 벽과 만나는 가장자리가 종이처럼 얇아지지 않게 남기는 각도
const EDGE_ANGLE: f64 = 6.0;
const MAX_BLEND_RINGS: f64 = 24.0;
/// 퍼진 둘레와 입구나 모서리 사이에 남기는 벽
const RIM_MM: f64 = 0.5;
const EMBED_MM: f64 = 0.5;
/// 둘레가 벽과 정확히 겹치면 합치는 계산이 불안정하므로 이만큼 벽 속에 묻는다.
const SINK_MM: f64 = 0.02;

impl Section {
    fn points(self) -> Vec<Point> {
        let at = |i: usize, n: usize| {
            let (s, c) = (TAU * i as f64 / n as f64).sin_cos();
            // 모서리가 둥근 사각형에 가까운 곡선
            let square = (c.abs().powi(5) + s.abs().powi(5)).powf(0.2);
            let (out, side) = match self {
                Self::Oval => (c, s),
                Self::Strap | Self::Groove => (c / square, s / square),
                Self::Half if c >= 0.0 => (-0.4 + 1.4 * c, s),
                Self::Half => (-0.4 + 0.6 * c / square, s / square),
            };
            let near = (side / 0.75).abs();
            let dent = if self == Self::Groove && c > 0.0 && near < 1.0 {
                0.5 * (near * FRAC_PI_2).cos().powi(2)
            } else {
                0.0
            };
            Point { out, side, dent }
        };
        if self == Self::Oval {
            return (0..OVAL_RADIAL).map(|i| at(i, OVAL_RADIAL)).collect();
        }
        // 점이 모서리에 몰리지 않게 같은 간격으로 다시 고른다. 납작한 단면을 기준으로 잰다.
        const DENSE: usize = 2048;
        let dense: Vec<Point> = (0..=DENSE).map(|i| at(i, DENSE)).collect();
        let mut far = vec![0.0];
        for w in dense.windows(2) {
            let step = (w[1].out - w[0].out).hypot(2.0 * (w[1].side - w[0].side));
            far.push(far[far.len() - 1] + step);
        }
        let total = far[DENSE];
        (0..RADIAL)
            .map(|i| dense[far.partition_point(|&f| f < total * i as f64 / RADIAL as f64)])
            .collect()
    }
}

/// 퍼지는 구간의 고리마다 `[벽까지의 거리, 퍼진 폭]`. 마지막 고리는 벽에 닿는다.
fn fillet(flare: f64) -> impl Iterator<Item = P> {
    let last = (90.0 - EDGE_ANGLE).to_radians();
    let count = (flare * 3.0).round().clamp(FLARE_RINGS[0], FLARE_RINGS[1]);
    (0..=count as usize).map(move |i| {
        let angle = last * i as f64 / count;
        [
            flare * (last.sin() - angle.sin()) - SINK_MM,
            flare * (1.0 - angle.cos()),
        ]
    })
}

pub fn handle(spec: &HandleSpec) -> Result<Handle, GeometryError> {
    for [width, thickness] in spec.ends {
        positive(width, "단면 폭")?;
        positive(thickness, "단면 두께")?;
    }
    if !(spec.flare.is_finite() && spec.flare >= 0.0) {
        return Err(GeometryError::InvalidDimension("붙는 자리 퍼짐"));
    }
    if spec.control.windows(2).any(|w| w[0] == w[1]) {
        return Err(GeometryError::InvalidProfile("경로에 연속으로 겹친 점"));
    }
    let steps = if spec.flare > 0.0 { FINE_STEPS } else { STEPS };
    let path = smooth_by(spec.control, steps);
    tangents(&path)?;
    let mut lengths = vec![0.0];
    for w in path.windows(2) {
        lengths.push(lengths[lengths.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
    }
    let mut section = spec.section.points();
    // 경로를 아래에서 위로 그려도 바깥 면이 바깥을 보게 한다.
    if signed_area(&path) > 0.0 {
        section.reverse();
        section.iter_mut().for_each(|p| p.out = -p.out);
        section.iter_mut().for_each(|p| p.dent = -p.dent);
    }
    let handle = Handle {
        flare: spec.flare.min(lengths[lengths.len() - 1] / 4.0),
        path,
        lengths,
        section,
        ends: spec.ends,
    };
    // 퍼지기 전의 몸통이 스스로 겹치지 않아야 한다.
    let plain = Root {
        flare: 0.0,
        surface: 0.0,
    };
    if !handle.fits([plain; 2]) {
        return Err(GeometryError::InvalidProfile(
            "경로가 두께에 비해 급하게 꺾이거나 스스로 겹칩니다",
        ));
    }
    Ok(handle)
}

impl Handle {
    fn total(&self) -> f64 {
        self.lengths[self.lengths.len() - 1]
    }

    fn directions(&self) -> Vec<P> {
        tangents(&self.path).expect("만들 때 검사했다")
    }

    /// 경로를 따라 `s`만큼 간 곳의 점과 진행 방향. 양 끝을 넘으면 곧게 이어 간다.
    fn at(&self, s: f64, directions: &[P]) -> (P, P) {
        let last = self.path.len() - 1;
        let i = self.lengths.partition_point(|&l| l <= s).clamp(1, last) - 1;
        let t = (s - self.lengths[i]) / (self.lengths[i + 1] - self.lengths[i]);
        let mix = |a: P, b: P, t: f64| [0, 1].map(|k| a[k] + (b[k] - a[k]) * t);
        let d = mix(directions[i], directions[i + 1], t.clamp(0.0, 1.0));
        let l = d[0].hypot(d[1]);
        let d = d.map(|v| v / l);
        let over = s - s.clamp(0.0, self.total());
        let at = mix(self.path[i], self.path[i + 1], t.clamp(0.0, 1.0));
        ([0, 1].map(|k| at[k] + d[k] * over), d)
    }

    /// 단면의 점 하나를 놓을 자리. `grow`는 붙는 자리에서 퍼진 폭, `flare`는 그 한도다.
    fn place(&self, s: f64, frame: (P, P), p: Point, grow: f64, flare: f64) -> V {
        let t = (s / self.total()).clamp(0.0, 1.0);
        let [width, thickness] =
            [0, 1].map(|k| self.ends[0][k] + (self.ends[1][k] - self.ends[0][k]) * t);
        let (at, [tx, ty]) = frame;
        let filled = if flare > 0.0 { 1.0 - grow / flare } else { 1.0 };
        let a = p.out * (thickness / 2.0 + grow) - p.dent * thickness / 2.0 * filled;
        [
            at[0] - ty * a,
            at[1] + tx * a,
            p.side * (width / 2.0 + grow),
        ]
    }

    /// 단면의 점들을 경로를 따라 놓은 고리.
    ///
    /// `gap`은 어느 끝의 점에서 벽까지 잰 거리다. 기물이 없으면 벽을 경로에 수직인 평면으로 본다.
    fn rings(
        &self,
        points: &[Point],
        roots: [Root; 2],
        gap: Option<&dyn Fn(usize, V) -> Option<f64>>,
    ) -> Vec<Vec<V>> {
        let directions = self.directions();
        let total = self.total();
        let along = |end: usize, far: f64| if end == 0 { far } else { total - far };
        let put = |end: usize, far: f64, p: Point, grow: f64| {
            let s = along(end, far);
            self.place(s, self.at(s, &directions), p, grow, roots[end].flare)
        };
        // 벽에서 `target`만큼 떨어지는 자리까지 점마다 따로 옮겨 간다.
        let settle = |end: usize, p: Point, [target, grow]: P| {
            let flat = roots[end].surface + target;
            let mut far = flat;
            for _ in 0..8 {
                let Some(gap) = gap.and_then(|gap| gap(end, put(end, far, p, grow))) else {
                    return flat;
                };
                if (target - gap).abs() < 1e-4 {
                    return far;
                }
                far += target - gap;
                if far > 0.45 * total {
                    break;
                }
            }
            // 벽의 옆으로 벗어난 점은 맞는 자리가 없다.
            flat
        };
        // 입구나 모서리 너머로는 붙일 벽이 없으므로, 점마다 벽이 있는 데까지만 퍼지는 비율
        let reach = |end: usize, p: Point| {
            let Root { flare, surface } = roots[end];
            let Some(gap) = gap else { return 1.0 };
            let on_wall = |t: f64| gap(end, put(end, surface, p, t * flare + RIM_MM)).is_some();
            if on_wall(1.0) {
                return 1.0;
            }
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..10 {
                let t = (low + high) / 2.0;
                *(if on_wall(t) { &mut low } else { &mut high }) = t;
            }
            low
        };
        // 끝에서 가운데 쪽으로 늘어놓은 고리와, 단면이 그대로인 구간이 시작되는 자리
        let ends = [0, 1].map(|end| {
            let flare = roots[end].flare;
            if flare == 0.0 {
                return (Vec::new(), f64::NEG_INFINITY);
            }
            let reaches: Vec<f64> = points.iter().map(|&p| reach(end, p)).collect();
            // 고리마다 점의 [끝에서 잰 자리, 퍼진 폭]
            let ring = |[target, grow]: P| -> Vec<P> {
                let each = points.iter().zip(&reaches);
                each.map(|(&p, t)| [settle(end, p, [target, grow * t]), grow * t])
                    .collect()
            };
            let levels: Vec<Vec<P>> = fillet(flare).map(ring).collect();
            // 휜 벽에서는 퍼지기 시작하는 자리가 점마다 달라 고른 고리까지 차츰 맞춘다.
            let start = &levels[0];
            let (low, high) = start
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), f| (l.min(f[0]), h.max(f[0])));
            let base = high + flare / 4.0;
            let count = ((base - low) / (flare / 3.0)).ceil().min(MAX_BLEND_RINGS);
            let blend = (0..count as usize).map(|i| {
                let t = i as f64 / count;
                start
                    .iter()
                    .map(|f| [base + (f[0] - base) * t, 0.0])
                    .collect()
            });
            let mut rings: Vec<Vec<V>> = blend
                .chain(levels.iter().cloned())
                .map(|ring: Vec<P>| {
                    let each = points.iter().zip(ring);
                    each.map(|(&p, [far, grow])| put(end, far, p, grow))
                        .collect()
                })
                .collect();
            rings.reverse();
            (rings, base)
        });
        let [(first, from), (mut last, to)] = ends;
        let mut rings = first;
        for &s in &self.lengths {
            if s > from + 1e-3 && total - s > to + 1e-3 {
                rings.push(points.iter().map(|&p| put(0, s, p, 0.0)).collect());
            }
        }
        last.reverse();
        rings.extend(last);
        rings
    }

    /// 옆에서 본 윤곽이 겹치지 않으면 손잡이도 스스로 만나지 않는다.
    fn fits(&self, roots: [Root; 2]) -> bool {
        let edges = [1.0, -1.0].map(|out| Point {
            out,
            side: 0.0,
            dent: 0.0,
        });
        let rings = self.rings(&edges, roots, None);
        let line = |k: usize| rings.iter().map(move |ring| [ring[k][0], ring[k][1]]);
        is_simple(&line(0).chain(line(1).rev()).collect::<Vec<P>>())
    }

    /// 꺾인 자리에서 접히지 않을 만큼만 퍼지게 줄인다.
    fn settled(&self, mut roots: [Root; 2]) -> [Root; 2] {
        const SMALLEST_MM: f64 = 0.3;
        for end in 0..2 {
            let others = roots[1 - end].flare;
            roots[1 - end].flare = 0.0;
            while roots[end].flare > 0.0 && !self.fits(roots) {
                roots[end].flare *= 0.8;
                if roots[end].flare < SMALLEST_MM {
                    roots[end].flare = 0.0;
                }
            }
            roots[1 - end].flare = others;
        }
        roots
    }

    /// 아직 붙이지 않은 손잡이. 양 끝이 평평한 벽에 닿는다고 본다.
    pub fn mesh(&self) -> Result<TriangleMesh, GeometryError> {
        let root = Root {
            flare: self.flare,
            surface: 0.0,
        };
        let roots = self.settled([root; 2]);
        self.close(self.rings(&self.section, roots, None))
    }

    /// `body`에 붙인 손잡이. `place`는 손잡이의 점을 `body`가 놓인 자리로 옮긴다.
    ///
    /// 붙는 자리의 점마다 벽까지의 거리를 재므로 휘거나 기운 벽에서도 고르게 퍼진다.
    pub fn attached(
        &self,
        body: &Probe,
        place: impl Fn(V) -> V,
    ) -> Result<TriangleMesh, GeometryError> {
        let directions = self.directions();
        let origin = place([0.0; 3]);
        let inward = [directions[0].map(|v| -v), directions[directions.len() - 1]];
        let into = inward.map(|[x, y]| {
            let tip = place([x, y, 0.0]);
            [0, 1, 2].map(|k| tip[k] - origin[k])
        });
        let surfaces = [0, 1].map(|end| self.surface(end, body, &place));
        // 벽에 닿지 않는 끝은 퍼지지 않는다.
        let mut roots = self.settled(surfaces.map(|surface| Root {
            flare: surface.map_or(0.0, |_| self.flare),
            surface: surface.unwrap_or(0.0),
        }));
        let wide = self.ends.iter().map(|e| e[0].max(e[1])).fold(0.0, f64::max);
        let back = wide + 2.0 * self.flare;
        // 벽의 겉면까지 끝 방향으로 잰 거리. 입구 위로 지나가 건너편에 닿은 것은 뺀다.
        let gap = |end: usize, p: V| {
            let p = place(p);
            let from = [0, 1, 2].map(|k| p[k] - into[end][k] * back);
            let (far, normal) = body.first(from, into[end])?;
            let faces = (0..3).map(|k| normal[k] * into[end][k]).sum::<f64>() < 0.0;
            (faces && far < 2.0 * back).then_some(far - back)
        };
        // 휜 벽에서는 옆에서 본 윤곽이 멀쩡해도 퍼진 면끼리 만날 수 있어 실제 메시로 확인한다.
        const TRIES: usize = 8;
        for _ in 0..TRIES {
            let mesh = self.close(self.sunk(roots, surfaces, inward, &gap));
            if roots.iter().all(|r| r.flare == 0.0) {
                return mesh;
            }
            if let Ok(mesh) = mesh {
                if !self_intersects(&mesh)? {
                    return Ok(mesh);
                }
            }
            roots.iter_mut().for_each(|r| r.flare *= 0.7);
        }
        roots.iter_mut().for_each(|r| r.flare = 0.0);
        self.close(self.sunk(roots, surfaces, inward, &gap))
    }

    /// 벽에 닿은 둘레를 벽 속까지 곧게 이은 고리들.
    fn sunk(
        &self,
        roots: [Root; 2],
        surfaces: [Option<f64>; 2],
        inward: [P; 2],
        gap: &dyn Fn(usize, V) -> Option<f64>,
    ) -> Vec<Vec<V>> {
        let mut rings = self.rings(&self.section, roots, Some(gap));
        for end in 0..2 {
            if surfaces[end].is_none() {
                continue;
            }
            let ring = if end == 0 {
                &rings[0]
            } else {
                &rings[rings.len() - 1]
            };
            let [dx, dy] = inward[end];
            let depth = |p: V| p[0] * dx + p[1] * dy;
            // 벽이 오목하면 가운데가 둘레보다 깊으므로 안쪽도 함께 잰다.
            let n = ring.len() as f64;
            let middle = [0, 1, 2].map(|k| ring.iter().map(|p| p[k]).sum::<f64>() / n);
            let deepest = [1.0, 0.5, 0.0]
                .into_iter()
                .flat_map(|t| {
                    ring.iter()
                        .map(move |p| [0, 1, 2].map(|k| middle[k] + (p[k] - middle[k]) * t))
                })
                .filter_map(|p| Some(depth(p) + gap(end, p)?))
                .fold(f64::MIN, f64::max)
                + EMBED_MM;
            // 이미 벽 속에 있는 둘레는 그대로 둔다.
            if ring.iter().any(|&p| depth(p) >= deepest - 1e-6) {
                continue;
            }
            let sunk = |p: &V| {
                let by = deepest - depth(*p);
                [p[0] + dx * by, p[1] + dy * by, p[2]]
            };
            let ring: Vec<V> = ring.iter().map(sunk).collect();
            rings.insert(if end == 0 { 0 } else { rings.len() }, ring);
        }
        rings
    }

    /// 끝에서 경로를 따라가 벽의 겉면을 지나는 곳까지의 길이.
    fn surface(&self, end: usize, body: &Probe, place: &impl Fn(V) -> V) -> Option<f64> {
        let total = self.total();
        let order: Vec<usize> = if end == 0 {
            (0..self.path.len()).collect()
        } else {
            (0..self.path.len()).rev().collect()
        };
        let far = |i: usize| {
            if end == 0 {
                self.lengths[i]
            } else {
                total - self.lengths[i]
            }
        };
        let point = |i: usize| place([self.path[i][0], self.path[i][1], 0.0]);
        for w in order.windows(2).take_while(|w| far(w[1]) < total / 2.0) {
            let (inner, outer) = (point(w[0]), point(w[1]));
            let step = [0, 1, 2].map(|k| inner[k] - outer[k]);
            let l = step.iter().map(|v| v * v).sum::<f64>().sqrt();
            let u = step.map(|v| v / l);
            if let Some((hit, normal)) = body.first(outer, u) {
                let faces = (0..3).map(|k| normal[k] * u[k]).sum::<f64>() < 0.0;
                if faces && hit <= l + 1e-9 {
                    return Some(far(w[1]) - hit);
                }
            }
        }
        None
    }

    /// 고리를 잇고 양 끝을 막는다.
    fn close(&self, rings: Vec<Vec<V>>) -> Result<TriangleMesh, GeometryError> {
        let directions = self.directions();
        // 끝을 막는 면은 진행 방향에서 본 자리로 옮겨 나눈다.
        let cap = |ring: &[V], [tx, ty]: P| {
            let flat: Vec<P> = ring
                .iter()
                .map(|p| [-ty * p[0] + tx * p[1], p[2]])
                .collect();
            triangulate(&flat)
        };
        let first = cap(&rings[0], directions[0])?;
        let last = cap(&rings[rings.len() - 1], directions[directions.len() - 1])?;
        Ok(loft_between(&rings, [&first, &last]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{boolean, cup, open_box, BooleanOp};

    const EAR: [P; 4] = [[0., 25.], [28., 22.], [30., -10.], [0., -25.]];

    fn spec(section: Section, flare: f64) -> HandleSpec<'static> {
        HandleSpec {
            control: &EAR,
            section,
            ends: [[16.0, 8.0], [10.0, 5.0]],
            flare,
        }
    }

    #[test]
    fn every_section_is_closed_and_keeps_its_size() {
        for section in [
            Section::Oval,
            Section::Strap,
            Section::Groove,
            Section::Half,
        ] {
            for flare in [0.0, 6.0] {
                let mesh = handle(&spec(section, flare)).unwrap().mesh().unwrap();
                assert_eq!(mesh.validate(), Ok(()), "{section:?} {flare}");
            }
            let straight = HandleSpec {
                control: &[[0., 0.], [40., 0.]],
                ends: [[16.0, 8.0]; 2],
                ..spec(section, 0.0)
            };
            let mesh = handle(&straight).unwrap().mesh().unwrap();
            let (lo, hi) = mesh.bounds().unwrap();
            assert!((hi[2] - lo[2] - 16.0).abs() < 0.1, "{section:?}");
            assert!(
                (hi[1] - lo[1] - 8.0).abs() < 0.3,
                "{section:?} {lo:?} {hi:?}"
            );
        }
    }

    #[test]
    fn tapers_from_start_to_end() {
        let mesh = handle(&spec(Section::Oval, 0.0)).unwrap().mesh().unwrap();
        let half = |low: f64, high: f64| {
            let near = |p: &&V| p[1] > low && p[1] < high && p[0] < 3.0;
            mesh.positions
                .iter()
                .filter(near)
                .map(|p| p[2])
                .fold(0.0, f64::max)
        };
        assert!((half(15.0, 40.0) - 8.0).abs() < 0.2);
        assert!((half(-40.0, -15.0) - 5.0).abs() < 0.2);
    }

    #[test]
    fn groove_faces_outward_whichever_way_the_path_runs() {
        let mut reversed = EAR;
        reversed.reverse();
        for control in [&EAR, &reversed] {
            let spec = HandleSpec {
                control,
                ends: [[16.0, 8.0]; 2],
                ..spec(Section::Groove, 0.0)
            };
            let mesh = handle(&spec).unwrap().mesh().unwrap();
            // 가장 바깥은 가운데가 아니라 양옆의 두둑이다.
            let far = mesh
                .positions
                .iter()
                .max_by(|a, b| a[0].total_cmp(&b[0]))
                .unwrap();
            assert!(far[2].abs() > 3.0, "{far:?}");
        }
    }

    #[test]
    fn flare_follows_round_and_flat_walls() {
        let round = cup(40.0, 90.0, 4.0, 128).unwrap();
        let flat = open_box(80.0, 80.0, 90.0, 4.0).unwrap();
        for body in [&round, &flat] {
            let probe = Probe::new(body);
            let place = |p: V| [p[0] + 38.0, p[1] + 45.0, p[2]];
            let join = |flare: f64, section| {
                let grip = handle(&spec(section, flare)).unwrap();
                let mesh = grip.attached(&probe, place).unwrap();
                assert_eq!(mesh.validate(), Ok(()));
                let mut mesh = mesh;
                if flare > 0.0 && std::ptr::eq(body, &round) {
                    // 양 끝의 둘레가 벽의 겉면에 정확히 놓인다.
                    let on_wall = |p: &&V| (place(**p)[0].hypot(p[2]) - 40.0).abs() < 0.04;
                    let count = mesh.positions.iter().filter(on_wall).count();
                    assert!(count >= 2 * grip.section.len(), "{section:?} {count}");
                }
                mesh.positions.iter_mut().for_each(|p| *p = place(*p));
                let whole = boolean(body, &mesh, BooleanOp::Union, false).unwrap();
                assert_eq!(whole.shell_volumes().len(), 1);
                whole
            };
            for section in [
                Section::Oval,
                Section::Strap,
                Section::Groove,
                Section::Half,
            ] {
                let (plain, spread) = (join(0.0, section), join(5.0, section));
                let more = spread.volume() - plain.volume();
                assert!(more > 100.0 && more < 2500.0, "{section:?} {more}");
                // 벽 바로 바깥에서 붙는 자리가 넓어진다.
                let widest = |mesh: &TriangleMesh| {
                    let on_wall = |p: &&V| {
                        let r = if std::ptr::eq(body, &round) {
                            p[0].hypot(p[2])
                        } else {
                            p[0]
                        };
                        p[0] > 0.0 && r > 40.05 && r < 41.0 && p[1] > 60.0
                    };
                    mesh.positions
                        .iter()
                        .filter(on_wall)
                        .map(|p| p[2])
                        .fold(0.0, f64::max)
                };
                assert!(widest(&spread) > 9.5, "{section:?} {}", widest(&spread));
            }
        }
    }

    #[test]
    fn flare_stops_at_the_rim() {
        let body = cup(40.0, 90.0, 4.0, 128).unwrap();
        let probe = Probe::new(&body);
        // 위쪽 끝의 가운데가 입구에서 6 mm 아래에 있다.
        let place = |p: V| [p[0] + 38.0, p[1] + 59.0, p[2]];
        let grip = handle(&spec(Section::Strap, 9.0)).unwrap();
        let mesh = grip.attached(&probe, place).unwrap();
        let near = mesh
            .positions
            .iter()
            .map(|&p| place(p))
            .filter(|p| p[0] < 40.5);
        let top = near.map(|p| p[1]).fold(0.0, f64::max);
        assert!(top > 88.5 && top < 90.0, "{top}");
    }

    #[test]
    fn a_wide_strap_leaves_no_gap_on_a_small_cup() {
        let body = cup(25.0, 90.0, 3.0, 128).unwrap();
        let probe = Probe::new(&body);
        let place = |p: V| [p[0] + 24.5, p[1] + 45.0, p[2]];
        let wide = HandleSpec {
            ends: [[30.0, 6.0]; 2],
            ..spec(Section::Strap, 0.0)
        };
        let mesh = handle(&wide).unwrap().attached(&probe, place).unwrap();
        // 폭의 끝(z=15)에서 벽은 25 - 20 = 5 mm 안쪽에 있다.
        let deepest = mesh
            .positions
            .iter()
            .map(|p| p[0] + 24.5)
            .fold(f64::MAX, f64::min);
        assert!(deepest < 20.0, "{deepest}");
    }

    #[test]
    fn tight_paths_flare_only_as_far_as_they_can() {
        let tight = HandleSpec {
            control: &[[0., 9.], [14., 6.], [14., -6.], [0., -9.]],
            ends: [[10.0, 5.0]; 2],
            ..spec(Section::Oval, 30.0)
        };
        assert_eq!(handle(&tight).unwrap().mesh().unwrap().validate(), Ok(()));
        let folded = HandleSpec {
            control: &[[0., 2.], [6., 0.], [0., -2.]],
            ..spec(Section::Oval, 0.0)
        };
        assert!(handle(&folded).is_err());
        assert!(handle(&HandleSpec {
            control: &[],
            ..folded
        })
        .is_err());
    }
}
