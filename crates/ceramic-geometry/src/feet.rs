//! 기물 밑에 붙이는 굽과 다리. 윗면은 밑면의 굴곡을 그대로 따라간다.
//!
//! 기물의 바닥이 y=0이고 땅은 y=-height다.

use crate::boolean::{boolean, BooleanOp};
use crate::loft::{fan, loft_between, loft_ring};
use crate::plan::{unformable, Contour, MIN_RADIUS_MM, P};
use crate::unfold::{Outline, Piece, Seam};
use crate::{positive, GeometryError, Plan, Tray, TriangleMesh};
use std::f64::consts::{FRAC_PI_2, PI};

type V = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Notches {
    pub count: u32,
    pub width: f64,
    /// 땅에서 잰 높이
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegShape {
    /// 둥근 기둥
    Round,
    /// 납작한 판. 둘레를 따라 놓인다.
    Slab,
    /// 눌러 붙인 공
    Ball,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FeetForm {
    /// 둘레를 따라 두른 띠
    Ring {
        width: f64,
        notches: Option<Notches>,
    },
    Legs {
        shape: LegShape,
        count: u32,
        /// 기물에 붙는 쪽의 굵기나 폭
        width: f64,
        /// 땅에 닿는 쪽의 굵기나 폭. 공에는 쓰지 않는다.
        tip: f64,
        /// 판의 두께
        thickness: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Feet {
    pub form: FeetForm,
    pub height: f64,
    /// 바닥 둘레에서 안으로 들인 거리. 음수면 밖으로 내민다.
    pub inset: f64,
    /// 아래로 갈수록 바깥으로 벌어지는 각도(도)
    pub lean_deg: f64,
    /// 기물과 만나는 자리를 둥글리는 반지름
    pub flare: f64,
    /// 다리와 따낸 자리를 둘레를 따라 돌리는 각도(도)
    pub turn_deg: f64,
}

/// `(x, z)` 위에 있는 밑면의 높이와, 그 속으로 묻을 깊이. 밑면이 없으면 `None`.
pub type Underside<'a> = dyn Fn(f64, f64) -> Option<(f64, f64)> + 'a;

/// 벽과 만나는 가장자리가 종이처럼 얇아지지 않게 남기는 각도
const EDGE_ANGLE: f64 = 12.0;
/// 곧은 변을 나누는 길이. 밑면이 휘어 있어도 따라가게 한다.
const STEP_MM: f64 = 5.0;
/// 이가 나가지 않게 접는 땅 쪽 모서리
const BEVEL_MM: f64 = 1.0;
const QUARTER: usize = 12;
const LEVELS: usize = 12;
/// 공의 높이가 다리 높이보다 이만큼 크다. 위아래가 눌려 평평해진다.
const BALL: f64 = 1.25;

/// 닫힌 둘레를 길이로 읽는다.
struct Loop {
    points: Vec<P>,
    far: Vec<f64>,
}

impl Loop {
    fn new(mut points: Vec<P>) -> Self {
        points.push(points[0]);
        let mut far = vec![0.0];
        for w in points.windows(2) {
            far.push(far[far.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        Self { points, far }
    }

    fn total(&self) -> f64 {
        self.far[self.far.len() - 1]
    }

    fn at(&self, far: f64) -> P {
        let far = far.rem_euclid(self.total());
        let i = self.far.partition_point(|&f| f <= far);
        let i = i.clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let t = (far - self.far[i - 1]) / (self.far[i] - self.far[i - 1]).max(1e-12);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }

    /// 자리와 바깥쪽 방향. 모서리에서는 양쪽 변의 가운데를 향한다.
    fn facing(&self, far: f64) -> (P, P) {
        let near = (self.total() / 100.0).min(2.0);
        let (a, b) = (self.at(far - near), self.at(far + near));
        let along = [b[0] - a[0], b[1] - a[1]];
        let long = along[0].hypot(along[1]).max(1e-12);
        (self.at(far), [along[1] / long, -along[0] / long])
    }

    /// 앞쪽 한가운데
    fn front(&self) -> f64 {
        let (lo, hi) = self
            .points
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                (lo.min(p[0]), hi.max(p[0]))
            });
        let middle = (lo + hi) / 2.0;
        let crossings = self.points.windows(2).enumerate().filter_map(|(i, w)| {
            let t = (middle - w[0][0]) / (w[1][0] - w[0][0]);
            (0.0..=1.0).contains(&t).then(|| {
                let far = self.far[i] + (self.far[i + 1] - self.far[i]) * t;
                (w[0][1] + (w[1][1] - w[0][1]) * t, far)
            })
        });
        crossings
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0.0, |(_, far)| far)
    }
}

/// 기물과 만나는 자리에서 `[퍼진 폭, 밑면에서 내려온 거리]`. 아래로 갈수록 폭이 0에 가까워진다.
fn fillet(flare: f64) -> Vec<P> {
    if flare <= 0.0 {
        return Vec::new();
    }
    let count = (flare * 2.0).round().clamp(4.0, 12.0) as usize;
    let first = EDGE_ANGLE.to_radians();
    (0..=count)
        .map(|i| {
            let angle = first + (FRAC_PI_2 - first) * i as f64 / count as f64;
            [flare * (1.0 - angle.sin()), flare * (1.0 - angle.cos())]
        })
        .collect()
}

impl Plan {
    /// 모든 치수를 `k`배 한 것.
    pub fn scaled(&self, k: f64) -> Self {
        match *self {
            Self::Polygon {
                sides,
                diameter,
                corner,
            } => Self::Polygon {
                sides,
                diameter: diameter * k,
                corner: corner * k,
            },
            Self::Rectangle {
                width,
                depth,
                corner,
            } => Self::Rectangle {
                width: width * k,
                depth: depth * k,
                corner: corner * k,
            },
            Self::Ellipse { width, depth } => Self::Ellipse {
                width: width * k,
                depth: depth * k,
            },
            Self::Drawn {
                ref outline,
                corner,
            } => Self::Drawn {
                outline: outline.iter().map(|p| p.map(|v| v * k)).collect(),
                corner: corner * k,
            },
        }
    }

    /// 둘레를 `d`만큼 바깥으로 옮긴 같은 종류의 모양.
    pub fn grown(&self, d: f64) -> Result<Self, GeometryError> {
        let round = |corner: f64| {
            if corner > 0.0 {
                (corner + d).max(MIN_RADIUS_MM)
            } else {
                0.0
            }
        };
        Ok(match *self {
            Self::Polygon {
                sides,
                diameter,
                corner,
            } => Self::Polygon {
                sides,
                diameter: diameter + 2.0 * d,
                corner: round(corner),
            },
            Self::Rectangle {
                width,
                depth,
                corner,
            } => Self::Rectangle {
                width: width + 2.0 * d,
                depth: depth + 2.0 * d,
                corner: round(corner),
            },
            Self::Ellipse { width, depth } => Self::Ellipse {
                width: width + 2.0 * d,
                depth: depth + 2.0 * d,
            },
            Self::Drawn { corner, .. } => match self.contour()? {
                Contour::Corners(corners) => Self::Drawn {
                    outline: corners
                        .iter()
                        .map(|c| c.moved(d))
                        .map(|[x, y]| [x, -y])
                        .collect(),
                    corner: round(corner),
                },
                Contour::Ellipse(_) => unreachable!("직접 그린 윤곽은 모서리로 이루어진다"),
            },
        })
    }
}

impl Feet {
    fn check(&self) -> Result<(), GeometryError> {
        positive(self.height, "굽 높이")?;
        if !(self.flare.is_finite() && self.flare >= 0.0) {
            return Err(GeometryError::InvalidDimension("붙는 자리 퍼짐"));
        }
        if !(self.inset.is_finite() && self.turn_deg.is_finite() && self.lean_deg.abs() < 80.0) {
            return Err(GeometryError::InvalidDimension("굽 자리"));
        }
        match self.form {
            FeetForm::Ring { width, notches } => {
                positive(width, "굽 폭")?;
                if let Some(notches) = notches {
                    positive(notches.width, "따낸 폭")?;
                    positive(notches.height, "따낸 높이")?;
                    if notches.height > self.height - 1.0 {
                        return Err(unformable(format!(
                            "따낸 높이가 굽 높이에 비해 큽니다. {:.1} mm까지 따낼 수 있습니다",
                            (self.height - 1.0).max(0.0)
                        )));
                    }
                }
                Ok(())
            }
            FeetForm::Legs {
                width,
                tip,
                thickness,
                ..
            } => {
                positive(width, "다리 굵기")?;
                positive(tip, "다리 끝 굵기")?;
                positive(thickness, "다리 두께")
            }
        }
    }

    /// `base`는 기물 바닥의 둘레. `under`가 없으면 평평한 바닥으로 본다.
    pub fn mesh(
        &self,
        base: &Plan,
        under: Option<&Underside>,
    ) -> Result<TriangleMesh, GeometryError> {
        self.check()?;
        let contour = base.contour()?;
        // 둥글린 자리가 바닥 밖으로 나가면 들어갈 만큼만 퍼지게 한다.
        let widest = self.flare.min(0.6 * self.height);
        for share in [1.0, 0.6, 0.3, 0.0] {
            let flare = widest * share;
            let made = match self.form {
                FeetForm::Ring { width, notches } => {
                    self.ring(&contour, width, notches, flare, under)?
                }
                FeetForm::Legs { .. } => self.legs(&contour, flare, under)?,
            };
            if let Some(mesh) = made {
                return Ok(mesh);
            }
            if widest == 0.0 {
                break;
            }
        }
        Err(unformable(match self.form {
            FeetForm::Ring { .. } => {
                "굽이 기물 바닥 밖으로 나갑니다. 안으로 들인 거리를 늘리거나 폭을 줄여 주세요"
            }
            FeetForm::Legs { .. } => {
                "다리가 기물 바닥 밖으로 나갑니다. 안으로 들인 거리를 늘리거나 굵기를 줄여 주세요"
            }
        }))
    }

    /// 땅에 닿을 때까지 바깥으로 벌어진 거리
    fn spread(&self) -> f64 {
        self.lean_deg.to_radians().tan() * self.height
    }

    fn ring(
        &self,
        contour: &Contour,
        width: f64,
        notches: Option<Notches>,
        flare: f64,
        under: Option<&Underside>,
    ) -> Result<Option<TriangleMesh>, GeometryError> {
        let narrow = || {
            unformable("기물 바닥이 좁아 굽이 들어가지 않습니다. 폭이나 들인 거리를 줄여 주세요")
        };
        let half = width / 2.0;
        let middle = -self.inset - half;
        let center = contour.ring(middle).ok_or_else(narrow)?;
        let n = center.len();
        // 고리마다 같은 수로 나눠야 그대로 이어진다.
        let parts: Vec<usize> = (0..n)
            .map(|i| {
                let (a, b) = (center[i], center[(i + 1) % n]);
                ((b[0] - a[0]).hypot(b[1] - a[1]) / STEP_MM).ceil().max(1.0) as usize
            })
            .collect();
        let parts = &parts;
        let at = |d: f64| -> Result<Vec<P>, GeometryError> {
            let ring = contour.ring(d).ok_or_else(narrow)?;
            Ok((0..n)
                .flat_map(|i| {
                    let (a, b) = (ring[i], ring[(i + 1) % n]);
                    (0..parts[i]).map(move |k| {
                        let t = k as f64 / parts[i] as f64;
                        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                    })
                })
                .collect())
        };
        let joint = fillet(flare);
        let bevel = BEVEL_MM.min(width / 5.0).min(self.height / 5.0);
        // 한쪽 옆면을 위에서 아래로
        let side = |sign: f64| -> Result<Option<Vec<Vec<V>>>, GeometryError> {
            let mut rings = Vec::new();
            let first = joint.first().map_or(0.0, |j| j[0]);
            let mut hang = |grow: f64, drop: Option<f64>| -> Result<bool, GeometryError> {
                let Some(ring) = hung(at(middle + sign * (half + grow))?, drop, under) else {
                    return Ok(false);
                };
                rings.push(ring);
                Ok(true)
            };
            if !hang(first, None)? {
                return Ok(None);
            }
            for &[grow, drop] in &joint {
                if !hang(grow, Some(drop))? {
                    return Ok(None);
                }
            }
            let spread = self.spread();
            for (inward, up) in [(0.0, bevel), (bevel, 0.0)] {
                let d = middle + sign * (half - inward) + spread * (1.0 - up / self.height);
                let ring = at(d)?;
                rings.push(
                    ring.into_iter()
                        .map(|[x, y]| [x, up - self.height, -y])
                        .collect(),
                );
            }
            Ok(Some(rings))
        };
        let (Some(outer), Some(mut inner)) = (side(1.0)?, side(-1.0)?) else {
            return Ok(None);
        };
        inner.reverse();
        let mut mesh = outward(loft_ring(&[outer, inner].concat()));
        if let Some(notches) = notches.filter(|n| n.count > 0) {
            for cut in self.cutters(contour, middle, width, flare, notches)? {
                mesh = boolean(&mesh, &cut, BooleanOp::Difference, false)?;
            }
        }
        Ok(Some(mesh))
    }

    /// 굽에서 따낼 자리마다 놓은, 위가 둥근 토막
    fn cutters(
        &self,
        contour: &Contour,
        middle: f64,
        width: f64,
        flare: f64,
        notches: Notches,
    ) -> Result<Vec<TriangleMesh>, GeometryError> {
        let ground = contour
            .ring(middle + self.spread() / 2.0)
            .ok_or_else(|| unformable("기물 바닥이 좁아 굽이 들어가지 않습니다"))?;
        let corners = corner_marks(contour);
        let around = Loop::new(ground);
        let share = around.total() / f64::from(notches.count);
        if notches.width > share - 3.0 {
            return Err(unformable(format!(
                "따낸 자리가 이어져 굽이 남지 않습니다. 폭을 {:.1} mm까지 줄이거나 개수를 줄여 주세요",
                (share - 3.0).max(0.0)
            )));
        }
        let half = notches.width / 2.0;
        let arch = half.min(notches.height);
        let mut outline = vec![[-half, -1.0]];
        outline.push([half, -1.0]);
        for i in 0..=2 * QUARTER {
            let (s, c) = (PI * i as f64 / (2 * QUARTER) as f64).sin_cos();
            outline.push([half * c, notches.height - arch + arch * s]);
        }
        let reach = width / 2.0 + self.spread().abs() / 2.0 + flare + 1.0;
        let cap = crate::polygon::triangulate(&outline)?;
        Ok(self
            .marks(&around, corners.as_deref(), notches.count, true)
            .into_iter()
            .map(|far| {
                let (at, out) = around.facing(far);
                let along = [-out[1], out[0]];
                let slab = [-reach, reach].map(|o| {
                    outline
                        .iter()
                        .map(|&[u, y]| {
                            let p = [0, 1].map(|k| at[k] + along[k] * u + out[k] * o);
                            [p[0], y - self.height, -p[1]]
                        })
                        .collect::<Vec<V>>()
                });
                outward(loft_between(&slab, [&cap, &cap]))
            })
            .collect())
    }

    /// 둘레에 고르게 놓은 자리. 모서리 수와 같으면 모서리나 변의 가운데에 맞춘다.
    fn marks(&self, around: &Loop, corners: Option<&[usize]>, count: u32, sides: bool) -> Vec<f64> {
        let total = around.total();
        let turn = self.turn_deg / 360.0 * total;
        if let Some(corners) = corners.filter(|c| c.len() == count as usize) {
            let at: Vec<f64> = corners.iter().map(|&i| around.far[i]).collect();
            return (0..at.len())
                .map(|i| {
                    let next = at[(i + 1) % at.len()] + if i + 1 == at.len() { total } else { 0.0 };
                    turn + if sides { (at[i] + next) / 2.0 } else { at[i] }
                })
                .collect();
        }
        // 둘뿐이면 좌우에 놓는다. 앞뒤로 두면 옆으로 넘어지기 쉽다.
        let start = around.front()
            + if count == 2 && !sides {
                total / 4.0
            } else {
                0.0
            };
        (0..count)
            .map(|i| start + turn + total * f64::from(i) / f64::from(count))
            .collect()
    }

    fn legs(
        &self,
        contour: &Contour,
        flare: f64,
        under: Option<&Underside>,
    ) -> Result<Option<TriangleMesh>, GeometryError> {
        let FeetForm::Legs {
            shape,
            count,
            width,
            tip,
            thickness,
        } = self.form
        else {
            unreachable!("다리만 부른다")
        };
        let flat = shape == LegShape::Slab;
        let deep = if flat { thickness } else { width };
        let ring = contour
            .ring(-self.inset - deep / 2.0)
            .ok_or_else(|| unformable("기물 바닥이 좁아 다리가 들어가지 않습니다"))?;
        let corners = corner_marks(contour);
        let around = Loop::new(ring);
        let spots: Vec<(P, P)> = self
            .marks(&around, corners.as_deref(), count, flat)
            .into_iter()
            .map(|far| around.facing(far))
            .collect();
        let apart = (0..spots.len())
            .flat_map(|i| (0..i).map(move |j| (i, j)))
            .map(|(i, j)| {
                let (a, b) = (spots[i].0, spots[j].0);
                (a[0] - b[0]).hypot(a[1] - b[1])
            })
            .fold(f64::MAX, f64::min);
        let widest = if shape == LegShape::Ball {
            width
        } else {
            width.max(tip)
        };
        if apart < widest {
            return Err(unformable(
                "다리가 서로 겹칩니다. 개수나 굵기를 줄여 주세요",
            ));
        }
        let mut all = TriangleMesh::default();
        for (at, out) in spots {
            let Some(leg) = self.leg(at, out, flare, under) else {
                return Ok(None);
            };
            if apart > widest + 2.0 * flare {
                all.append(&leg);
            } else if all.indices.is_empty() {
                all = leg;
            } else {
                all = boolean(&all, &leg, BooleanOp::Union, false)?;
            }
        }
        Ok(Some(all))
    }

    fn leg(&self, at: P, out: P, flare: f64, under: Option<&Underside>) -> Option<TriangleMesh> {
        let FeetForm::Legs {
            shape,
            width,
            tip,
            thickness,
            ..
        } = self.form
        else {
            unreachable!("다리만 부른다")
        };
        // 위에서 `s`(0–1)만큼 내려온 곳의 `[둘레 방향, 안팎 방향]` 절반 크기
        let half = |s: f64| match shape {
            LegShape::Round => [(width + (tip - width) * s) / 2.0; 2],
            LegShape::Slab => [(width + (tip - width) * s) / 2.0, thickness / 2.0],
            LegShape::Ball => [width / 2.0 * (1.0 - ((2.0 * s - 1.0) / BALL).powi(2)).sqrt(); 2],
        };
        let along = [-out[1], out[0]];
        let section = |[a, b]: P, grow: f64, shift: f64| -> Vec<P> {
            let corner = if shape == LegShape::Slab {
                (0.35 * b).min(2.0).min(a)
            } else {
                a
            } + grow;
            let (a, b) = (a + grow, b + grow);
            (0..4 * QUARTER)
                .map(|i| {
                    // 반 칸씩 비켜 놓아 이웃한 모서리의 점이 겹치지 않는다.
                    let angle = FRAC_PI_2 * (i as f64 + 0.5) / QUARTER as f64;
                    let (s, c) = angle.sin_cos();
                    let quarter = i / QUARTER;
                    let u = if quarter == 0 || quarter == 3 {
                        1.0
                    } else {
                        -1.0
                    };
                    let v = if quarter < 2 { 1.0 } else { -1.0 };
                    let u = u * (a - corner) + corner * c;
                    let v = v * (b - corner) + corner * s + shift;
                    [0, 1].map(|k| at[k] + along[k] * u + out[k] * v)
                })
                .collect()
        };
        let joint = fillet(flare);
        let first = joint.first().map_or(0.0, |j| j[0]);
        let mut rings = vec![hung(section(half(0.0), first, 0.0), None, under)?];
        for &[grow, drop] in &joint {
            rings.push(hung(section(half(0.0), grow, 0.0), Some(drop), under)?);
        }
        let top: Vec<f64> = match joint.last() {
            Some(_) => rings[rings.len() - 1].iter().map(|p| p[1]).collect(),
            None => hung(section(half(0.0), 0.0, 0.0), Some(0.0), under)?
                .iter()
                .map(|p| p[1])
                .collect(),
        };
        let end = half(1.0);
        let bevel = BEVEL_MM
            .min(end[0].min(end[1]) / 3.0)
            .min(self.height / 6.0);
        let mut down = |s: f64, grow: f64, sink: f64| {
            let ring = section(half(s), grow, self.spread() * s);
            rings.push(
                ring.iter()
                    .zip(&top)
                    .map(|(&[x, y], top)| {
                        let floor = bevel - self.height;
                        [x, top + (floor - top) * s - sink, -y]
                    })
                    .collect(),
            );
        };
        let levels = if shape == LegShape::Ball { LEVELS } else { 4 };
        for i in 1..=levels {
            down(i as f64 / levels as f64, 0.0, 0.0);
        }
        down(1.0, -bevel, bevel);
        let cap = fan(4 * QUARTER as u32);
        Some(outward(loft_between(&rings, [&cap, &cap])))
    }

    /// 판으로 만드는 굽과 다리를 재단할 조각으로 펼친다.
    pub fn unfold(&self, base: &Plan, seam: Seam) -> Result<Vec<Piece>, GeometryError> {
        self.check()?;
        match self.form {
            FeetForm::Ring { width, notches } => {
                // 뒤집어 놓으면 바닥이 없는 판 기물의 벽과 같다.
                let wall = Tray {
                    plan: base.grown(self.spread() - self.inset)?,
                    height: self.height,
                    lean_deg: self.lean_deg,
                    wall: width * self.lean_deg.to_radians().cos(),
                    floor: 0.01,
                    lip: 0.0,
                    fillet: 0.0,
                    edge: 0.0,
                    dividers: None,
                };
                let mut pieces = wall.unfold(seam)?;
                pieces.remove(0);
                for piece in &mut pieces {
                    piece.name = "굽".into();
                    if let Some(cut) = notches {
                        let note = format!(
                            "붙인 뒤 {}곳을 폭 {:.1} mm, 높이 {:.1} mm로 따내기",
                            cut.count, cut.width, cut.height
                        );
                        piece.note = Some(match piece.note.take() {
                            Some(old) => format!("{old}. {note}"),
                            None => note,
                        });
                    }
                }
                Ok(pieces)
            }
            FeetForm::Legs {
                shape: LegShape::Slab,
                count,
                width,
                tip,
                thickness,
            } => {
                let long = self.height / self.lean_deg.to_radians().cos();
                let (a, b) = (width / 2.0, tip / 2.0);
                let outline = vec![[-a, 0.0], [a, 0.0], [b, long], [-b, long]];
                Ok(vec![Piece::new(
                    "다리",
                    count,
                    Outline::Polygon(outline),
                    thickness,
                )])
            }
            FeetForm::Legs { .. } => Err(unformable(
                "둥근 다리는 손으로 빚어 붙이므로 재단하지 않습니다",
            )),
        }
    }

    /// 모든 치수를 `k`배 한 것.
    pub fn scaled(&self, k: f64) -> Self {
        Self {
            form: match self.form {
                FeetForm::Ring { width, notches } => FeetForm::Ring {
                    width: width * k,
                    notches: notches.map(|n| Notches {
                        width: n.width * k,
                        height: n.height * k,
                        ..n
                    }),
                },
                FeetForm::Legs {
                    shape,
                    count,
                    width,
                    tip,
                    thickness,
                } => FeetForm::Legs {
                    shape,
                    count,
                    width: width * k,
                    tip: tip * k,
                    thickness: thickness * k,
                },
            },
            height: self.height * k,
            inset: self.inset * k,
            flare: self.flare * k,
            ..*self
        }
    }
}

/// 고리의 점마다 밑면에서 `drop`만큼 내려온 자리. `drop`이 없으면 흙 속으로 묻는다.
fn hung(ring: Vec<P>, drop: Option<f64>, under: Option<&Underside>) -> Option<Vec<V>> {
    ring.into_iter()
        .map(|[x, y]| {
            let (level, sink) = match under {
                Some(under) => under(x, -y)?,
                None => (0.0, 0.0),
            };
            Some([x, drop.map_or(level + sink, |drop| level - drop), -y])
        })
        .collect()
}

/// 고리에서 모서리마다 한가운데 점의 번호. 모서리가 없으면 `None`.
fn corner_marks(contour: &Contour) -> Option<Vec<usize>> {
    let Contour::Corners(corners) = contour else {
        return None;
    };
    let mut from = 0;
    Some(
        corners
            .iter()
            .map(|corner| {
                let at = from + corner.steps() / 2;
                from += corner.steps() + 1;
                at
            })
            .collect(),
    )
}

fn outward(mut mesh: TriangleMesh) -> TriangleMesh {
    if mesh.volume() < 0.0 {
        mesh.indices.iter_mut().for_each(|t| t.swap(1, 2));
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::self_intersects;

    fn plans() -> Vec<Plan> {
        vec![
            Plan::Ellipse {
                width: 90.0,
                depth: 90.0,
            },
            Plan::Ellipse {
                width: 160.0,
                depth: 90.0,
            },
            Plan::Rectangle {
                width: 140.0,
                depth: 90.0,
                corner: 0.0,
            },
            Plan::Rectangle {
                width: 140.0,
                depth: 90.0,
                corner: 20.0,
            },
            Plan::Polygon {
                sides: 6,
                diameter: 100.0,
                corner: 0.0,
            },
            Plan::Drawn {
                outline: vec![
                    [0., 0.],
                    [120., 0.],
                    [120., 50.],
                    [60., 50.],
                    [60., 110.],
                    [0., 110.],
                ],
                corner: 6.0,
            },
        ]
    }

    fn feet(form: FeetForm, lean_deg: f64) -> Feet {
        Feet {
            form,
            height: 14.0,
            inset: 5.0,
            lean_deg,
            flare: 3.0,
            turn_deg: 0.0,
        }
    }

    fn legs(shape: LegShape, count: u32) -> FeetForm {
        FeetForm::Legs {
            shape,
            count,
            width: 16.0,
            tip: 10.0,
            thickness: 8.0,
        }
    }

    #[test]
    fn every_foot_is_closed_and_stands_level() {
        let cut = Notches {
            count: 4,
            width: 20.0,
            height: 8.0,
        };
        let ring = |notches| FeetForm::Ring {
            width: 7.0,
            notches,
        };
        for (i, plan) in plans().iter().enumerate() {
            for form in [
                ring(None),
                ring(Some(cut)),
                legs(LegShape::Round, 3),
                legs(LegShape::Round, 4),
                legs(LegShape::Slab, 4),
                legs(LegShape::Ball, 5),
            ] {
                for lean in [-10.0, 0.0, 15.0] {
                    let case = format!("{i} {form:?} {lean}");
                    let mesh = feet(form, lean)
                        .mesh(plan, None)
                        .unwrap_or_else(|e| panic!("{case}: {e}"));
                    assert_eq!(mesh.validate(), Ok(()), "{case}");
                    assert!(!self_intersects(&mesh).unwrap(), "{case}");
                    let (lo, hi) = mesh.bounds().unwrap();
                    assert!((lo[1] + 14.0).abs() < 1e-6 && hi[1].abs() < 1e-6, "{case}");
                    let count = match form {
                        FeetForm::Ring { .. } => 1,
                        FeetForm::Legs { count, .. } => count as usize,
                    };
                    assert_eq!(mesh.shell_volumes().len(), count, "{case}");
                }
            }
        }
    }

    #[test]
    fn four_legs_stand_in_the_corners_of_a_square() {
        let plan = Plan::Rectangle {
            width: 140.0,
            depth: 90.0,
            corner: 0.0,
        };
        let mesh = feet(legs(LegShape::Round, 4), 0.0)
            .mesh(&plan, None)
            .unwrap();
        for leg in mesh.shells() {
            let (lo, hi) = leg.bounds().unwrap();
            let far = |axis: usize| lo[axis].abs().max(hi[axis].abs());
            // 퍼진 자리까지 양쪽 변에서 고르게 들어온다.
            assert!((70.0 - far(0) - (45.0 - far(2))).abs() < 0.1);
        }
    }

    #[test]
    fn tops_follow_a_rounded_bottom() {
        let bowl = |x: f64, z: f64| Some(((x * x + z * z) / 200.0, 1.0));
        let plan = Plan::Ellipse {
            width: 70.0,
            depth: 70.0,
        };
        let mesh = feet(legs(LegShape::Round, 3), 10.0)
            .mesh(&plan, Some(&bowl))
            .unwrap();
        assert_eq!(mesh.validate(), Ok(()));
        let (lo, hi) = mesh.bounds().unwrap();
        assert!((lo[1] + 14.0).abs() < 1e-6);
        assert!(hi[1] > 4.0 && hi[1] < 9.0, "{hi:?}");
    }

    #[test]
    fn feet_that_do_not_fit_are_refused() {
        let plan = &plans()[0];
        let small = |x: f64, z: f64| (x.hypot(z) < 30.0).then_some((0.0, 1.0));
        let ring = FeetForm::Ring {
            width: 7.0,
            notches: None,
        };
        assert!(feet(ring, 0.0).mesh(plan, Some(&small)).is_err());
        assert!(feet(legs(LegShape::Round, 20), 0.0)
            .mesh(plan, None)
            .is_err());
        let wide = FeetForm::Ring {
            width: 50.0,
            notches: None,
        };
        assert!(feet(wide, 0.0).mesh(plan, None).is_err());
        let cut = FeetForm::Ring {
            width: 7.0,
            notches: Some(Notches {
                count: 3,
                width: 20.0,
                height: 14.0,
            }),
        };
        assert!(feet(cut, 0.0).mesh(plan, None).is_err());
    }

    #[test]
    fn slab_feet_unfold_and_modelled_legs_do_not() {
        let round = &plans()[0];
        let ring = FeetForm::Ring {
            width: 6.0,
            notches: None,
        };
        let pieces = feet(ring, 0.0).unfold(round, Seam::Butt).unwrap();
        let [w, h] = pieces[0].outline.bounds().1;
        // 두께 가운데의 둘레
        assert!((w - PI * (90.0 - 10.0 - 6.0)).abs() < 1.0, "{w}");
        assert!((h - 14.0).abs() < 0.1, "{h}");
        assert!(feet(legs(LegShape::Slab, 4), 10.0)
            .unfold(round, Seam::Butt)
            .is_ok());
        assert!(feet(legs(LegShape::Ball, 3), 0.0)
            .unfold(round, Seam::Butt)
            .is_err());
    }
}
