//! 위에서 본 기물의 둘레. 바깥이나 안으로 고르게 옮겨도 점의 개수와 순서가 같아 층끼리 그대로 이어진다.

use crate::polygon::{is_simple, signed_area};
use crate::{positive, GeometryError};
use std::f64::consts::{PI, TAU};

/// `[x, -z]`. 위에서 볼 때 반시계로 돈다.
pub(crate) type P = [f64; 2];

pub(crate) const ELLIPSE_POINTS: usize = 128;
/// 모서리를 둥글리는 한 단계의 각도.
const ARC_STEP: f64 = PI / 36.0;
/// 안으로 옮겨 반지름이 사라진 모서리에도 남기는 둥글기. 점이 한곳에 겹치지 않게 한다.
pub(crate) const MIN_RADIUS_MM: f64 = 0.3;

#[derive(Debug, Clone, PartialEq)]
pub enum Plan {
    /// 정다각형. `diameter`는 가운데에서 변까지 잰 거리의 두 배이고 한 변이 앞을 본다.
    Polygon {
        sides: u32,
        diameter: f64,
        corner: f64,
    },
    Rectangle {
        width: f64,
        depth: f64,
        corner: f64,
    },
    Ellipse {
        width: f64,
        depth: f64,
    },
    /// 직접 그린 `[x, z]` 윤곽. `corner`가 들어가지 않는 모서리는 들어가는 만큼만 둥글린다.
    Drawn {
        outline: Vec<[f64; 2]>,
        corner: f64,
    },
}

pub(crate) fn unformable(reason: impl Into<String>) -> GeometryError {
    GeometryError::Unformable(reason.into())
}

pub(crate) struct Corner {
    pub at: P,
    /// 앞뒤 변의 바깥쪽 방향
    pub normals: [P; 2],
    /// 도는 각도. 볼록하면 양수다.
    pub turn: f64,
    pub radius: f64,
}

pub(crate) enum Contour {
    Corners(Vec<Corner>),
    Ellipse([f64; 2]),
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

impl Corner {
    /// 양쪽 변을 `d`만큼 바깥으로 옮겼을 때 만나는 점.
    pub fn moved(&self, d: f64) -> P {
        let [a, b] = self.normals;
        let k = d / (1.0 + dot(a, b));
        [0, 1].map(|i| self.at[i] + (a[i] + b[i]) * k)
    }

    pub fn radius_at(&self, d: f64) -> f64 {
        if self.radius == 0.0 {
            0.0
        } else {
            (self.radius + d * self.turn.signum()).max(MIN_RADIUS_MM)
        }
    }

    /// 꼭짓점에서 둥근 부분이 끝나는 곳까지의 거리.
    fn reach(&self, radius: f64) -> f64 {
        radius * (self.turn.abs() / 2.0).tan()
    }

    fn arc(&self, d: f64, out: &mut Vec<P>) {
        let radius = self.radius_at(d);
        if radius == 0.0 {
            out.push(self.moved(d));
            return;
        }
        let side = self.turn.signum();
        let center = self.moved(d - side * radius);
        let steps = self.steps();
        let n = self.normals[0];
        for i in 0..=steps {
            let (s, c) = (self.turn * i as f64 / steps as f64).sin_cos();
            let m = [n[0] * c - n[1] * s, n[0] * s + n[1] * c];
            out.push([0, 1].map(|k| center[k] + side * radius * m[k]));
        }
    }

    /// `d`만큼 옮긴 둘레의 둥근 부분에서 처음(0)과 끝(1) 사이의 자리.
    pub fn on_arc(&self, d: f64, part: f64) -> P {
        let radius = self.radius_at(d);
        let side = self.turn.signum();
        let center = self.moved(d - side * radius);
        let n = self.normals[0];
        let (s, c) = (self.turn * part).sin_cos();
        let m = [n[0] * c - n[1] * s, n[0] * s + n[1] * c];
        [0, 1].map(|k| center[k] + side * radius * m[k])
    }

    pub fn steps(&self) -> usize {
        if self.radius == 0.0 {
            0
        } else {
            ((self.turn.abs() / ARC_STEP).ceil() as usize).max(1)
        }
    }
}

impl Plan {
    pub(crate) fn contour(&self) -> Result<Contour, GeometryError> {
        let (points, corner): (Vec<P>, f64) = match *self {
            Self::Ellipse { width, depth } => {
                positive(width, "너비")?;
                positive(depth, "깊이")?;
                return Ok(Contour::Ellipse([width / 2.0, depth / 2.0]));
            }
            Self::Rectangle {
                width,
                depth,
                corner,
            } => {
                positive(width, "너비")?;
                positive(depth, "깊이")?;
                let (x, y) = (width / 2.0, depth / 2.0);
                (vec![[-x, -y], [x, -y], [x, y], [-x, y]], corner)
            }
            Self::Polygon {
                sides,
                diameter,
                corner,
            } => {
                positive(diameter, "지름")?;
                if !(3..=64).contains(&sides) {
                    return Err(GeometryError::InvalidDimension("면 수"));
                }
                let half = PI / sides as f64;
                let far = diameter / 2.0 / half.cos();
                let points = (0..sides)
                    .map(|i| {
                        let (s, c) = (-PI / 2.0 + half + TAU * i as f64 / sides as f64).sin_cos();
                        [far * c, far * s]
                    })
                    .collect();
                (points, corner)
            }
            Self::Drawn {
                ref outline,
                corner,
            } => {
                if outline.iter().flatten().any(|v| !v.is_finite()) {
                    return Err(GeometryError::InvalidProfile("유한하지 않은 좌표"));
                }
                let mut points: Vec<P> = outline.iter().map(|&[x, z]| [x, -z]).collect();
                if !is_simple(&points) {
                    return Err(unformable("바닥 윤곽선이 서로 겹치거나 닿습니다"));
                }
                if signed_area(&points) < 0.0 {
                    points.reverse();
                }
                (points, corner)
            }
        };
        if !(corner.is_finite() && corner >= 0.0) {
            return Err(GeometryError::InvalidDimension("모서리 둥글기"));
        }
        let n = points.len();
        let edge = |i: usize| {
            let (a, b) = (points[i % n], points[(i + 1) % n]);
            let along = [b[0] - a[0], b[1] - a[1]];
            let length = dot(along, along).sqrt();
            ([along[1] / length, -along[0] / length], length)
        };
        let limit = |turn: f64, room: f64| room / (turn.abs() / 2.0).tan();
        let drawn = matches!(self, Self::Drawn { .. });
        let corners = (0..n)
            .map(|i| {
                let ((a, before), (b, after)) = (edge(i + n - 1), edge(i));
                let turn = (a[0] * b[1] - a[1] * b[0]).atan2(dot(a, b));
                let most = limit(turn, before.min(after) / 2.0);
                let radius = if turn.abs() < 1e-3 {
                    0.0
                } else if drawn {
                    corner.min(most * 0.98)
                } else if corner > most + 1e-9 {
                    return Err(unformable(format!(
                        "모서리 둥글기가 너무 큽니다. 이 크기에서는 {:.1} mm까지 둥글릴 수 있습니다",
                        (most * 10.0).floor() / 10.0
                    )));
                } else {
                    // 둥근 끝끼리 딱 붙으면 점이 겹치므로 눈에 띄지 않을 만큼 띄운다.
                    corner.min(most - 0.01)
                };
                Ok(Corner {
                    at: points[i],
                    normals: [a, b],
                    turn,
                    radius,
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Contour::Corners(corners))
    }
}

impl Contour {
    /// 둘레를 `d`만큼 바깥으로 옮긴 고리. 안으로 너무 옮겨 모양이 무너지면 `None`.
    pub fn ring(&self, d: f64) -> Option<Vec<P>> {
        match self {
            Self::Ellipse([a, b]) => {
                let tightest = a.min(*b).powi(2) / a.max(*b);
                if d <= -0.98 * tightest {
                    return None;
                }
                Some(
                    (0..ELLIPSE_POINTS)
                        .map(|i| {
                            let (s, c) = (TAU * i as f64 / ELLIPSE_POINTS as f64).sin_cos();
                            let out = [b * c, a * s];
                            let k = d / dot(out, out).sqrt();
                            [a * c + out[0] * k, b * s + out[1] * k]
                        })
                        .collect(),
                )
            }
            Self::Corners(corners) => {
                let n = corners.len();
                for (i, a) in corners.iter().enumerate() {
                    let b = &corners[(i + 1) % n];
                    let (p, q) = (a.moved(d), b.moved(d));
                    let out = a.normals[1];
                    let length = (q[0] - p[0]) * -out[1] + (q[1] - p[1]) * out[0];
                    let used = a.reach(a.radius_at(d)) + b.reach(b.radius_at(d));
                    if length < used - 1e-9 || length <= 0.0 {
                        return None;
                    }
                }
                let mut ring = Vec::new();
                for corner in corners {
                    corner.arc(d, &mut ring);
                }
                let convex = corners.iter().all(|c| c.turn >= 0.0);
                (convex || is_simple(&ring)).then_some(ring)
            }
        }
    }

    /// 어느 모서리도 둥글지 않아 평평한 벽을 이어 붙여 만드는 모양인지.
    pub fn sharp(&self) -> Option<&[Corner]> {
        match self {
            Self::Corners(corners) if corners.iter().all(|c| c.radius == 0.0) => Some(corners),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(plan: &Plan, d: f64) -> f64 {
        signed_area(&plan.contour().unwrap().ring(d).unwrap())
    }

    #[test]
    fn offsets_keep_the_distance_and_the_point_count() {
        let plan = Plan::Rectangle {
            width: 100.0,
            depth: 60.0,
            corner: 15.0,
        };
        // 넓이 + 둘레×d + πd²
        let around = 2.0 * (70.0 + 30.0) + TAU * 15.0;
        let whole = 6000.0 - (4.0 - PI) * 225.0;
        for d in [-8.0, 0.0, 10.0] {
            let exact = whole + around * d + PI * d * d;
            assert!((area(&plan, d) / exact - 1.0).abs() < 1e-3, "{d}");
        }
        let contour = plan.contour().unwrap();
        let count = |d: f64| contour.ring(d).unwrap().len();
        assert_eq!(count(0.0), count(-29.0));
        assert!(contour.ring(-31.0).is_none());
    }

    #[test]
    fn hexagon_is_measured_across_flats_with_a_flat_front() {
        let plan = Plan::Polygon {
            sides: 6,
            diameter: 100.0,
            corner: 0.0,
        };
        let ring = plan.contour().unwrap().ring(0.0).unwrap();
        let front = ring.iter().map(|p| p[1]).fold(0.0, f64::min);
        assert!((front + 50.0).abs() < 1e-9);
        assert!((area(&plan, 0.0) - 6.0 * 2500.0 / 3f64.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn concave_corners_round_the_other_way() {
        let outline = vec![
            [0., 0.],
            [60., 0.],
            [60., 20.],
            [20., 20.],
            [20., 60.],
            [0., 60.],
        ];
        let plan = Plan::Drawn {
            outline,
            corner: 5.0,
        };
        for d in [-3.0, 0.0, 3.0] {
            assert!(area(&plan, d) > 0.0);
        }
        let too_round = Plan::Rectangle {
            width: 100.0,
            depth: 60.0,
            corner: 31.0,
        };
        assert!(too_round.contour().is_err());
    }
}
