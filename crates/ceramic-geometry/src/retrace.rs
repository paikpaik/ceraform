//! 이미 만든 기물의 겉면을 재서 자유형의 점으로 옮긴다.

use crate::bvh::Bvh;
use crate::freeform::{Edge, Spline};
use crate::plan::{Contour, Corner, Plan, P};
use crate::{GeometryError, TriangleMesh};
use std::f64::consts::TAU;

/// 둥근 기물의 둘레에 놓는 점
const ROUND_POINTS: usize = 8;
const MAX_POINTS: usize = 32;
/// 이보다 작게 둥글린 모서리는 점 하나에 날을 세워 나타낸다. 0에 가까울수록 날카롭다.
const SHARP_MM: f64 = 9.0;
/// 둥근 모서리 사이에 이만큼 곧은 자리가 남으면 가운데에도 점을 놓는다.
const STRAIGHT_MM: f64 = 6.0;
const RINGS: std::ops::RangeInclusive<usize> = 4..=9;
/// 옆모습이 이보다 어긋나면 고리를 더 놓는다.
const CLOSE_MM: f64 = 0.3;
/// 고리 사이의 가장 좁은 간격
const NEAREST_MM: f64 = 5.0;
/// 벽이 이보다 누워 있는 아래쪽은 바닥으로 본다.
const FLAT: f64 = 0.25;
const SAMPLES: usize = 400;

#[derive(Debug, Clone, PartialEq)]
pub struct Traced {
    pub rings: Vec<Vec<[f64; 3]>>,
    pub edges: Vec<Edge>,
}

/// 위에서 본 둘레의 한 자리. 둘레를 `d`만큼 바깥으로 옮겨도 같은 자리를 가리킨다.
struct Post<'a> {
    spot: Spot<'a>,
    /// 날을 세울 모서리
    corner: Option<&'a Corner>,
}

enum Spot<'a> {
    /// 한 점에서 곧게 나아간다.
    Ray { from: P, along: P },
    /// 모서리의 둥근 부분에서 처음(0)부터 끝(1) 사이의 자리
    Arc { corner: &'a Corner, part: f64 },
}

impl Post<'_> {
    fn at(&self, d: f64) -> P {
        match self.spot {
            Spot::Ray { from, along } => [0, 1].map(|k| from[k] + along[k] * d),
            Spot::Arc { corner, part } => corner.on_arc(d, part),
        }
    }

    fn sharp(&self, d: f64) -> f64 {
        self.corner
            .map_or(0.0, |c| (1.0 - c.radius_at(d) / SHARP_MM).clamp(0.0, 1.0))
    }
}

fn round_posts([a, b]: [f64; 2]) -> Vec<Post<'static>> {
    (0..ROUND_POINTS)
        .map(|i| {
            let (s, c) = (TAU * i as f64 / ROUND_POINTS as f64).sin_cos();
            // 둘레에 직각인 방향
            let normal = if a > 0.0 { [c / a, s / b] } else { [c, s] };
            let length = normal[0].hypot(normal[1]);
            Post {
                spot: Spot::Ray {
                    from: [a * c, b * s],
                    along: normal.map(|v| v / length),
                },
                corner: None,
            }
        })
        .collect()
}

/// 모서리 사이 변의 가운데와 바깥 방향, 곧은 자리의 길이
fn side(corners: &[Corner], i: usize) -> (P, P, f64) {
    let (a, b) = (&corners[i], &corners[(i + 1) % corners.len()]);
    let [from, to] = [a.on_arc(0.0, 1.0), b.on_arc(0.0, 0.0)];
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    (
        [0, 1].map(|k| (from[k] + to[k]) / 2.0),
        a.normals[1],
        length,
    )
}

/// `offsets`는 둘레가 안팎으로 옮겨 가는 범위다.
fn corner_posts(corners: &[Corner], offsets: [f64; 2]) -> Option<Vec<Post<'_>>> {
    // 점이 너무 많아지면 모서리의 양 끝, 변의 가운데 차례로 줄인다.
    [(true, true), (false, true), (false, false)]
        .into_iter()
        .map(|(ends, middles)| {
            let mut posts = Vec::new();
            for (i, corner) in corners.iter().enumerate() {
                // 가장 좁아진 높이에서도 넉넉히 둥글어야 점을 셋 놓는다.
                let sharp = offsets.iter().any(|d| corner.radius_at(*d) < SHARP_MM);
                let parts: &[f64] = if ends && !sharp {
                    &[0.0, 0.5, 1.0]
                } else {
                    &[0.5]
                };
                posts.extend(parts.iter().map(|&part| Post {
                    spot: Spot::Arc { corner, part },
                    corner: sharp.then_some(corner),
                }));
                let (from, along, length) = side(corners, i);
                if middles && length > STRAIGHT_MM {
                    posts.push(Post {
                        spot: Spot::Ray { from, along },
                        corner: None,
                    });
                }
            }
            posts
        })
        .find(|posts| (3..=MAX_POINTS).contains(&posts.len()))
}

/// 겉면을 지나는 고리. `plan`이 없으면 세로축 둘레로 둥근 기물이다. `rim`은 입구의 벽 두께다.
pub fn retrace(
    mesh: &TriangleMesh,
    plan: Option<&Plan>,
    rim: f64,
) -> Result<Traced, GeometryError> {
    let failed = || {
        GeometryError::InvalidProfile(
            "겉면을 점으로 옮길 수 없는 모양입니다. 둘레를 단순하게 바꿔 주세요",
        )
    };
    let contour = plan.map(Plan::contour).transpose()?;
    let (from, out) = match &contour {
        None => ([0.0; 2], [1.0, 0.0]),
        Some(Contour::Ellipse(half)) => ([half[0], 0.0], [1.0, 0.0]),
        Some(Contour::Corners(corners)) => {
            // 다른 벽에 가리지 않는, 가장 바깥에 있는 변에서 잰다.
            let clear = |i: &usize| {
                let (middle, n, _) = side(corners, *i);
                let far = |p: P| p[0] * n[0] + p[1] * n[1];
                corners.iter().all(|c| far(c.at) <= far(middle) + 1e-6)
            };
            let i = (0..corners.len()).find(clear).ok_or_else(failed)?;
            let (middle, normal, _) = side(corners, i);
            (middle, normal)
        }
    };
    let line = profile(mesh, from, out, rim).ok_or_else(failed)?;
    let mut posts = match &contour {
        None => round_posts([0.0; 2]),
        Some(Contour::Ellipse(half)) => round_posts(*half),
        Some(Contour::Corners(corners)) => {
            let offsets = line
                .iter()
                .fold([0.0_f64; 2], |[lo, hi], p| [lo.min(p[0]), hi.max(p[0])]);
            corner_posts(corners, offsets).ok_or_else(failed)?
        }
    };
    let first = (0..posts.len())
        .min_by(|a, b| {
            let turn = |i: &usize| {
                let [x, y] = posts[*i].at(0.01);
                y.atan2(x).abs()
            };
            turn(a).total_cmp(&turn(b))
        })
        .ok_or_else(failed)?;
    posts.rotate_left(first);

    let levels = choose(&line);
    let rings: Vec<Vec<[f64; 3]>> = levels
        .iter()
        .map(|&i| {
            let [d, y] = line[i];
            posts
                .iter()
                .map(|post| {
                    let [x, z] = post.at(d);
                    [x, if i == 0 { 0.0 } else { y }, -z]
                })
                .collect()
        })
        .collect();
    let edges = levels
        .iter()
        .enumerate()
        .flat_map(|(ring, &i)| {
            let d = line[i][0];
            posts.iter().enumerate().map(move |(point, post)| Edge {
                ring,
                point,
                level: 0.0,
                upright: (post.sharp(d) * 100.0).round() / 100.0,
            })
        })
        .filter(|edge| edge.upright > 0.0)
        .collect();
    Ok(Traced { rings, edges })
}

/// 아래에서 위로 `[둘레에서 바깥으로 나간 거리, 높이]`
fn profile(mesh: &TriangleMesh, from: P, out: P, rim: f64) -> Option<Vec<[f64; 2]>> {
    let tree = Bvh::new(&mesh.positions, &mesh.indices);
    let (lo, hi) = mesh.bounds()?;
    let far = 2.0 * (0..3).map(|k| hi[k] - lo[k]).fold(1.0, f64::max);
    // 메시의 모서리를 따라 쏘면 놓칠 수 있어 살짝 비낀다.
    let aside = [-out[1] * 0.013, out[0] * 0.013];
    let origin = [0, 1].map(|k| from[k] + out[k] * far + aside[k]);
    let (bottom, top) = (lo[1] + 0.02, hi[1] - rim / 2.0);
    let mut line: Vec<[f64; 2]> = (0..=SAMPLES)
        .filter_map(|i| {
            let y = bottom + (top - bottom) * i as f64 / SAMPLES as f64;
            let (distance, _) = tree.first_hit(
                &mesh.positions,
                &mesh.indices,
                [origin[0], y, -origin[1]],
                [-out[0], 0.0, out[1]],
            )?;
            Some([far - distance, y - lo[1]])
        })
        .collect();
    let flat = line
        .windows(2)
        .take_while(|w| {
            let [d, y] = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            d > 0.0 && y < FLAT * d.hypot(y)
        })
        .count();
    line.drain(..flat);
    (line.len() > SAMPLES / 4).then_some(line)
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// 옆모습을 가장 잘 따르는 높이를 골라 번호를 돌려준다.
fn choose(line: &[[f64; 2]]) -> Vec<usize> {
    let last = line.len() - 1;
    let mut picked = vec![0, last];
    while picked.len() < *RINGS.end() {
        let points: Vec<[f64; 3]> = picked
            .iter()
            .map(|&i| [line[i][0], line[i][1], 0.0])
            .collect();
        let gaps: Vec<f64> = picked
            .windows(2)
            .map(|w| apart(line[w[0]], line[w[1]]).sqrt())
            .collect();
        let spline = Spline::new(&gaps, false);
        let slopes = spline.slopes(&points, &vec![0.0; points.len()]);
        let curve: Vec<[f64; 2]> = spline
            .samples(&vec![24; gaps.len()])
            .into_iter()
            .map(|x| {
                let (p, _) = spline.at(&points, &slopes, x, false);
                [p[0], p[1]]
            })
            .collect();
        let few = picked.len() < *RINGS.start();
        let off = |i: usize| {
            if few {
                // 처음 몇 개는 고르게 놓아 어디든 고칠 수 있게 한다.
                return picked
                    .iter()
                    .map(|&k| apart(line[i], line[k]))
                    .fold(f64::MAX, f64::min);
            }
            curve
                .windows(2)
                .map(|w| {
                    let [dx, dy] = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
                    let along = (line[i][0] - w[0][0]) * dx + (line[i][1] - w[0][1]) * dy;
                    let t = (along / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
                    apart(line[i], [w[0][0] + dx * t, w[0][1] + dy * t])
                })
                .fold(f64::MAX, f64::min)
        };
        let next = (1..last)
            .filter(|&i| {
                picked
                    .iter()
                    .all(|&k| apart(line[i], line[k]) >= NEAREST_MM)
            })
            .map(|i| (i, off(i)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, worst)) = next else { break };
        if !few && worst < CLOSE_MM {
            break;
        }
        let at = picked.partition_point(|&k| k < i);
        picked.insert(at, i);
    }
    picked
}
