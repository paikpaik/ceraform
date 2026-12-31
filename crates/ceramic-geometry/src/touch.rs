//! 손맛. 기물이 놓인 공간을 통째로 부드럽게 휘어 반듯함을 덜어 낸다.
//!
//! 벽의 안팎과 붙인 손잡이가 함께 움직이므로 두께와 붙은 자리가 지켜진다.

use crate::mesh::sub;
use crate::texture::{divide, noise, smooth};
use crate::{GeometryError, Probe, TriangleMesh};
use std::collections::HashMap;
use std::f64::consts::TAU;

type V = [f64; 3];

/// 길이는 가장 많이 움직이는 곳의 값이다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchSpec {
    /// 벽이 안팎으로 휘는 거리
    pub sway: f64,
    /// 입구의 가장 높은 곳과 낮은 곳의 차이
    pub rim: f64,
    /// 코일의 굵기와, 줄이 들쭉날쭉한 정도(0에서 1)
    pub coil: Option<(f64, f64)>,
    /// 같은 값이면 언제나 같은 모양이 된다.
    pub seed: u32,
}

/// 둘레를 따라 부드럽게 오르내리는 값. 높이에 따라서도 천천히 바뀐다.
#[derive(Debug, Clone)]
struct Wave {
    /// 높이마다, 물결 수마다의 `[cos, sin]` 크기
    knots: Vec<Vec<[f64; 2]>>,
}

impl Wave {
    fn new(random: &mut Random, levels: usize, weights: &[f64]) -> Self {
        let knots = (0..levels)
            .map(|_| {
                weights
                    .iter()
                    .map(|w| {
                        let (s, c) = (TAU * random.next()).sin_cos();
                        let size = w * (0.6 + 0.4 * random.next());
                        [size * c, size * s]
                    })
                    .collect()
            })
            .collect();
        Self { knots }
    }

    /// 높이에 따라 달라지는 정도를 줄인다.
    fn calm(&mut self, share: f64) {
        let first = self.knots[0].clone();
        for knot in &mut self.knots {
            for (now, base) in knot.iter_mut().zip(&first) {
                *now = [0, 1].map(|k| base[k] + (now[k] - base[k]) * share);
            }
        }
    }

    /// `around`는 라디안, `up`은 0에서 1
    fn at(&self, around: f64, up: f64) -> f64 {
        let last = self.knots.len() - 1;
        let far = up.clamp(0.0, 1.0) * last as f64;
        let i = (far as usize).min(last.saturating_sub(1));
        let t = smooth(far - i as f64);
        let (a, b) = (&self.knots[i], &self.knots[(i + 1).min(last)]);
        a.iter()
            .zip(b)
            .enumerate()
            .map(|(n, (a, b))| {
                let (s, c) = ((n + 1) as f64 * around).sin_cos();
                (a[0] + (b[0] - a[0]) * t) * c + (a[1] + (b[1] - a[1]) * t) * s
            })
            .sum()
    }
}

struct Random(u64);

impl Random {
    /// 0에서 1 사이(splitmix64)
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as f64 / u64::MAX as f64
    }
}

/// 한 기물에 맞춘 휨. 몸통의 바깥 크기는 그대로 둔다.
#[derive(Debug, Clone)]
pub struct Touch {
    center: [f64; 2],
    /// 안쪽 바닥의 높이. 그 아래는 휘지 않아 바닥이 평평하게 남는다.
    low: f64,
    /// 안쪽 바닥에서 입구까지
    span: f64,
    /// 가운데에서 이만큼 나가면 벽과 똑같이 움직인다.
    core: f64,
    /// 코일의 결을 읽는 반지름
    around: f64,
    sway: f64,
    rim: f64,
    coil: Option<(f64, f64)>,
    walls: Wave,
    mouth: Wave,
    /// 입구 물결의 가장 높은 값과 폭
    crest: [f64; 2],
    grain: f64,
    /// 축마다 `[배율, 더할 값]`
    fit: [[f64; 2]; 3],
    /// 휘기 전에 면을 나누는 길이
    step: f64,
}

impl Touch {
    /// `body`는 손잡이를 붙이기 전의 몸통이다. 속이 찬 형상처럼 휠 벽이 없으면 `None`.
    pub fn new(body: &TriangleMesh, spec: &TouchSpec) -> Result<Option<Self>, GeometryError> {
        let Some((lo, hi)) = body.bounds() else {
            return Ok(None);
        };
        let height = hi[1] - lo[1];
        let center = [(lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let half = [(hi[0] - lo[0]) / 2.0, (hi[2] - lo[2]) / 2.0];
        let probe = Probe::new(body);
        // 칸막이나 구멍을 비껴 바닥을 찾도록 여러 곳을 내려다본다.
        let mut low = hi[1];
        for i in -3..=3 {
            for j in -3..=3 {
                let [x, z] = [
                    center[0] + half[0] * 0.12 * f64::from(i) + 0.013,
                    center[1] + half[1] * 0.12 * f64::from(j) + 0.017,
                ];
                if let Some((far, _)) = probe.first([x, hi[1] + 1.0, z], [0.0, -1.0, 0.0]) {
                    low = low.min(hi[1] + 1.0 - far);
                }
            }
        }
        let span = hi[1] - low;
        if span < 0.1 * height || span < 1.0 {
            return Ok(None);
        }
        // 목이 좁을수록 같은 거리에도 벽이 가파르게 꺾여 얇아지므로, 가장 좁은 곳에 맞춰 줄인다.
        let far = 2.0 * half[0].hypot(half[1]);
        let mut neck = f64::MAX;
        for i in 0..14 {
            let y = low + span * (f64::from(i) + 0.5) / 14.0;
            for k in 0..24 {
                let (s, c) = (TAU * (f64::from(k) + 0.31) / 24.0).sin_cos();
                let from = [center[0] + c * far, y, center[1] + s * far];
                if let Some((gap, _)) = probe.first(from, [-c, 0.0, -s]) {
                    neck = neck.min(far - gap);
                }
            }
        }
        let neck = if neck == f64::MAX { 0.0 } else { neck.max(0.0) };

        let mut random = Random(u64::from(spec.seed) << 20 | 0x5EED);
        let mut walls = Wave::new(&mut random, 4, &[0.45, 1.0, 0.75, 0.4, 0.2]);
        // 낮고 넓은 기물은 높이에 따라 달리 휘면 벽이 비틀려 얇아지므로 위아래가 함께 휜다.
        walls.calm((span / (1.2 * half[0].max(half[1]))).min(1.0));
        let mouth = Wave::new(&mut random, 1, &[0.6, 1.0, 0.6, 0.3]);
        let mut crest = [f64::MIN, f64::MAX];
        let mut most: f64 = 0.0;
        for k in 0..720 {
            let around = TAU * f64::from(k) / 720.0;
            let v = mouth.at(around, 0.0);
            crest = [crest[0].max(v), crest[1].min(v)];
            if k % 5 == 0 {
                for i in 0..=30 {
                    let up = f64::from(i) / 30.0;
                    most = most.max((walls.at(around, up) * rising(up)).abs());
                }
            }
        }
        for size in walls.knots.iter_mut().flatten().flatten() {
            *size /= most;
        }
        let coil = spec.coil.filter(|(_, rough)| *rough > 0.0);
        let mut touch = Self {
            center,
            low,
            span,
            core: (0.6 * neck).max(1e-6),
            around: half[0].max(half[1]),
            sway: spec.sway.min(0.15 * neck).min(0.3 * span),
            rim: spec.rim.min(0.3 * span),
            coil,
            walls,
            mouth,
            crest: [crest[0], crest[0] - crest[1]],
            grain: 1000.0 * random.next(),
            fit: [[1.0, 0.0]; 3],
            step: coil
                .map_or(f64::MAX, |(size, _)| 0.45 * size)
                .min((half[0].max(half[1]).max(height / 2.0) / 40.0).max(3.0))
                .max(1.0),
        };
        let (from, to) = touch.bend(body)?.0.bounds().expect("비어 있지 않다");
        touch.fit = [0, 1, 2].map(|k| {
            let scale = (hi[k] - lo[k]) / (to[k] - from[k]);
            [scale, lo[k] - from[k] * scale]
        });
        Ok(Some(touch))
    }

    /// 기물에 맞춰 줄인 `[벽이 휘는 거리, 입구의 높낮이]`
    pub fn applied(&self) -> [f64; 2] {
        [self.sway, self.rim]
    }

    /// 한 점이 옮겨 갈 자리.
    pub fn apply(&self, p: V) -> V {
        let [x, z] = [p[0] - self.center[0], p[2] - self.center[1]];
        let far = x.hypot(z);
        let mut out = p;
        if p[1] > self.low && far > 0.0 {
            let around = z.atan2(x);
            let up = (p[1] - self.low) / self.span;
            let mut push = self.sway * self.walls.at(around, up) * rising(up);
            let dip = (self.crest[0] - self.mouth.at(around, 0.0)) / self.crest[1];
            out[1] -= self.rim * dip * smooth((up - 0.2) / 0.8);
            if let Some((size, rough)) = self.coil {
                let start = smooth((p[1] - self.low) / size);
                let grain = |seed: f64| {
                    let (s, c) = around.sin_cos();
                    let at = [c, s].map(|v| v * self.around / (4.0 * size));
                    2.0 * noise([at[0] + seed, p[1] / (1.6 * size) - seed, at[1] + self.grain])
                        - 1.0
                };
                out[1] += 0.3 * size * rough * start * grain(3.7);
                push += 0.16 * size * rough * start * grain(8.3);
            }
            let push = push * smooth(far / self.core) / far;
            out[0] += x * push;
            out[2] += z * push;
        }
        [0, 1, 2].map(|k| out[k] * self.fit[k][0] + self.fit[k][1])
    }

    /// `apply`로 이 자리에 오는 점.
    pub fn undo(&self, p: V) -> V {
        let mut q = p;
        for _ in 0..60 {
            let miss = sub(p, self.apply(q));
            q = [0, 1, 2].map(|k| q[k] + 0.8 * miss[k]);
        }
        q
    }

    /// 휜 메시와, 삼각형마다 원래 메시의 어느 삼각형에서 왔는지.
    pub fn bend(&self, mesh: &TriangleMesh) -> Result<(TriangleMesh, Vec<u32>), GeometryError> {
        let (mut out, parents) = split(mesh, self.step, self.low)?;
        for p in &mut out.positions {
            *p = self.apply(*p);
        }
        Ok((out, parents))
    }
}

/// 바닥에서는 움직이지 않고 위로 갈수록 자유로워진다.
fn rising(up: f64) -> f64 {
    smooth(up / 0.7)
}

/// 긴 변만 반씩 나눠 휠 수 있게 한다. 이웃한 면도 함께 나눠 틈이 생기지 않는다.
///
/// 휘지 않는 `low` 아래는 그대로 둔다. 바닥의 길고 가는 면까지 나누면 삼각형이 몇 곱절로 는다.
fn split(
    mesh: &TriangleMesh,
    step: f64,
    low: f64,
) -> Result<(TriangleMesh, Vec<u32>), GeometryError> {
    let mut mesh = mesh.clone();
    let mut parents: Vec<u32> = (0..mesh.indices.len() as u32).collect();
    let long = |mesh: &TriangleMesh, a: u32, b: u32| {
        let d = sub(mesh.positions[a as usize], mesh.positions[b as usize]);
        d.iter().map(|v| v * v).sum::<f64>().sqrt()
    };
    loop {
        let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
        for t in 0..mesh.indices.len() {
            let tri = mesh.indices[t];
            let edges = [0, 1, 2].map(|k| {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                (a.min(b), a.max(b))
            });
            let still = |v: u32| mesh.positions[v as usize][1] <= low + 1e-6;
            let lengths = edges.map(|(a, b)| {
                if still(a) && still(b) {
                    0.0
                } else {
                    long(&mesh, a, b)
                }
            });
            let longest = lengths.into_iter().fold(0.0, f64::max);
            for k in 0..3 {
                // 긴 변부터 나눠야 면이 납작해지지 않는다.
                if lengths[k] > step && lengths[k] > 0.7 * longest {
                    let (a, b) = edges[k];
                    if let std::collections::hash_map::Entry::Vacant(slot) = middles.entry((a, b)) {
                        slot.insert(mesh.positions.len() as u32);
                        let [p, q] = [a, b].map(|v| mesh.positions[v as usize]);
                        mesh.positions.push([0, 1, 2].map(|k| (p[k] + q[k]) / 2.0));
                    }
                }
            }
        }
        if middles.is_empty() {
            return Ok((mesh, parents));
        }
        divide(&mut mesh, &mut parents, &middles);
        if mesh.indices.len() > crate::MAX_SCULPT_TRIANGLES {
            return Err(GeometryError::TooDetailed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cup, cylinder, open_box, self_intersects, thinnest};

    fn spec(sway: f64, rim: f64, seed: u32) -> TouchSpec {
        TouchSpec {
            sway,
            rim,
            coil: None,
            seed,
        }
    }

    #[test]
    fn bent_walls_keep_their_size_and_thickness() {
        let pots = [
            cup(40.0, 90.0, 4.0, 64).unwrap(),
            cup(15.0, 150.0, 3.0, 64).unwrap(),
            cup(120.0, 25.0, 5.0, 64).unwrap(),
            open_box(120.0, 80.0, 60.0, 5.0).unwrap(),
        ];
        let check = |i: usize, pot: &TriangleMesh| {
            let wall = thinnest(pot).unwrap().0;
            for seed in 0..4 {
                let mut spec = spec(3.0, 4.0, seed);
                if seed % 2 == 1 {
                    spec.coil = Some((8.0, 1.0));
                }
                let touch = Touch::new(pot, &spec).unwrap().unwrap();
                let (bent, parents) = touch.bend(pot).unwrap();
                assert_eq!(bent.validate(), Ok(()), "{i}/{seed}");
                assert_eq!(parents.len(), bent.indices.len());
                assert!(!self_intersects(&bent).unwrap(), "{i}/{seed}");
                let (a, b) = (pot.bounds().unwrap(), bent.bounds().unwrap());
                for k in 0..3 {
                    assert!((a.0[k] - b.0[k]).abs() < 1e-9 && (a.1[k] - b.1[k]).abs() < 1e-9);
                }
                let thin = thinnest(&bent).unwrap().0;
                assert!(thin > 0.8 * wall, "{i}/{seed}: {thin} / {wall}");
            }
        };
        std::thread::scope(|scope| {
            for (i, pot) in pots.iter().enumerate() {
                scope.spawn(move || check(i, pot));
            }
        });
    }

    #[test]
    fn touches_repeat_and_can_be_undone() {
        let pot = cup(40.0, 90.0, 4.0, 64).unwrap();
        let make = |seed| Touch::new(&pot, &spec(4.0, 5.0, seed)).unwrap().unwrap();
        let (one, again, other) = (make(3), make(3), make(4));
        for p in [[40.0, 80.0, 1.0], [-20.0, 45.0, 34.0], [60.0, 50.0, 0.0]] {
            assert_eq!(one.apply(p), again.apply(p));
            assert_ne!(one.apply(p), other.apply(p));
            let back = one.apply(one.undo(p));
            assert!((0..3).all(|k| (back[k] - p[k]).abs() < 1e-6), "{back:?}");
        }
        // 입구는 가장 높은 곳에서 정한 만큼 내려간다.
        let (bent, _) = one.bend(&pot).unwrap();
        let lip = |k: usize| {
            let (s, c) = (TAU * k as f64 / 90.0).sin_cos();
            Probe::new(&bent)
                .first([38.0 * c, 200.0, 38.0 * s], [0.0, -1.0, 0.0])
                .map(|(far, _)| 200.0 - far)
        };
        let lowest = (0..90)
            .filter_map(lip)
            .filter(|y| *y > 80.0)
            .fold(f64::MAX, f64::min);
        assert!((90.0 - lowest - 5.0).abs() < 0.3, "{lowest}");
    }

    #[test]
    fn solids_have_no_wall_to_bend() {
        let solid = cylinder(30.0, 60.0, 64, 1).unwrap();
        assert!(Touch::new(&solid, &spec(3.0, 3.0, 1)).unwrap().is_none());
    }
}
