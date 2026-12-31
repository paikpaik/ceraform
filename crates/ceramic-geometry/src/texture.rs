//! 표면 문양. 몸통의 표면을 잘게 나누고 무늬의 높이만큼 밀어 넣거나 돋운다.

use crate::boolean::MAX_SCULPT_TRIANGLES;
use crate::bvh::Bvh;
use crate::mesh::{cross, dot, sub};
use crate::{areas, Area, GeometryError, Probe, TriangleMesh};
use std::collections::{HashMap, HashSet};
use std::f64::consts::{PI, TAU};
use std::num::NonZero;

type P = [f64; 2];
type V = [f64; 3];

/// 도장 그림 한 변의 칸 수
pub const STAMP_PIXELS: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motif<'a> {
    Dot,
    Ring,
    Square,
    Flower,
    Leaf,
    /// `STAMP_PIXELS`² 칸에 담은, 눌리는 정도
    Image(&'a [u8]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pattern<'a> {
    Stamp {
        motif: Motif<'a>,
        size: f64,
        columns: u32,
        rows: u32,
        /// 한 줄 걸러 반 칸씩 엇갈린다.
        stagger: bool,
        /// 도장을 돌린 각도(도)
        turn: f64,
        raised: bool,
    },
    Comb {
        /// 0이면 가로로 둘러 긋고 90이면 세로로 긋는다(도).
        angle: f64,
        spacing: f64,
        /// 물결의 높낮이와 길이. 높낮이가 0이면 곧다.
        wave: f64,
        wavelength: f64,
        /// 손으로 그은 듯한 흔들림. 0에서 1.
        loose: f64,
    },
    Cloth {
        angle: f64,
        /// 실 사이의 간격
        spacing: f64,
        loose: f64,
    },
    /// 손끝으로 눌러 나간 자국
    Fingers { size: f64, loose: f64, seed: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Texture<'a> {
    pub pattern: Pattern<'a>,
    pub depth: f64,
    /// 담는 쪽에 넣는다. 아니면 겉에 넣는다.
    pub inside: bool,
    /// 위에서 덮듯이 찍는다. 아니면 옆면을 따라 두른다.
    pub over: bool,
    /// 바닥이나 가운데 쪽에서 띄우는 거리. 덮을 때는 쓰지 않는다.
    pub low: f64,
    /// 입구나 가장자리에서 띄우는 거리
    pub high: f64,
}

/// 문양을 넣을 몸통의 종류.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Canvas {
    /// 세로축을 둘러싼 둥근 기물
    Round,
    /// 둥근 뚜껑. 판의 가장자리 위만 겉으로 본다.
    Lid,
    /// 판으로 만든 기물
    Slab {
        /// 벽이 벌어진 각도(도)
        lean: f64,
        /// `[바닥 두께, 벽 두께]`. 속이 찬 판이면 없다.
        hollow: Option<P>,
    },
}

/// 어디가 몸통인지. 메시는 모두 같은 자리에 놓여 있어야 한다.
#[derive(Debug, Clone, Copy)]
pub struct Ground<'a> {
    /// 문양을 넣을 표면. 손잡이와 구멍이 없는 몸통이다.
    pub body: &'a TriangleMesh,
    /// 무늬의 자리를 재는 반듯한 몸통. 조각하지 않았으면 `body`와 같다.
    pub shape: &'a TriangleMesh,
    /// 조각하기 전의 합친 형상과 그 몸통. 조각에 섞인 손잡이를 가려낼 때 쓴다.
    pub before: Option<(&'a TriangleMesh, &'a TriangleMesh)>,
}

impl<'a> Ground<'a> {
    pub fn plain(body: &'a TriangleMesh) -> Self {
        Self {
            body,
            shape: body,
            before: None,
        }
    }
}

/// 문양을 넣은 메시와, 삼각형마다 원래 메시의 어느 삼각형에서 왔는지.
#[derive(Debug, Clone)]
pub struct Textured {
    pub mesh: TriangleMesh,
    pub parents: Vec<u32>,
}

/// 무늬의 끝이 사그라드는 거리
const FADE_MM: f64 = 1.2;
/// 손잡이와 구멍 둘레에 매끈하게 남기는 거리
const JOINT_MM: f64 = 2.5;
/// 무늬가 없는 곳을 나누는 길이
const COARSE_MM: f64 = 4.0;
/// 벽 두께에서 눌러도 되는 비율. 양쪽에서 눌러도 가운데가 남는다.
const DEEPEST: f64 = 0.4;
const FINEST_MM: f64 = 0.3;
/// 격자의 대각선까지는 그대로 둔다.
const SLACK: f64 = 1.5;
/// 무늬를 또렷하게 하려고 더 나누는 것은 삼각형이 이만큼일 때까지만 한다.
const PLENTY: usize = 300_000;

pub(crate) fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit(v: V) -> V {
    let l = dot(v, v).sqrt();
    if l > 0.0 {
        v.map(|c| c / l)
    } else {
        v
    }
}

pub(crate) fn each<T: Send, F: Fn(usize) -> T + Sync>(count: usize, f: F) -> Vec<T> {
    let workers = std::thread::available_parallelism().map_or(1, NonZero::get);
    let share = count.div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let f = &f;
        let parts: Vec<_> = (0..count)
            .step_by(share)
            .map(|from| {
                scope.spawn(move || (from..count.min(from + share)).map(f).collect::<Vec<T>>())
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().expect("무늬 계산은 실패하지 않는다"))
            .collect()
    })
}

/// 0에서 1 사이로 부드럽게 변하는 잡음. 자리만 보고 정하므로 둘레에 이음매가 없다.
pub(crate) fn noise(p: V) -> f64 {
    let cell = p.map(f64::floor);
    let t = [0, 1, 2].map(|k| smooth(p[k] - cell[k]));
    let hash = |c: [i64; 3]| {
        let mut h = (c[0].wrapping_mul(0x9E37_79B9_7F4A_7C15_u64 as i64)
            ^ c[1].wrapping_mul(0xC2B2_AE3D_27D4_EB4F_u64 as i64)
            ^ c[2].wrapping_mul(0x1656_67B1_9E37_79F9)) as u64;
        h = (h ^ (h >> 31)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (h >> 40) as f64 / (1u64 << 24) as f64
    };
    (0..8)
        .map(|i| {
            let on = [i & 1, i >> 1 & 1, i >> 2 & 1];
            let weight: f64 = (0..3)
                .map(|k| if on[k] == 1 { t[k] } else { 1.0 - t[k] })
                .product();
            weight * hash([0, 1, 2].map(|k| cell[k] as i64 + on[k] as i64))
        })
        .sum()
}

/// 평면 `n·p = d`로 자른 단면의 고리들.
pub(crate) fn slice(mesh: &TriangleMesh, n: V, d: f64) -> Vec<Vec<V>> {
    let side: Vec<f64> = mesh.positions.iter().map(|&p| dot(n, p) - d).collect();
    let above = |v: u32| side[v as usize] >= 0.0;
    let key = |a: u32, b: u32| (a.min(b), a.max(b));
    let mut next = HashMap::new();
    for &t in &mesh.indices {
        let (mut from, mut to) = (None, None);
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            match (above(a), above(b)) {
                (true, false) => from = Some(key(a, b)),
                (false, true) => to = Some(key(a, b)),
                _ => {}
            }
        }
        if let (Some(from), Some(to)) = (from, to) {
            next.insert(from, to);
        }
    }
    let mut keys: Vec<_> = next.keys().copied().collect();
    keys.sort_unstable();
    let mut loops = Vec::new();
    for start in keys {
        let mut ring = Vec::new();
        let mut at = start;
        while let Some(to) = next.remove(&at) {
            let [a, b] = [at.0, at.1].map(|v| v as usize);
            let t = side[a] / (side[a] - side[b]);
            let (p, q) = (mesh.positions[a], mesh.positions[b]);
            ring.push([0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * t));
            at = to;
        }
        if ring.len() > 2 {
            loops.push(ring);
        }
    }
    loops
}

fn spread(points: &[P]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
}

/// 가장 넓은 고리 안에 뚫린 고리들.
fn holes(loops: Vec<Vec<V>>, flat: impl Fn(V) -> P) -> Vec<Track> {
    let mut rings: Vec<Vec<P>> = loops
        .into_iter()
        .map(|ring| ring.into_iter().map(&flat).collect())
        .collect();
    rings.sort_by(|a, b| spread(b).total_cmp(&spread(a)));
    rings
        .into_iter()
        .skip(1)
        .map(|mut ring| {
            ring.push(ring[0]);
            Track::new(ring)
        })
        .collect()
}

/// 가장 가까운 고리와, 그 고리에서의 자리.
fn closest(rims: &[Track], p: P) -> (&Track, f64) {
    let (rim, (far, _)) = rims
        .iter()
        .map(|rim| (rim, rim.nearest(p)))
        .min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
        .expect("고리가 하나는 있다");
    (rim, far)
}

/// 가장 넓은 고리를 평면 좌표로 옮긴 것.
pub(crate) fn widest(loops: Vec<Vec<V>>, flat: impl Fn(V) -> P) -> Option<Vec<P>> {
    loops
        .into_iter()
        .map(|ring| ring.into_iter().map(&flat).collect::<Vec<P>>())
        .max_by(|a, b| spread(a).total_cmp(&spread(b)))
}

/// 길이로 읽는 꺾은선.
#[derive(Debug, Clone, Default)]
pub(crate) struct Track {
    points: Vec<P>,
    far: Vec<f64>,
}

impl Track {
    pub(crate) fn new(points: Vec<P>) -> Self {
        let mut far = vec![0.0];
        for w in points.windows(2) {
            far.push(far[far.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        Self { points, far }
    }

    fn total(&self) -> f64 {
        self.far[self.far.len() - 1]
    }

    /// 닫힌 고리에서 길이가 `far`인 자리.
    fn around(&self, far: f64) -> P {
        self.along(far.rem_euclid(self.total()))
    }

    /// 길이가 `far`인 자리. 끝을 넘으면 끝점이다.
    fn along(&self, far: f64) -> P {
        let i = self.far.partition_point(|&f| f <= far);
        let i = i.clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let t = (far - self.far[i - 1]) / (self.far[i] - self.far[i - 1]).max(1e-12);
        let t = t.clamp(0.0, 1.0);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }

    /// 가장 가까운 자리까지의 길이와 그곳까지의 거리.
    pub(crate) fn nearest(&self, p: P) -> (f64, f64) {
        let mut best = (0.0, f64::MAX);
        for (i, w) in self.points.windows(2).enumerate() {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let long = d[0] * d[0] + d[1] * d[1];
            if long == 0.0 {
                continue;
            }
            let t = ((p[0] - w[0][0]) * d[0] + (p[1] - w[0][1]) * d[1]) / long;
            let t = t.clamp(0.0, 1.0);
            let gap = (p[0] - w[0][0] - d[0] * t).powi(2) + (p[1] - w[0][1] - d[1] * t).powi(2);
            if gap < best.1 {
                best = (self.far[i] + (self.far[i + 1] - self.far[i]) * t, gap);
            }
        }
        (best.0, best.1.sqrt())
    }
}

/// 표면의 점을 무늬의 자리로 옮기는 틀.
enum Frame {
    /// 옆면을 따라 두른다.
    Round { side: Track, around: f64 },
    Wall {
        /// 벽을 위에서 본 고리들. 안쪽은 칸마다 하나씩이다.
        rims: Vec<Track>,
        floor: f64,
        stretch: f64,
        tall: f64,
        lean: f64,
    },
    /// 위에서 덮는다.
    Over {
        side: Option<Track>,
        edge: Track,
        wall: f64,
        below: f64,
        steep: P,
        center: P,
        size: P,
    },
}

/// 무늬에서 본 점의 자리.
#[derive(Debug, Clone, Copy)]
struct Place {
    /// 두를 때는 둘레의 몇 분의 몇인지, 덮을 때는 mm
    u: f64,
    v: f64,
    /// `u`가 1만큼 갈 때의 실제 길이
    scale: f64,
    weight: f64,
}

fn failed(reason: &str) -> GeometryError {
    GeometryError::Unformable(reason.into())
}

/// 세로축에서 한쪽으로 자른 단면. 바닥 가운데에서 겉을 따라 돌아 축으로 돌아온다. 점은 `[반지름, 높이]`다.
pub(crate) fn half_section(body: &TriangleMesh) -> Option<Vec<P>> {
    half_section_at(body, 0.0)
}

/// 모서리 정점을 지나지 않게 살짝 비켜 자르는 각도.
pub(crate) const ASIDE: f64 = 0.0123;

/// `half_section`을 +X에서 `angle`만큼 돌린 쪽에서 자른 것.
pub(crate) fn half_section_at(body: &TriangleMesh, angle: f64) -> Option<Vec<P>> {
    let (s, c) = (angle + ASIDE).sin_cos();
    let ring = widest(slice(body, [-s, 0.0, c], 0.0), |p| {
        [p[0] * c + p[2] * s, p[1]]
    })?;
    let n = ring.len();
    let start = (0..n).find(|&i| ring[i][0] >= 0.0 && ring[(i + n - 1) % n][0] < 0.0)?;
    let mut half: Vec<P> = (0..n)
        .map(|k| ring[(start + k) % n])
        .take_while(|p| p[0] >= 0.0)
        .collect();
    if half[0][1] > half[half.len() - 1][1] {
        half.reverse();
    }
    Some(half)
}

/// 세로축을 지나는 단면에서 겉과 안의 선. 겉은 아래에서 위로, 안은 가운데에서 입구로 간다.
fn meridian(body: &TriangleMesh, lid: bool, over: bool) -> Option<(Track, Option<Track>)> {
    let half = half_section(body)?;
    let top = half.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let low = half.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let rim = half.iter().position(|p| p[1] > top - 1e-6)?;
    let back = half.iter().rposition(|p| p[1] > top - 1e-6)?;
    let from = if lid {
        let wide = half.iter().map(|p| p[0]).fold(0.0, f64::max);
        half.iter().position(|p| p[0] > wide - 1e-6)?
    } else {
        half[..=rim].iter().rposition(|p| p[1] < low + 0.3)?
    };
    // 속이 찬 기물은 옆면을 두를 때 모서리에서, 덮을 때 가운데에서 끝난다.
    let solid = back + 1 >= half.len() || half[half.len() - 1][1] > top - 0.5;
    let end = if solid && (over || lid) {
        half.len() - 1
    } else {
        rim
    };
    if end <= from {
        return None;
    }
    let outer = Track::new(half[from..=end].to_vec());
    let inner = (!solid).then(|| {
        let mut inner = half[back..].to_vec();
        inner.reverse();
        Track::new(inner)
    });
    Some((outer, inner))
}

impl Frame {
    fn new(body: &TriangleMesh, canvas: Canvas, spec: &Texture) -> Result<Self, GeometryError> {
        let lost = || failed("문양을 넣을 면을 찾지 못했습니다");
        let (lo, hi) = body.bounds().ok_or_else(lost)?;
        let contour = |y: f64| {
            let mut ring = widest(slice(body, [0.0, 1.0, 0.0], y), |p| [p[0], p[2]])?;
            ring.push(ring[0]);
            Some(Track::new(ring))
        };
        let round = |lid: bool| -> Result<Track, GeometryError> {
            let (outer, inner) = meridian(body, lid, spec.over).ok_or_else(lost)?;
            if spec.inside {
                inner.ok_or_else(|| failed("안쪽이 없는 형상입니다. 문양을 겉에 넣어 주세요"))
            } else {
                Ok(outer)
            }
        };
        let middle = (lo[1] + hi[1]) / 2.0;
        let side = match canvas {
            Canvas::Round => Some(round(false)?),
            Canvas::Lid => Some(round(true)?),
            Canvas::Slab { .. } => None,
        };
        let size = [hi[0] - lo[0], hi[2] - lo[2]];
        let center = [(hi[0] + lo[0]) / 2.0, (hi[2] + lo[2]) / 2.0];
        Ok(match (side, canvas) {
            (Some(side), _) if spec.over => {
                // 위나 아래를 보는 면이 끝나는 반지름
                let flat = side
                    .points
                    .windows(2)
                    .filter(|w| {
                        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
                        d[0].abs() > 0.55 * d[0].hypot(d[1])
                    })
                    .flat_map(|w| [w[0][0], w[1][0]])
                    .fold(0.0, f64::max);
                Self::Over {
                    side: Some(side),
                    edge: Track::default(),
                    wall: 0.0,
                    below: f64::MAX,
                    steep: [0.45, 0.65],
                    center: [0.0; 2],
                    size: [2.0 * flat; 2],
                }
            }
            (Some(side), _) => {
                // 무늬가 놓이는 곳의 평균 둘레로 개수를 정한다.
                let (from, to) = (spec.low, (side.total() - spec.high).max(spec.low));
                let near = |s: f64| {
                    let i = side.far.partition_point(|&f| f < s);
                    side.points[i.min(side.points.len() - 1)][0]
                };
                // 넓은 곳이 더 눈에 띄므로 넓은 만큼 더 친다.
                let (sum, square) = (0..=8)
                    .map(|i| near(from + (to - from) * i as f64 / 8.0))
                    .fold((0.0, 0.0), |(sum, square), r| (sum + r, square + r * r));
                let around = TAU * square / sum.max(1e-9);
                Self::Round { side, around }
            }
            (None, Canvas::Slab { hollow, .. }) if spec.over => {
                if spec.inside && hollow.is_none() {
                    return Err(failed("안쪽이 없는 형상입니다. 문양을 겉에 넣어 주세요"));
                }
                if !spec.inside && hollow.is_some() {
                    return Err(failed(
                        "벽을 세운 기물의 겉은 옆면을 따라 둘러 주세요. 위에서 덮으려면 안쪽을 골라 주세요",
                    ));
                }
                let [floor, wall] = hollow.unwrap_or([0.0; 2]);
                let level = if hollow.is_some() {
                    lo[1] + floor + 0.5
                } else {
                    middle
                };
                Self::Over {
                    side: None,
                    edge: contour(level).ok_or_else(lost)?,
                    wall,
                    below: if hollow.is_some() { level } else { f64::MAX },
                    steep: [0.85, 0.97],
                    center,
                    size: size.map(|s| s - 2.0 * wall),
                }
            }
            (None, Canvas::Slab { lean, hollow }) => {
                let tall = hi[1] - lo[1];
                // 바깥으로 벌어진 모서리에서 무늬가 늘어지지 않게 가장 넓은 높이에서 잰다.
                let at = if lean >= 0.0 { 0.9 } else { 0.1 };
                let stretch = 1.0 / lean.to_radians().cos();
                if spec.inside && hollow.is_none() {
                    return Err(failed("안쪽이 없는 형상입니다. 문양을 겉에 넣어 주세요"));
                }
                let floor = hollow.map_or(0.0, |[floor, _]| floor);
                let level = lo[1] + floor + (tall - floor) * at;
                let rims = if spec.inside {
                    holes(slice(body, [0.0, 1.0, 0.0], level), |p| [p[0], p[2]])
                } else {
                    contour(level).into_iter().collect()
                };
                if rims.is_empty() {
                    return Err(lost());
                }
                Self::Wall {
                    rims,
                    floor: lo[1],
                    stretch,
                    tall: tall * stretch,
                    lean: lean.to_radians().sin().abs(),
                }
            }
            (None, _) => unreachable!("둥근 몸통은 단면을 쟀다"),
        })
    }

    /// 무늬를 놓을 수 있는 구간
    fn band(&self, spec: &Texture) -> P {
        let total = match self {
            Self::Round { side, .. } => side.total(),
            Self::Wall { tall, .. } => *tall,
            Self::Over { .. } => 0.0,
        };
        [spec.low, total - spec.high]
    }

    /// 꺾인 모서리에서는 방향을 천천히 돌려, 양쪽 면에서 누른 자리가 서로 엇갈리지 않게 한다.
    fn turned(&self, p: V, n: V, depth: f64) -> V {
        let reach = 1.5 * depth;
        match self {
            Self::Wall { rims, .. } => {
                let (rim, far) = closest(rims, [p[0], p[2]]);
                let (a, b) = (rim.around(far - reach), rim.around(far + reach));
                let across = [b[1] - a[1], a[0] - b[0]];
                let long = across[0].hypot(across[1]);
                if long < 1e-9 {
                    return n;
                }
                let flat = (1.0 - n[1] * n[1]).max(0.0).sqrt();
                let sign = (across[0] * n[0] + across[1] * n[2]).signum() * flat / long;
                [across[0] * sign, n[1], across[1] * sign]
            }
            Self::Round { side, .. }
            | Self::Over {
                side: Some(side), ..
            } => {
                let out = p[0].hypot(p[2]);
                if out < 1e-9 {
                    return n;
                }
                let (far, _) = side.nearest([out, p[1]]);
                let spoke = [p[0] / out, p[2] / out];
                let up = [n[0] * spoke[0] + n[2] * spoke[1], n[1]];
                let facing = |reach: f64| {
                    let (a, b) = (side.along(far - reach), side.along(far + reach));
                    let across = [b[1] - a[1], a[0] - b[0]];
                    let long = across[0].hypot(across[1]).max(1e-12);
                    let sign = (across[0] * up[0] + across[1] * up[1]).signum();
                    across.map(|v| v * sign / long)
                };
                // 손으로 빚은 굴곡은 그대로 두고, 반듯한 몸통이 꺾인 만큼만 돌린다.
                let (near, wide) = (facing(0.01), facing(reach));
                let turn = [wide[0] - near[0], wide[1] - near[1]];
                unit([
                    n[0] + turn[0] * spoke[0],
                    n[1] + turn[1],
                    n[2] + turn[0] * spoke[1],
                ])
            }
            Self::Over { .. } => n,
        }
    }

    fn place(&self, p: V, n: V, spec: &Texture) -> Place {
        let within = |s: f64, total: f64| {
            smooth((s - spec.low) / FADE_MM) * smooth((total - spec.high - s) / FADE_MM)
        };
        let across = p[0].hypot(p[2]);
        match self {
            Self::Round { side, .. } => {
                let (s, _) = side.nearest([across, p[1]]);
                Place {
                    u: (p[2].atan2(p[0]) / TAU).rem_euclid(1.0),
                    v: s,
                    scale: TAU * across,
                    weight: within(s, side.total()),
                }
            }
            Self::Wall {
                rims,
                floor,
                stretch,
                tall,
                lean,
            } => {
                let (rim, far) = closest(rims, [p[0], p[2]]);
                let v = (p[1] - floor) * stretch;
                Place {
                    u: far / rim.total(),
                    v,
                    scale: rim.total(),
                    weight: within(v, *tall) * smooth((lean + 0.35 - n[1].abs()) / 0.2),
                }
            }
            Self::Over {
                side,
                edge,
                wall,
                below,
                steep,
                center,
                size,
            } => {
                let mut weight = smooth((n[1].abs() - steep[0]) / (steep[1] - steep[0]));
                if p[1] > *below {
                    weight = 0.0;
                }
                if weight > 0.0 {
                    weight *= match side {
                        Some(_) => smooth((size[0] / 2.0 - spec.high - across) / FADE_MM),
                        None => {
                            let (_, gap) = edge.nearest([p[0], p[2]]);
                            smooth((gap - wall - spec.high) / FADE_MM)
                        }
                    };
                }
                Place {
                    u: p[0] - center[0],
                    v: p[2] - center[1],
                    scale: 1.0,
                    weight,
                }
            }
        }
    }
}

/// 도장 하나의 높이. `x`, `y`는 도장의 가운데에서 잰 mm, `soft`는 가장자리가 눕는 폭.
fn press(motif: Motif, x: f64, y: f64, size: f64, soft: f64) -> f64 {
    let r = size / 2.0;
    let far = x.hypot(y);
    let depth = match motif {
        Motif::Dot => r - far,
        Motif::Ring => r * 0.2 - (far - r * 0.8).abs(),
        Motif::Square => {
            let round = r * 0.15;
            let [dx, dy] = [x, y].map(|v| v.abs() - r + round);
            round - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0)
        }
        Motif::Flower => {
            let petal = r * (0.74 + 0.26 * (5.0 * y.atan2(x)).cos());
            // 꽃술 둘레는 눌리지 않는다.
            let heart = (far - r * 0.24).abs() - r * 0.06;
            (petal - far).min(heart)
        }
        Motif::Leaf => {
            // 두 원이 겹친 자리와 가운데 잎맥
            let bend = r * 1.25;
            let shift = (bend * bend - r * r).sqrt();
            let blade = (bend - x.hypot(y - shift)).min(bend - x.hypot(y + shift));
            blade.min(y.abs() - r * 0.05)
        }
        Motif::Image(pixels) => {
            let n = STAMP_PIXELS as f64;
            let at = [x, y].map(|v| (v / size + 0.5) * n - 0.5);
            let cell = at.map(f64::floor);
            let t = [at[0] - cell[0], at[1] - cell[1]];
            let read = |i: f64, j: f64| {
                let inside = |v: f64| (0.0..n).contains(&v);
                if inside(i) && inside(j) {
                    f64::from(pixels[j as usize * STAMP_PIXELS + i as usize]) / 255.0
                } else {
                    0.0
                }
            };
            let row = |j: f64| read(cell[0], j) * (1.0 - t[0]) + read(cell[0] + 1.0, j) * t[0];
            return row(cell[1]) * (1.0 - t[1]) + row(cell[1] + 1.0) * t[1];
        }
    };
    smooth(depth / soft)
}

/// 무늬 하나를 새길 준비를 마친 것.
struct Layer<'a> {
    spec: Texture<'a>,
    frame: Frame,
    /// 무늬가 있는 곳을 나누는 길이
    fine: f64,
    /// 도장의 가운데 `[u, v]`
    stamps: Vec<P>,
}

impl<'a> Layer<'a> {
    fn new(body: &TriangleMesh, canvas: Canvas, spec: Texture<'a>) -> Result<Self, GeometryError> {
        crate::positive(spec.depth, "문양 깊이")?;
        let frame = Frame::new(body, canvas, &spec)?;
        let band = frame.band(&spec);
        if !spec.over && band[1] - band[0] < 2.0 * FADE_MM {
            return Err(failed(
                "문양을 넣을 자리가 없습니다. 띄우는 거리를 줄여 주세요",
            ));
        }
        let (fine, stamps) = match spec.pattern {
            Pattern::Stamp {
                motif,
                size,
                columns,
                rows,
                stagger,
                ..
            } => {
                crate::positive(size, "도장 크기")?;
                let share = |i: u32, n: u32| (f64::from(i) + 0.5) / f64::from(n);
                let shift = |row: u32| if stagger && row % 2 == 1 { 0.5 } else { 0.0 };
                let level = |row: u32| band[0] + (band[1] - band[0]) * share(row, rows);
                let around = |row: u32| match &frame {
                    Frame::Round { side, .. } => TAU * side.along(level(row))[0],
                    _ => f64::MAX,
                };
                let widest = (0..rows).map(around).fold(0.0, f64::max);
                // 목처럼 좁은 줄에서는 도장이 겹치지 않게 수를 줄인다. 일부러 겹쳐 찍은 간격은 지킨다.
                let pitch = (widest / f64::from(columns)).min(size);
                let mut stamps = Vec::new();
                for row in 0..rows {
                    let columns = ((around(row) / pitch + 1e-6) as u32).clamp(1, columns);
                    for column in 0..columns {
                        stamps.push(match &frame {
                            Frame::Over {
                                size: whole, side, ..
                            } => {
                                let margin = 2.0 * spec.high;
                                let [w, d] = whole.map(|s| s - margin);
                                let x =
                                    share(column, columns) - 0.5 + shift(row) / f64::from(columns);
                                let at = [x * w, (share(row, rows) - 0.5) * d];
                                // 둥근 기물에서는 가장자리에 걸치는 자리를 비운다.
                                if side.is_some()
                                    && at[0].hypot(at[1]) + size / 2.0 > w.min(d) / 2.0
                                {
                                    continue;
                                }
                                if at[0].abs() + size / 2.0 > w / 2.0 + 1e-6 {
                                    continue;
                                }
                                at
                            }
                            _ => [
                                (f64::from(column) + shift(row)) / f64::from(columns),
                                level(row),
                            ],
                        });
                    }
                }
                let cells = if matches!(motif, Motif::Image(_)) {
                    26.0
                } else {
                    18.0
                };
                (size / cells, stamps)
            }
            Pattern::Comb { spacing, .. } => {
                crate::positive(spacing, "빗 간격")?;
                (spacing / 5.0, Vec::new())
            }
            Pattern::Cloth { spacing, .. } => {
                crate::positive(spacing, "실 간격")?;
                (spacing / 3.5, Vec::new())
            }
            Pattern::Fingers { size, .. } => {
                crate::positive(size, "손끝 크기")?;
                (size / 9.0, Vec::new())
            }
        };
        Ok(Self {
            spec,
            frame,
            fine: fine.clamp(FINEST_MM, 2.0),
            stamps,
        })
    }

    /// 두르는 무늬는 둘레에 딱 떨어지게 개수를 맞춘다. 덮는 무늬는 그대로 쓴다.
    fn turns(&self, at: Place, across: f64, spacing: f64) -> (f64, bool) {
        let around = match &self.frame {
            Frame::Round { around, .. } => *around,
            Frame::Wall { .. } => at.scale,
            Frame::Over { .. } => return (across / spacing, false),
        };
        ((around * across / spacing).round(), true)
    }

    /// 둘레를 나눈 줄은 가운데로 갈수록 모여들므로, 너무 빽빽해지기 전에 사그라들게 한다.
    fn crowded(&self, at: Place) -> f64 {
        match &self.frame {
            Frame::Round { around, .. } => smooth((at.scale / around - 0.2) / 0.25),
            _ => 1.0,
        }
    }

    /// `p`와 `q`를 잇는 변이 무늬에 비해 너무 긴지. `sharp`이면 놓친 높이까지 본다.
    fn sparse(&self, p: V, q: V, n: V, long: f64, sharp: bool) -> bool {
        let point = |t: f64| [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * t);
        let place = |t: f64| self.frame.place(point(t), n, &self.spec);
        if long > SLACK * self.fine {
            return [0.5, 0.0, 1.0].into_iter().any(|t| self.busy(place(t)));
        }
        if !sharp || long <= SLACK * FINEST_MM {
            return false;
        }
        // 곧게 이은 변이 놓치는 높이. 도장은 가장자리가 또렷해야 하므로 더 엄하게 본다.
        let (most, between): (f64, &[f64]) = match self.spec.pattern {
            Pattern::Stamp { .. } => (0.05, &[0.25, 0.5, 0.75]),
            _ => (0.1, &[0.5]),
        };
        let relief = |t: f64| {
            let at = place(t);
            if self.busy(at) {
                at.weight * self.height(point(t), at)
            } else {
                0.0
            }
        };
        let (from, to) = (relief(0.0), relief(1.0));
        between
            .iter()
            .any(|&t| (relief(t) - from - (to - from) * t).abs() > most)
    }

    /// 무늬의 높이(0에서 1, 눌리는 쪽이 양수).
    fn height(&self, p: V, at: Place) -> f64 {
        let grain = |size: f64, seed: f64| {
            noise([
                p[0] / size + seed,
                p[1] / size - seed,
                p[2] / size + 2.0 * seed,
            ])
        };
        match self.spec.pattern {
            Pattern::Stamp {
                motif, size, turn, ..
            } => {
                let (s, c) = turn.to_radians().sin_cos();
                let soft = (size * 0.06).max(self.spec.depth * 0.9);
                self.near(at, size * 0.75)
                    .map(|[x, y]| press(motif, x * c + y * s, y * c - x * s, size, soft))
                    .fold(0.0, f64::max)
            }
            Pattern::Comb {
                angle,
                spacing,
                wave,
                wavelength,
                loose,
            } => {
                let (sin, cos) = angle.to_radians().sin_cos();
                let (k, _) = self.turns(at, sin, spacing);
                let along = if wave > 0.0 {
                    let (m, _) = self.turns(at, cos, wavelength);
                    wave / spacing * (TAU * (at.u * m + at.v * sin / wavelength)).sin()
                } else {
                    0.0
                };
                let sway = loose * (grain(9.0 * spacing, 3.1) - 0.5) * 1.4;
                let phase = at.v * cos / spacing - at.u * k + along + sway;
                let groove = (0.5 + 0.5 * (TAU * phase).cos()).powf(1.4);
                let crowded = if k == 0.0 { 1.0 } else { self.crowded(at) };
                crowded * groove * (1.0 - loose * 0.7 * grain(6.0 * spacing, 7.7))
            }
            Pattern::Cloth {
                angle,
                spacing,
                loose,
            } => {
                let (sin, cos) = angle.to_radians().sin_cos();
                let (k, ring) = self.turns(at, sin, spacing);
                let (mut m, _) = self.turns(at, cos, spacing);
                // 위아래로 엇걸리는 차례가 둘레에서 이어지려면 짝이 맞아야 한다.
                if ring && (k + m).rem_euclid(2.0) != 0.0 {
                    m += 1.0;
                }
                let sway = |seed: f64| loose * (grain(7.0 * spacing, seed) - 0.5) * 1.2;
                let a = at.u * m + at.v * sin / spacing + sway(1.3);
                let b = at.v * cos / spacing - at.u * k + sway(5.9);
                let (i, j) = (a.floor(), b.floor());
                let [x, y] = [a - i - 0.5, b - j - 0.5];
                let over = if (i + j).rem_euclid(2.0) == 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let thread = |across: f64, along: f64, over: f64| {
                    let bulge = (1.0 - (across / 0.5).powi(2)).max(0.0).sqrt();
                    bulge * (0.55 + 0.45 * over * (along * PI).cos())
                };
                thread(x, y, over).max(thread(y, x, -over))
                    * self.crowded(at)
                    * (1.0 - loose * 0.5 * grain(12.0 * spacing, 9.4))
            }
            Pattern::Fingers { size, loose, seed } => {
                // 자국은 서로 조금씩 겹치며 줄을 지어 돌아간다.
                let (tall, wide) = (0.8 * size, 0.85 * size);
                let (count, ring) = self.turns(at, 1.0, wide);
                let count = count.max(1.0);
                let (across, width) = if ring {
                    (at.u * count, at.scale / count)
                } else {
                    (at.u / wide, wide)
                };
                let row = (at.v / tall).floor();
                let mut spared = 1.0;
                for j in [row - 1.0, row, row + 1.0] {
                    let shift = if j.rem_euclid(2.0) == 1.0 { 0.5 } else { 0.0 };
                    let near = (across - shift).floor();
                    for i in [near - 1.0, near, near + 1.0, near + 2.0] {
                        let cell = if ring { i.rem_euclid(count) } else { i };
                        // 자국마다 자리와 세기, 크기가 조금씩 다르다.
                        let chance = |k: f64| noise([cell + 0.0, j, 7.0 * f64::from(seed) + k]);
                        let off = |k: f64| loose * 0.6 * (chance(k) - 0.5);
                        let x = (across - shift - i - off(0.0)) * width;
                        let y = at.v - (j + 0.5 + off(1.0)) * tall;
                        let wider = 1.0 + 0.5 * loose * (chance(2.0) - 0.5);
                        let far = (x / (0.72 * width * wider)).hypot(y / (0.68 * size * wider));
                        if far < 1.0 {
                            let press = 1.0 - loose * 0.65 * chance(3.0);
                            let dent = press * (1.0 - far * far).powi(2);
                            // 겹친 자국이 두 배로 깊어지지 않게 남은 만큼만 더 누른다.
                            spared *= 1.0 - dent;
                        }
                    }
                }
                (1.0 - spared) * self.crowded(at)
            }
        }
    }

    /// `reach` 안에 있는 도장에서 본 자리(mm)
    fn near(&self, at: Place, reach: f64) -> impl Iterator<Item = P> + '_ {
        let ring = !self.spec.over;
        self.stamps.iter().filter_map(move |s| {
            let mut du = at.u - s[0];
            if ring {
                du -= du.round();
            }
            let d = [du * at.scale, s[1] - at.v];
            (d[0].abs() < reach && d[1].abs() < reach).then_some(d)
        })
    }

    /// 무늬가 있어 촘촘해야 하는 곳인지
    fn busy(&self, at: Place) -> bool {
        at.weight > 0.0
            && match self.spec.pattern {
                Pattern::Stamp { size, .. } => self.near(at, size * 0.62).next().is_some(),
                _ => true,
            }
    }

    /// 무늬를 놓치지 않고 찾을 수 있는 길이
    fn coarse(&self) -> f64 {
        match self.spec.pattern {
            Pattern::Stamp { size, .. } => (size / 2.0).clamp(self.fine, COARSE_MM),
            _ => COARSE_MM,
        }
    }
}

/// 가운데 점을 정한 변마다 삼각형을 나눈다.
pub(crate) fn divide(
    mesh: &mut TriangleMesh,
    parents: &mut Vec<u32>,
    middles: &HashMap<(u32, u32), u32>,
) {
    let mut indices = Vec::with_capacity(2 * mesh.indices.len());
    let mut origins = Vec::with_capacity(indices.capacity());
    let positions = &mesh.positions;
    let gap = |a: u32, b: u32| {
        let d = sub(positions[a as usize], positions[b as usize]);
        dot(d, d)
    };
    for (tri, &parent) in mesh.indices.iter().zip(&*parents) {
        let m = [0, 1, 2].map(|k| {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            middles.get(&(a.min(b), a.max(b))).copied()
        });
        let mut add = |t: [u32; 3]| {
            indices.push(t);
            origins.push(parent);
        };
        match m.iter().flatten().count() {
            0 => add(*tri),
            3 => {
                let [p, q, r] = m.map(|v| v.expect("세 변을 모두 나눴다"));
                let [a, b, c] = *tri;
                [[a, p, r], [p, b, q], [r, q, c], [p, q, r]]
                    .into_iter()
                    .for_each(&mut add);
            }
            1 => {
                let k = m.iter().position(Option::is_some).expect("한 변을 나눴다");
                let [a, b, c] = [0, 1, 2].map(|i| tri[(k + i) % 3]);
                let p = m[k].expect("한 변을 나눴다");
                add([a, p, c]);
                add([p, b, c]);
            }
            _ => {
                // 나누지 않은 변이 c-a가 되게 돌린다.
                let k = (m.iter().position(Option::is_none).expect("한 변은 남았다") + 1) % 3;
                let [a, b, c] = [0, 1, 2].map(|i| tri[(k + i) % 3]);
                let (p, q) = (m[k].expect("나눴다"), m[(k + 1) % 3].expect("나눴다"));
                add([p, b, q]);
                if gap(a, q) < gap(p, c) {
                    add([a, p, q]);
                    add([a, q, c]);
                } else {
                    add([a, p, c]);
                    add([p, q, c]);
                }
            }
        }
    }
    mesh.indices = indices;
    *parents = origins;
}

struct Work {
    mesh: TriangleMesh,
    parents: Vec<u32>,
    /// 처음 삼각형마다 무늬를 넣을 수 있는 면
    open: Vec<Option<Area>>,
}

impl Work {
    fn side(&self, t: usize) -> Option<Area> {
        self.open[self.parents[t] as usize]
    }

    /// 정점마다, 무늬를 넣을 수 있는 면만 보고 정한 법선과 면
    fn vertices(&self) -> Vec<(V, Option<Area>)> {
        let mut out = vec![([0.0; 3], None); self.mesh.positions.len()];
        for (t, tri) in self.mesh.indices.iter().enumerate() {
            let Some(area) = self.side(t) else { continue };
            let [a, b, c] = tri.map(|v| self.mesh.positions[v as usize]);
            let n = cross(sub(b, a), sub(c, a));
            for &v in tri {
                let (sum, side) = &mut out[v as usize];
                *sum = [0, 1, 2].map(|k| sum[k] + n[k]);
                *side = Some(area);
            }
        }
        out.iter_mut().for_each(|(n, _)| *n = unit(*n));
        out
    }

    /// 가늘고 긴 면을 일정한 간격의 평면으로 잘라, 고르게 나눌 수 있는 조각으로 만든다.
    fn cut(&mut self, step: f64) {
        let (lo, hi) = self.mesh.bounds().expect("빈 메시가 아니다");
        for axis in 0..3 {
            let count = ((hi[axis] - lo[axis]) / step).ceil().max(1.0);
            let gap = (hi[axis] - lo[axis]) / count;
            // 변마다 낮은 곳부터 늘어놓은 새 점
            let mut points: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
            for t in 0..self.mesh.indices.len() {
                if self.side(t).is_none() {
                    continue;
                }
                let tri = self.mesh.indices[t];
                for k in 0..3 {
                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                    let key = (a.min(b), a.max(b));
                    if points.contains_key(&key) {
                        continue;
                    }
                    let [mut p, mut q] = [key.0, key.1].map(|v| self.mesh.positions[v as usize]);
                    if p[axis] > q[axis] {
                        std::mem::swap(&mut p, &mut q);
                    }
                    // 끝점에 바싹 붙은 자리는 가는 조각만 만들므로 건너뛴다.
                    const NEAR: f64 = 0.15;
                    let [from, to] = [p, q].map(|v| (v[axis] - lo[axis]) / gap);
                    let mut added = Vec::new();
                    for i in (from + NEAR).ceil() as i64..=(to - NEAR).floor() as i64 {
                        let s = (i as f64 - from) / (to - from);
                        added.push(self.mesh.positions.len() as u32);
                        self.mesh
                            .positions
                            .push([0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * s));
                    }
                    points.insert(key, added);
                }
            }
            points.retain(|_, added| !added.is_empty());
            let mut indices = Vec::with_capacity(self.mesh.indices.len());
            let mut parents = Vec::with_capacity(self.parents.len());
            for (t, tri) in self.mesh.indices.iter().enumerate() {
                for piece in self.strips(tri, axis, self.side(t).is_some(), &points) {
                    indices.push(piece);
                    parents.push(self.parents[t]);
                }
            }
            self.mesh.indices = indices;
            self.parents = parents;
        }
    }

    /// 변에 새 점이 놓인 삼각형 하나를 나눈 것.
    fn strips(
        &self,
        tri: &[u32; 3],
        axis: usize,
        open: bool,
        points: &HashMap<(u32, u32), Vec<u32>>,
    ) -> Vec<[u32; 3]> {
        let level = |v: u32| self.mesh.positions[v as usize][axis];
        // `a`에서 `b`로 가며 만나는 새 점
        let along = |a: u32, b: u32| {
            let mut found = points
                .get(&(a.min(b), a.max(b)))
                .cloned()
                .unwrap_or_default();
            if level(a) > level(b) || (level(a) == level(b) && a > b) {
                found.reverse();
            }
            found
        };
        let sides = [0, 1, 2].map(|k| along(tri[k], tri[(k + 1) % 3]));
        let cut: Vec<usize> = (0..3).filter(|&k| !sides[k].is_empty()).collect();
        if cut.is_empty() {
            return vec![*tri];
        }
        if let (false, [k]) = (open, &cut[..]) {
            // 한 변만 나뉘었으면 마주 보는 꼭짓점에서 부채꼴로 잇는다.
            let [a, b, c] = [0, 1, 2].map(|i| tri[(k + i) % 3]);
            let chain: Vec<u32> = [vec![a], sides[*k].clone(), vec![b]].concat();
            return chain.windows(2).map(|w| [w[0], w[1], c]).collect();
        }
        if !open {
            return self.fill(tri, &sides);
        }
        // 가장 낮은 꼭짓점에서 가장 높은 꼭짓점까지, 양쪽 변을 나란히 올라가며 잇는다.
        let low = (0..3)
            .min_by(|&i, &j| level(tri[i]).total_cmp(&level(tri[j])))
            .expect("꼭짓점은 셋이다");
        let [a, b, c] = [0, 1, 2].map(|i| tri[(low + i) % 3]);
        let mut right = vec![a];
        let mut left = vec![a];
        let back = |mut chain: Vec<u32>| {
            chain.reverse();
            chain
        };
        right.extend(&sides[low]);
        left.extend(back(sides[(low + 2) % 3].clone()));
        let far = &sides[(low + 1) % 3];
        if level(b) < level(c) {
            right.push(b);
            right.extend(far);
            right.push(c);
            left.push(c);
        } else {
            left.push(c);
            left.extend(back(far.clone()));
            left.push(b);
            right.push(b);
        }
        let mut pieces = Vec::with_capacity(left.len() + right.len());
        let (mut i, mut j) = (0, 0);
        while i + 1 < right.len() || j + 1 < left.len() {
            let climb = j + 1 >= left.len()
                || (i + 1 < right.len() && level(right[i + 1]) <= level(left[j + 1]));
            let next = if climb { right[i + 1] } else { left[j + 1] };
            if right[i] != left[j] && next != left[j] && next != right[i] {
                pieces.push([right[i], next, left[j]]);
            }
            if climb {
                i += 1;
            } else {
                j += 1;
            }
        }
        // 한쪽 변에만 점이 있으면 한 줄로 늘어선 세 점이 이어질 수 있다.
        let flat = pieces.iter().any(|t| {
            let [a, b, c] = t.map(|v| self.mesh.positions[v as usize]);
            let (u, v, w) = (sub(b, a), sub(c, a), sub(c, b));
            let n = cross(u, v);
            dot(n, n) < 1e-12 * dot(u, u).max(dot(v, v)).max(dot(w, w)).powi(2)
        });
        if flat {
            return self.fill(tri, &sides);
        }
        pieces
    }

    /// 변마다 새 점이 놓인 삼각형을, 가장 반듯한 귀퉁이부터 떼어 내며 채운다.
    fn fill(&self, tri: &[u32; 3], sides: &[Vec<u32>; 3]) -> Vec<[u32; 3]> {
        let mut ring: Vec<u32> = (0..3)
            .flat_map(|k| std::iter::once(tri[k]).chain(sides[k].iter().copied()))
            .collect();
        let at = |v: u32| self.mesh.positions[v as usize];
        let up = unit(cross(
            sub(at(tri[1]), at(tri[0])),
            sub(at(tri[2]), at(tri[0])),
        ));
        // 넓이의 두 배와, 가장 긴 변에 견준 넓이
        let shape = |t: [u32; 3]| {
            let [a, b, c] = t.map(at);
            let (u, v, w) = (sub(b, a), sub(c, a), sub(c, b));
            let area = dot(cross(u, v), up);
            (area, area / dot(u, u).max(dot(v, v)).max(dot(w, w)))
        };
        let (whole, _) = shape(*tri);
        let mut left = whole;
        let mut pieces = Vec::with_capacity(ring.len() - 2);
        while ring.len() > 3 {
            let n = ring.len();
            let corner = |i: usize| [ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]];
            // 남는 점들이 한 줄로 늘어서게 되는 귀퉁이는 떼지 않는다.
            let best = (0..n)
                .map(|i| (i, shape(corner(i))))
                .filter(|(_, (area, _))| left - area > 1e-9 * whole)
                .max_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
            let Some((i, (area, _))) = best else { break };
            pieces.push(corner(i));
            left -= area;
            ring.remove(i);
        }
        pieces.push([ring[0], ring[1], ring[2]]);
        pieces
    }

    /// 정점마다, 처음 면의 굴곡을 매끈하게 이어 읽은 법선. 새 점이 어디에 놓여도 이웃과 어긋나지 않는다.
    fn normals(&self, source: &TriangleMesh) -> Vec<V> {
        const SMOOTH: f64 = 0.77; // cos 40°
        let faces: Vec<V> = source
            .indices
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|v| source.positions[v as usize]);
                cross(sub(b, a), sub(c, a))
            })
            .collect();
        let mut around = vec![Vec::new(); source.positions.len()];
        for (t, tri) in source.indices.iter().enumerate() {
            if self.open[t].is_some() {
                tri.iter().for_each(|&v| around[v as usize].push(t));
            }
        }
        let corners = each(source.indices.len(), |t| {
            let n = unit(faces[t]);
            source.indices[t].map(|v| {
                let mut sum = [0.0; 3];
                for &o in &around[v as usize] {
                    if dot(unit(faces[o]), n) > SMOOTH {
                        sum = [0, 1, 2].map(|k| sum[k] + faces[o][k]);
                    }
                }
                unit(sum)
            })
        });
        let mut out = vec![[0.0; 3]; self.mesh.positions.len()];
        for (t, tri) in self.mesh.indices.iter().enumerate() {
            if self.side(t).is_none() {
                continue;
            }
            let parent = self.parents[t] as usize;
            let [a, b, c] = source.indices[parent].map(|v| source.positions[v as usize]);
            let whole = dot(faces[parent], faces[parent]);
            let area = {
                let [a, b, c] = tri.map(|v| self.mesh.positions[v as usize]);
                let n = cross(sub(b, a), sub(c, a));
                dot(n, n).sqrt()
            };
            for &v in tri {
                let p = self.mesh.positions[v as usize];
                let part = |q: V, r: V| {
                    (dot(cross(sub(q, p), sub(r, p)), faces[parent]) / whole).clamp(0.0, 1.0)
                };
                let share = [part(b, c), part(c, a), part(a, b)];
                let n = unit([0, 1, 2].map(|k| {
                    (0..3)
                        .map(|i| corners[parent][i][k] * share[i])
                        .sum::<f64>()
                }));
                out[v as usize] = [0, 1, 2].map(|k| out[v as usize][k] + n[k] * area);
            }
        }
        out.iter_mut().for_each(|n| *n = unit(*n));
        out
    }

    /// 무늬가 있는 곳의 변을 충분히 짧게 나눈다. 이웃한 면도 함께 나눠 틈이 생기지 않는다.
    fn refine(&mut self, layers: &[Layer]) -> Result<(), GeometryError> {
        const PASSES: usize = 60;
        let coarse = layers.iter().map(Layer::coarse).fold(COARSE_MM, f64::min);
        // 반씩 나눠 가면 촘촘한 길이에 딱 닿는 길이로 자른다.
        let finest = layers.iter().map(|l| l.fine).fold(f64::MAX, f64::min);
        let halves = (coarse / finest).log2().floor().max(0.0);
        self.cut(finest * halves.exp2());
        // 먼저 고르게 나누고, 그다음 무늬를 놓치는 곳만 더 나눈다.
        let mut sharp = false;
        for _ in 0..PASSES {
            let vertices = self.vertices();
            let mut edges: Vec<(u32, u32, Area)> = Vec::new();
            for (t, tri) in self.mesh.indices.iter().enumerate() {
                let Some(area) = self.side(t) else { continue };
                let long = [0, 1, 2].map(|k| {
                    let [p, q] =
                        [tri[k], tri[(k + 1) % 3]].map(|v| self.mesh.positions[v as usize]);
                    dot(sub(p, q), sub(p, q))
                });
                // 짧은 변까지 나누면 가는 삼각형만 늘어나므로 긴 변부터 나눈다.
                let longest = long.into_iter().fold(0.0, f64::max);
                for k in (0..3).filter(|&k| long[k] > 0.8 * longest) {
                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                    edges.push((a.min(b), a.max(b), area));
                }
            }
            edges.sort_unstable_by_key(|e| (e.0, e.1));
            edges.dedup_by_key(|e| (e.0, e.1));
            let positions = &self.mesh.positions;
            let split = each(edges.len(), |i| {
                let (a, b, area) = edges[i];
                let (p, q) = (positions[a as usize], positions[b as usize]);
                let d = sub(q, p);
                let long = dot(d, d).sqrt();
                if long > SLACK * coarse {
                    return true;
                }
                let n =
                    unit([0, 1, 2].map(|k| vertices[a as usize].0[k] + vertices[b as usize].0[k]));
                layers.iter().any(|layer| {
                    layer.spec.inside == (area == Area::Inside)
                        && layer.sparse(p, q, n, long, sharp)
                })
            });
            let mut chosen: HashSet<(u32, u32)> = edges
                .iter()
                .zip(split)
                .filter_map(|(&(a, b, _), split)| split.then_some((a, b)))
                .collect();
            self.with_longest(&mut chosen);
            let mut chosen: Vec<_> = chosen.into_iter().collect();
            chosen.sort_unstable();
            if sharp && self.mesh.indices.len() + 2 * chosen.len() > PLENTY {
                return Ok(());
            }
            let mut middles = HashMap::with_capacity(chosen.len());
            for (a, b) in chosen {
                let [p, q] = [a, b].map(|v| self.mesh.positions[v as usize]);
                middles.insert((a, b), self.mesh.positions.len() as u32);
                self.mesh
                    .positions
                    .push([0, 1, 2].map(|k| (p[k] + q[k]) / 2.0));
            }
            if middles.is_empty() {
                if sharp {
                    return Ok(());
                }
                sharp = true;
                continue;
            }
            divide(&mut self.mesh, &mut self.parents, &middles);
            if self.mesh.indices.len() > MAX_SCULPT_TRIANGLES {
                return Err(failed(
                    "무늬가 기물에 비해 너무 촘촘합니다. 간격이나 크기를 키우거나 넣는 자리를 좁혀 주세요",
                ));
            }
        }
        Ok(())
    }

    /// 나눌 면에서는 가장 긴 변도 함께 고른다. 짧은 변만 거듭 나누면 면이 한없이 납작해진다.
    fn with_longest(&self, chosen: &mut HashSet<(u32, u32)>) {
        let longest: Vec<_> = (0..self.mesh.indices.len())
            .filter(|&t| self.side(t).is_some())
            .map(|t| {
                let tri = self.mesh.indices[t];
                let edges = [0, 1, 2].map(|k| {
                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                    (a.min(b), a.max(b))
                });
                let long = edges.map(|(a, b)| {
                    let d = sub(
                        self.mesh.positions[a as usize],
                        self.mesh.positions[b as usize],
                    );
                    dot(d, d)
                });
                let k = (0..3)
                    .max_by(|&i, &j| long[i].total_cmp(&long[j]).then(edges[i].cmp(&edges[j])))
                    .expect("변은 셋이다");
                (edges, edges[k])
            })
            .collect();
        loop {
            let before = chosen.len();
            for (edges, longest) in &longest {
                if edges.iter().any(|e| chosen.contains(e)) {
                    chosen.insert(*longest);
                }
            }
            if chosen.len() == before {
                return;
            }
        }
    }

    /// 옮긴 정점. 꺾인 모서리에서 양쪽 면이 서로 파고들어 접히는 곳은 그만큼 얕게 새긴다.
    fn unfolded(&self, push: &[(V, f64)]) -> Vec<V> {
        const PASSES: usize = 40;
        /// 옮긴 뒤 원래 면에 비춘 넓이가 이보다 줄면 접히는 것으로 본다.
        const SHRUNK: f64 = 0.35;
        /// 이보다 가는 조각은 넓이가 오차에 묻히므로 보지 않는다.
        const THIN_MM: f64 = 0.001;
        /// 깊이가 돌아오는 거리
        const EASE_MM: f64 = 1.5;
        let positions = &self.mesh.positions;
        let moving: Vec<&[u32; 3]> = self
            .mesh
            .indices
            .iter()
            .filter(|t| t.iter().any(|&v| push[v as usize].1 != 0.0))
            .collect();
        let mut scale = vec![1.0_f64; positions.len()];
        let place = |scale: &[f64], v: u32| {
            let v = v as usize;
            let (n, by) = push[v];
            [0, 1, 2].map(|k| positions[v][k] + n[k] * by * scale[v])
        };
        // 줄인 자리만 움푹 꺼지지 않게 둘레로 갈수록 천천히 되돌린다.
        let ease = |scale: &mut [f64]| {
            for _ in 0..4 {
                for tri in &moving {
                    for k in 0..3 {
                        let (a, b) = (tri[k] as usize, tri[(k + 1) % 3] as usize);
                        let d = sub(positions[a], positions[b]);
                        let step = dot(d, d).sqrt() / EASE_MM;
                        scale[a] = scale[a].min(scale[b] + step);
                        scale[b] = scale[b].min(scale[a] + step);
                    }
                }
            }
        };
        for pass in 0..PASSES {
            let folded = each(moving.len(), |i| {
                let area = |[a, b, c]: [V; 3]| cross(sub(b, a), sub(c, a));
                let tri = *moving[i];
                let corners = tri.map(|v| positions[v as usize]);
                let old = area(corners);
                let whole = dot(old, old).sqrt();
                let long = (0..3)
                    .map(|k| sub(corners[k], corners[(k + 1) % 3]))
                    .map(|d| dot(d, d).sqrt())
                    .fold(0.0, f64::max);
                whole > THIN_MM * long
                    && dot(area(tri.map(|v| place(&scale, v))), old) < SHRUNK * whole * whole
            });
            let mut any = false;
            for (tri, _) in moving.iter().zip(folded).filter(|(_, folded)| *folded) {
                any = true;
                for &v in *tri {
                    let less = if pass + 1 == PASSES { 0.0 } else { 0.75 };
                    scale[v as usize] *= less;
                }
            }
            if !any {
                break;
            }
            ease(&mut scale);
        }
        // 접히지 않아도 구석에서는 떨어진 두 면이 맞부딪힐 수 있다.
        const MEETINGS: usize = 12;
        let all = |scale: &[f64]| -> Vec<V> {
            (0..positions.len() as u32)
                .map(|v| place(scale, v))
                .collect()
        };
        let mut moved = all(&scale);
        let indices = &self.mesh.indices;
        let mut tree = Bvh::new(&moved, indices);
        for _ in 0..MEETINGS {
            let met = each(moving.len(), |i| {
                let tri = *moving[i];
                (0..3)
                    .map(|k| [tri[k], tri[(k + 1) % 3]])
                    .filter(|[a, b]| a < b)
                    .find_map(|edge| tree.pierced(&moved, indices, edge))
            });
            let mut any = false;
            for (tri, other) in moving.iter().zip(met) {
                let Some(other) = other else { continue };
                any = true;
                for v in tri.iter().chain(&indices[other as usize]) {
                    scale[*v as usize] *= 0.7;
                }
            }
            if !any {
                break;
            }
            ease(&mut scale);
            moved = all(&scale);
            tree.refit(&moved, indices);
        }
        moved
    }

    /// 몸통의 것이 아닌 면에 닿은 정점들로 만든 격자. 가까울수록 0에 가까운 세기를 돌려준다.
    fn joints(&self) -> impl Fn(V) -> f64 + Sync {
        let cell = |p: V| p.map(|v| (v / JOINT_MM).floor() as i64);
        let mut grid: HashMap<[i64; 3], Vec<V>> = HashMap::new();
        let mut seen = vec![false; self.mesh.positions.len()];
        for (t, tri) in self.mesh.indices.iter().enumerate() {
            if self.side(t).is_some() {
                continue;
            }
            for &v in tri {
                if !std::mem::replace(&mut seen[v as usize], true) {
                    let p = self.mesh.positions[v as usize];
                    grid.entry(cell(p)).or_default().push(p);
                }
            }
        }
        move |p| {
            let at = cell(p);
            let mut near = JOINT_MM * JOINT_MM;
            for i in 0..27 {
                let step = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
                for q in grid
                    .get(&[0, 1, 2].map(|k| at[k] + step[k]))
                    .into_iter()
                    .flatten()
                {
                    let d = sub(p, *q);
                    near = near.min(dot(d, d));
                }
            }
            smooth(near.sqrt() / JOINT_MM)
        }
    }
}

/// 삼각형마다 `body`의 표면에 놓여 있는지.
fn on_surface(mesh: &TriangleMesh, body: &TriangleMesh) -> Vec<bool> {
    let probe = Probe::new(body);
    each(mesh.indices.len(), |t| {
        let (middle, n) = face(mesh, t);
        const LIFT_MM: f64 = 0.05;
        let from = [0, 1, 2].map(|k| middle[k] + n[k] * LIFT_MM);
        probe
            .first(from, n.map(|v| -v))
            .is_some_and(|(far, m)| (far - LIFT_MM).abs() < 0.01 && dot(unit(m), n) > 0.99)
    })
}

/// 삼각형의 가운데와 법선.
fn face(mesh: &TriangleMesh, t: usize) -> (V, V) {
    let [a, b, c] = mesh.indices[t].map(|v| mesh.positions[v as usize]);
    (
        [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0),
        unit(cross(sub(b, a), sub(c, a))),
    )
}

/// 삼각형마다, 조각하기 전에 몸통이던 곳인지. 옮겨진 거리가 짧은 쪽의 면을 따른다.
fn from_body(mesh: &TriangleMesh, joined: &TriangleMesh, body: &TriangleMesh) -> Vec<bool> {
    const REACH_MM: f64 = 30.0;
    let kept = on_surface(joined, body);
    let tree = Bvh::new(&joined.positions, &joined.indices);
    each(mesh.indices.len(), |t| {
        let (middle, n) = face(mesh, t);
        [1.0, -1.0]
            .into_iter()
            .filter_map(|sign: f64| {
                // 표면에 딱 붙어 있어도 맞도록 조금 물러나서 잰다.
                let from = [0, 1, 2].map(|k| middle[k] - n[k] * sign * 0.05);
                let (far, hit) = tree.first_hit(
                    &joined.positions,
                    &joined.indices,
                    from,
                    n.map(|v| v * sign),
                )?;
                (far < REACH_MM).then_some((far, kept[hit as usize]))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .is_none_or(|(_, kept)| kept)
    })
}

/// `mesh`에서 몸통의 표면인 곳에 문양을 넣는다.
///
/// 손잡이처럼 몸통이 아닌 곳과 그 둘레는 매끈하게 남는다.
pub fn texture(
    mesh: &TriangleMesh,
    ground: &Ground,
    canvas: Canvas,
    specs: &[Texture],
) -> Result<Textured, GeometryError> {
    let layers = specs
        .iter()
        .map(|&spec| Layer::new(ground.shape, canvas, spec))
        .collect::<Result<Vec<_>, _>>()?;
    let probe = Probe::new(ground.body);
    let sides = areas(mesh, ground.body);
    let surface = on_surface(mesh, ground.body);
    let kept = ground
        .before
        .map(|(joined, body)| from_body(mesh, joined, body));
    let wanted = |inside: bool| specs.iter().any(|spec| spec.inside == inside);
    let open = (0..mesh.indices.len())
        .map(|t| {
            let area = match sides[t] {
                Area::Outside | Area::Inside => sides[t],
                Area::Under | Area::Contact => return None,
            };
            let sound = surface[t] && kept.as_ref().is_none_or(|kept| kept[t]);
            (sound && wanted(area == Area::Inside)).then_some(area)
        })
        .collect();
    let mut work = Work {
        mesh: mesh.clone(),
        parents: (0..mesh.indices.len() as u32).collect(),
        open,
    };
    work.refine(&layers)?;
    let vertices = work.vertices();
    let normals = work.normals(mesh);
    let joints = work.joints();
    let positions = &work.mesh.positions;
    // 정점마다 옮길 방향과 거리
    let push: Vec<(V, f64)> = each(positions.len(), |v| {
        let p = positions[v];
        let mut n = normals[v];
        let (_, Some(area)) = vertices[v] else {
            return (n, 0.0);
        };
        let mut by = 0.0;
        for layer in &layers {
            if layer.spec.inside != (area == Area::Inside) {
                continue;
            }
            let at = layer.frame.place(p, n, &layer.spec);
            if at.weight > 0.0 {
                n = layer.frame.turned(p, n, layer.spec.depth);
                let raised = matches!(layer.spec.pattern, Pattern::Stamp { raised: true, .. });
                let depth = if raised {
                    layer.spec.depth
                } else {
                    -layer.spec.depth
                };
                by += depth * at.weight * layer.height(p, at);
            }
        }
        if by == 0.0 {
            return (n, 0.0);
        }
        by *= joints(p);
        if by < 0.0 {
            // 얇은 벽이 뚫리거나 지나치게 얇아지지 않게 한다.
            let back = n.map(|v| -v);
            let from = [0, 1, 2].map(|k| p[k] + back[k] * 0.01);
            let wall = probe.exit(from, back, f64::INFINITY).unwrap_or(0.0);
            by = by.max(-DEEPEST * wall);
        }
        (n, by)
    });
    const FAINT_MM: f64 = 0.02;
    if push.iter().all(|(_, by)| by.abs() < FAINT_MM) {
        return Err(failed(
            "고른 면에 문양이 놓일 자리가 없습니다. 겉과 안, 두르기와 덮기를 바꾸거나 띄우는 거리를 줄여 주세요",
        ));
    }
    let moved = work.unfolded(&push);
    work.mesh.positions = moved;
    Ok(Textured {
        mesh: work.mesh,
        parents: work.parents,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block, cup, open_box, self_intersects};

    fn on(pattern: Pattern) -> Texture {
        Texture {
            pattern,
            depth: 1.0,
            inside: false,
            over: false,
            low: 8.0,
            high: 8.0,
        }
    }

    fn comb(angle: f64, wave: f64) -> Pattern<'static> {
        Pattern::Comb {
            angle,
            spacing: 4.0,
            wave,
            wavelength: 30.0,
            loose: 0.0,
        }
    }

    fn stamp(motif: Motif) -> Pattern {
        Pattern::Stamp {
            motif,
            size: 14.0,
            columns: 8,
            rows: 2,
            stagger: true,
            turn: 0.0,
            raised: false,
        }
    }

    const CLOTH: Pattern<'static> = Pattern::Cloth {
        angle: 0.0,
        spacing: 3.0,
        loose: 0.5,
    };

    #[test]
    fn every_pattern_stays_closed_and_near_its_depth() {
        let body = cup(40.0, 90.0, 5.0, 128).unwrap();
        let picture = vec![255; STAMP_PIXELS * STAMP_PIXELS];
        for pattern in [
            comb(0.0, 0.0),
            comb(90.0, 0.0),
            comb(35.0, 3.0),
            CLOTH,
            stamp(Motif::Dot),
            stamp(Motif::Ring),
            stamp(Motif::Square),
            stamp(Motif::Flower),
            stamp(Motif::Leaf),
            stamp(Motif::Image(&picture)),
        ] {
            let out = texture(&body, &Ground::plain(&body), Canvas::Round, &[on(pattern)]).unwrap();
            assert_eq!(out.mesh.validate(), Ok(()), "{pattern:?}");
            assert_eq!(out.parents.len(), out.mesh.indices.len());
            assert!(!self_intersects(&out.mesh).unwrap(), "{pattern:?}");
            let lost = body.volume() - out.mesh.volume();
            assert!(lost > 200.0, "{pattern:?} {lost}");
            // 겉에서 1 mm보다 깊이 들어가지 않고, 띄운 자리는 그대로다.
            for p in &out.mesh.positions {
                let r = p[0].hypot(p[2]);
                assert!(
                    r < 35.1 || r > 38.9 || p[1] < 5.1 || p[1] > 89.9,
                    "{pattern:?} {p:?}"
                );
                if p[1] > 82.5 || p[1] < 7.5 {
                    assert!(r < 35.1 || r > 39.9 || p[1] < 5.1 || p[1] > 89.9, "{p:?}");
                }
            }
        }
    }

    #[test]
    fn grooves_meet_around_the_pot() {
        let body = cup(40.0, 60.0, 5.0, 128).unwrap();
        for angle in [35.0, 60.0, 90.0] {
            let layer = Layer::new(&body, Canvas::Round, on(comb(angle, 3.0))).unwrap();
            for y in [15.0, 30.0, 41.0] {
                let height = |z: f64| {
                    let p = [40.0, y, z];
                    layer.height(p, layer.frame.place(p, [1.0, 0.0, 0.0], &layer.spec))
                };
                assert!((height(1e-7) - height(-1e-7)).abs() < 1e-4, "{angle} {y}");
            }
        }
    }

    #[test]
    fn slabs_take_marks_on_walls_floor_and_top() {
        let open = open_box(90.0, 70.0, 50.0, 5.0).unwrap();
        let hollow = Canvas::Slab {
            lean: 0.0,
            hollow: Some([5.0, 5.0]),
        };
        let walls = texture(&open, &Ground::plain(&open), hollow, &[on(CLOTH)])
            .unwrap()
            .mesh;
        assert_eq!(walls.validate(), Ok(()));
        assert!(open.volume() - walls.volume() > 1000.0);
        assert!(!self_intersects(&walls).unwrap());
        for angle in [0.0, 90.0] {
            for inside in [false, true] {
                let spec = Texture {
                    inside,
                    depth: 1.5,
                    ..on(comb(angle, 0.0))
                };
                let out = texture(&open, &Ground::plain(&open), hollow, &[spec])
                    .unwrap()
                    .mesh;
                assert_eq!(out.validate(), Ok(()));
                assert!(!self_intersects(&out).unwrap(), "{angle} {inside}");
            }
        }
        let floor = Texture {
            inside: true,
            over: true,
            high: 3.0,
            ..on(stamp(Motif::Leaf))
        };
        let floor = texture(&open, &Ground::plain(&open), hollow, &[floor])
            .unwrap()
            .mesh;
        assert_eq!(floor.validate(), Ok(()));
        assert!(open.volume() - floor.volume() > 100.0);
        assert!(floor.positions.iter().all(|p| p[1] > -1e-9));

        let slab = block(100.0, 80.0, 8.0).unwrap();
        let solid = Canvas::Slab {
            lean: 0.0,
            hollow: None,
        };
        let top = Texture {
            over: true,
            ..on(comb(0.0, 0.0))
        };
        let marked = texture(&slab, &Ground::plain(&slab), solid, &[top])
            .unwrap()
            .mesh;
        assert_eq!(marked.validate(), Ok(()));
        for p in &marked.positions {
            let edge = p[0].abs() > 49.9 || p[2].abs() > 39.9;
            assert!(edge || p[1] < 0.1 || p[1] > 6.9, "{p:?}");
        }
        assert!(texture(
            &slab,
            &Ground::plain(&slab),
            solid,
            &[Texture {
                inside: true,
                ..top
            }]
        )
        .is_err());
    }

    #[test]
    fn thin_walls_are_never_pressed_through() {
        let body = cup(40.0, 60.0, 2.0, 128).unwrap();
        let deep = Texture {
            depth: 5.0,
            ..on(stamp(Motif::Dot))
        };
        let out = texture(&body, &Ground::plain(&body), Canvas::Round, &[deep])
            .unwrap()
            .mesh;
        let nearest = out
            .positions
            .iter()
            .filter(|p| p[1] > 9.0 && p[1] < 51.0)
            .map(|p| p[0].hypot(p[2]))
            .filter(|r| *r > 38.05)
            .fold(f64::MAX, f64::min);
        assert!(nearest > 38.7, "{nearest}");
    }

    #[test]
    fn hopeless_detail_and_missing_room_are_refused() {
        let body = cup(200.0, 400.0, 8.0, 128).unwrap();
        let fine = Pattern::Cloth {
            angle: 0.0,
            spacing: 1.0,
            loose: 0.0,
        };
        assert!(texture(&body, &Ground::plain(&body), Canvas::Round, &[on(fine)]).is_err());
        let squeezed = Texture {
            low: 300.0,
            high: 200.0,
            ..on(CLOTH)
        };
        assert!(texture(&body, &Ground::plain(&body), Canvas::Round, &[squeezed]).is_err());
    }
}
