//! 옆에서 찍은 기물 사진에서 회전축과 바깥 선을 찾는다.
//!
//! 사진 좌표는 왼쪽 위가 원점인 픽셀이고, 결과는 `[반지름, 높이]`다.

use crate::curve::smooth;
use crate::GeometryError;

type P = [f64; 2];
type Lab = [f32; 3];

/// 이보다 많이 내려다본 사진은 입구 타원으로 바로잡지 않는다.
const MAX_VIEW: f64 = 0.6;
const MAX_POINTS: usize = 10;

/// 한 점이 `[r, g, b, a]` 네 바이트인 사진.
#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    /// 아래에서 위로 가는 바깥 선. 단위는 바로잡은 사진의 픽셀이다.
    pub outer: Vec<P>,
    /// 굽으로 보이는 부분의 높이
    pub foot: Option<f64>,
    /// 사진의 픽셀 `(x, y)`를 `[반지름, 높이]`로 옮기는 행렬 `[a, b, c, d, e, f]`.
    /// 반지름 = ax + cy + e, 높이 = bx + dy + f
    pub matrix: [f64; 6],
    /// 내려다본 각도의 사인값. 0이면 정면이다.
    pub view: f64,
    /// 손잡이나 물대처럼 한쪽만 튀어나온 부분을 뺐는지 여부
    pub lopsided: bool,
    /// 기물이 사진의 위나 아래에서 잘렸는지 여부
    pub cropped: bool,
}

fn fail<T>(reason: &'static str) -> Result<T, GeometryError> {
    Err(GeometryError::Untraceable(reason))
}

impl Photo {
    pub fn new(width: usize, height: usize, rgba: Vec<u8>) -> Result<Self, GeometryError> {
        if width.checked_mul(height).and_then(|n| n.checked_mul(4)) != Some(rgba.len()) {
            return fail("사진을 읽지 못했습니다");
        }
        if width < 32 || height < 32 {
            return fail("사진이나 고른 영역이 너무 작습니다");
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    /// 사각형 `[x, y, 너비, 높이]`만 남긴다.
    pub fn crop(&self, [x, y, width, height]: [usize; 4]) -> Result<Self, GeometryError> {
        let (x, y) = (x.min(self.width), y.min(self.height));
        let (width, height) = (width.min(self.width - x), height.min(self.height - y));
        let rgba = (y..y + height)
            .flat_map(|row| {
                let start = 4 * (row * self.width + x);
                &self.rgba[start..start + 4 * width]
            })
            .copied()
            .collect();
        Self::new(width, height, rgba)
    }

    /// 눈에 보이는 차이와 거리가 비슷한 Oklab 색. 잡티를 줄이려고 둘레와 고르게 섞는다.
    fn colors(&self) -> Vec<Lab> {
        let linear: Vec<f32> = (0..256)
            .map(|v| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            })
            .collect();
        let raw: Vec<Lab> = self
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                let [r, g, b] = [0, 1, 2].map(|k| linear[p[k] as usize]);
                let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
                let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
                let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
                [
                    0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
                    1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
                    0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
                ]
            })
            .collect();
        let (w, h) = (self.width, self.height);
        let mut out = Vec::with_capacity(raw.len());
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0; 3];
                for row in [y.saturating_sub(1), y, (y + 1).min(h - 1)] {
                    for col in [x.saturating_sub(1), x, (x + 1).min(w - 1)] {
                        let c = raw[row * w + col];
                        (0..3).for_each(|k| sum[k] += c[k]);
                    }
                }
                out.push(sum.map(|v| v / 9.0));
            }
        }
        out
    }

    /// 줄마다 볼 단서: 색이 바뀌는 정도와 배경이 아닌 곳.
    ///
    /// 조명이 번진 배경은 기물과 밝기가 같아지기도 하므로 색만으로 가르지 않는다. 사진 가장자리에서
    /// 시작해 색이 서서히 변하는 곳으로만 배경을 넓힌다. 부드러운 그림자도 배경이 된다.
    fn clues(&self, sensitivity: f64) -> Clues {
        let (w, h) = (self.width, self.height);
        let clues = |step: &[f32], front: Vec<bool>| Clues {
            width: w,
            height: h,
            edge: step.iter().map(|s| s / (s + EDGE)).collect(),
            front: front.iter().map(|&f| f32::from(u8::from(f))).collect(),
        };
        let alpha = |x: usize, y: usize| self.rgba[4 * (y * w + x) + 3];
        let clear = (0..h)
            .flat_map(|y| [alpha(0, y), alpha(w - 1, y)])
            .filter(|&a| a < 128)
            .count();
        let step_of = |apart: &dyn Fn(usize, usize) -> f32| -> Vec<f32> {
            (0..w * h)
                .map(|i| {
                    let (x, y) = (i % w, i / w);
                    let across = apart(y * w + x.saturating_sub(1), y * w + (x + 1).min(w - 1));
                    let down = apart(y.saturating_sub(1) * w + x, (y + 1).min(h - 1) * w + x);
                    across.max(down)
                })
                .collect()
        };
        if clear > h {
            let cover = |i: usize| self.rgba[4 * i + 3] as f32 / 255.0;
            let step = step_of(&|a, b| (cover(a) - cover(b)).abs());
            return clues(&step, (0..w * h).map(|i| cover(i) >= 0.5).collect());
        }

        let colors = self.colors();
        let apart = |a: Lab, b: Lab| {
            let d = [0, 1, 2].map(|k| a[k] - b[k]);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        };
        // 입자가 거친 사진에서는 기준을 그만큼 올린다.
        let step = step_of(&|a, b| apart(colors[a], colors[b]));
        let margin = (w / 40).max(3);
        let mut edge: Vec<f32> = (0..h)
            .flat_map(|y| (1..margin).flat_map(move |x| [y * w + x, y * w + w - 1 - x]))
            .map(|i| step[i])
            .collect();
        edge.sort_by(f32::total_cmp);
        let noise = edge[edge.len() * 9 / 10];
        let scale = 2f64.powf((0.5 - sensitivity.clamp(0.0, 1.0)) * 4.0) as f32;
        let limit = (0.018f32).max(1.6 * noise).min(0.08) * scale;

        // 가장자리의 작은 틈으로 배경이 새지 않게, 둘레까지 고른 곳으로만 넓힌 뒤 되돌려 채운다.
        const GUARD: usize = 2;
        let wide = spread(&step, w, h, GUARD);
        let mut near: Vec<Option<Lab>> = vec![None; w * h];
        let mut queue = std::collections::VecDeque::new();
        let border = (0..h).flat_map(|y| [y * w, y * w + w - 1]).chain(0..w);
        for i in border {
            if near[i].is_none() && wide[i] < limit * 1.5 {
                near[i] = Some(colors[i]);
                queue.push_back(i);
            }
        }
        while let Some(i) = queue.pop_front() {
            let Some(here) = near[i] else { continue };
            for j in neighbors(i, w, h) {
                if near[j].is_none() && wide[j] < limit && apart(colors[j], here) < limit * 2.0 {
                    near[j] = Some([0, 1, 2].map(|k| here[k] + (colors[j][k] - here[k]) * 0.12));
                    queue.push_back(j);
                }
            }
        }
        let mut front: Vec<usize> = (0..w * h).filter(|&i| near[i].is_some()).collect();
        for _ in 0..=GUARD + 1 {
            let mut next = Vec::new();
            for &i in &front {
                let Some(here) = near[i] else { continue };
                for j in neighbors(i, w, h) {
                    if near[j].is_none() && apart(colors[j], here) < limit * 2.0 {
                        near[j] = Some(here);
                        next.push(j);
                    }
                }
            }
            front = next;
        }
        clues(&step, near.iter().map(Option::is_none).collect())
    }

    /// `sensitivity`는 0에서 1까지이며, 클수록 배경과 비슷한 부분도 기물로 본다.
    pub fn trace(&self, sensitivity: f64) -> Result<Trace, GeometryError> {
        let clues = self.clues(sensitivity);
        let Outline {
            angle,
            axis,
            top,
            radii,
            lopsided,
        } = clues.outline()?;
        let bottom = top + radii.len() - 1;
        let shape = straighten(&steady(&radii));
        let (outer, foot) = shape.outer()?;

        // 사진을 세운 뒤 회전축과 바닥을 원점으로 옮긴다.
        let (sin, cos) = angle.sin_cos();
        let (cx, cy) = (self.width as f64 / 2.0, self.height as f64 / 2.0);
        let base = bottom as f64 + 1.0 - shape.below;
        let tall = 1.0 / (1.0 - shape.view * shape.view).sqrt();
        let matrix = [
            cos,
            tall * sin,
            sin,
            -tall * cos,
            cx - axis - cos * cx - sin * cy,
            tall * (base - cy - sin * cx + cos * cy),
        ];
        Ok(Trace {
            outer,
            foot,
            matrix,
            view: shape.view,
            lopsided,
            cropped: top <= 1 || bottom + 2 >= self.height,
        })
    }
}

fn neighbors(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then_some(i + 1),
        (y > 0).then(|| i - w),
        (y + 1 < h).then_some(i + w),
    ]
    .into_iter()
    .flatten()
}

/// 둘레 `reach`칸에서 가장 큰 값.
fn spread(values: &[f32], w: usize, h: usize, reach: usize) -> Vec<f32> {
    let largest = |of: &[f32], at: &dyn Fn(usize) -> usize, i: usize, n: usize| {
        (i.saturating_sub(reach)..(i + reach + 1).min(n))
            .map(|k| of[at(k)])
            .fold(0.0, f32::max)
    };
    let rows: Vec<f32> = (0..w * h)
        .map(|i| largest(values, &|x| i / w * w + x, i % w, w))
        .collect();
    (0..w * h)
        .map(|i| largest(&rows, &|y| y * w + i % w, i / w, h))
        .collect()
}

/// 이만큼 색이 다르면 가장자리일 가능성을 절반으로 본다(Oklab).
const EDGE: f32 = 0.05;
/// 대강 찾을 때의 사진 크기
const COARSE: usize = 220;

struct Clues {
    width: usize,
    height: usize,
    /// 가장자리로 보이는 정도, 0에서 1.
    edge: Vec<f32>,
    /// 배경이 아닌 정도, 0에서 1.
    front: Vec<f32>,
}

/// 기물을 세웠을 때의 옆모습.
struct Outline {
    /// 기물이 기운 각도(라디안)
    angle: f64,
    axis: f64,
    /// 첫 줄
    top: usize,
    /// 위에서 아래로 줄마다의 반지름
    radii: Vec<f64>,
    lopsided: bool,
}

/// 좌우가 대칭인 윤곽 하나.
struct Path {
    cost: f32,
    top: usize,
    /// 회전축 양옆으로 센 칸 수
    reach: Vec<usize>,
}

impl Clues {
    /// `cell`칸을 하나로 줄인다. 가장자리는 가장 뚜렷한 값을 남긴다.
    fn shrunk(&self, cell: usize) -> Self {
        let (width, height) = (self.width / cell, self.height / cell);
        let mut edge = Vec::with_capacity(width * height);
        let mut front = Vec::with_capacity(width * height);
        for i in 0..width * height {
            let (x, y) = (i % width * cell, i / width * cell);
            let (mut strongest, mut sum) = (0.0f32, 0.0);
            for row in y..y + cell {
                for j in row * self.width + x..row * self.width + x + cell {
                    strongest = strongest.max(self.edge[j]);
                    sum += self.front[j];
                }
            }
            edge.push(strongest);
            front.push(sum / (cell * cell) as f32);
        }
        Self {
            width,
            height,
            edge,
            front,
        }
    }

    /// 배경에서 보통 보이는 가장자리 값.
    fn grain(&self) -> f32 {
        let w = self.width;
        let mut edge: Vec<f32> = (0..self.height)
            .flat_map(|y| [1, 2, w - 3, w - 2].map(|x| self.edge[y * w + x]))
            .collect();
        edge.sort_by(f32::total_cmp);
        edge[edge.len() / 2]
    }

    /// 사진 가운데를 중심으로 `angle`만큼 기운 기물을 세운다.
    fn rotated(&self, angle: f64) -> Self {
        let (sin, cos) = angle.sin_cos();
        let (w, h) = (self.width, self.height);
        let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
        let mut edge = Vec::with_capacity(w * h);
        let mut front = Vec::with_capacity(w * h);
        for i in 0..w * h {
            let (x, y) = ((i % w) as f64 + 0.5 - cx, (i / w) as f64 + 0.5 - cy);
            let (px, py) = (cos * x - sin * y + cx, sin * x + cos * y + cy);
            let inside = px >= 0.0 && py >= 0.0 && px < w as f64 && py < h as f64;
            let j = inside.then(|| py as usize * w + px as usize);
            edge.push(j.map_or(0.0, |j| self.edge[j]));
            front.push(j.map_or(0.0, |j| self.front[j]));
        }
        Self {
            edge,
            front,
            ..*self
        }
    }

    /// 회전축(반 칸 단위의 두 배)마다 좌우 가장자리가 맞는 정도.
    fn symmetry(&self) -> Vec<(f32, usize)> {
        let w = self.width;
        let mut scores: Vec<(f32, usize)> = (w / 2..=w * 3 / 2)
            .map(|twice| {
                let (left, right) = ((twice - 1) / 2, twice / 2);
                let score = (0..self.height)
                    .map(|y| {
                        let row = &self.edge[y * w..(y + 1) * w];
                        (0..=left.min(w - 1 - right))
                            .map(|k| {
                                let both = row[left - k].min(row[right + k]);
                                both * both
                            })
                            .sum::<f32>()
                    })
                    .sum();
                (score, twice)
            })
            .collect();
        scores.sort_by(|a, b| b.0.total_cmp(&a.0));
        scores
    }

    /// 회전축이 정해졌을 때 양쪽 가장자리를 가장 잘 따라가는 대칭 윤곽.
    ///
    /// `cell`은 한 칸이 대강 찾을 때의 몇 분의 1인지이고, `band`는 줄마다 볼 칸의 범위다.
    fn path(
        &self,
        twice: usize,
        cell: f32,
        band: Option<&dyn Fn(usize) -> [usize; 2]>,
    ) -> Option<Path> {
        /// 입구와 바닥의 가로선이 갖는 무게
        const CAP: f32 = 3.0;
        // 이보다 가장자리가 흐린 줄은 기물에 넣지 않는다(양쪽 합). 범위를 이미 알면 끊지 않는다.
        let need = if band.is_some() {
            0.2
        } else {
            0.45 + 2.0 * self.grain()
        };
        // 반지름이 한 칸 바뀌는 값
        let bend = if band.is_some() { 0.03 } else { 0.1 };
        let (w, h) = (self.width, self.height);
        let (left, right) = ((twice - 1) / 2, twice / 2);
        let limit = left.min(w - 1 - right) + 1;
        let first = ((3.0 / cell.min(1.0)) as usize).min(limit);
        let far = 8.0 * cell;
        let mut best: Vec<f32> = Vec::new();
        // 줄마다 바로 윗줄의 칸. 그 줄에서 시작하면 자기 자신의 `usize::MAX`.
        let mut from: Vec<Vec<usize>> = Vec::with_capacity(h);
        let mut end = (f32::MAX, 0, 0);
        for y in 0..h {
            let edge = &self.edge[y * w..(y + 1) * w];
            let front = &self.front[y * w..(y + 1) * w];
            let [low, high] = band.map_or([first, limit], |band| {
                let [a, b] = band(y);
                [a.clamp(first, limit), b.clamp(first, limit)]
            });
            // 윗줄에서 이어질 때의 값. 거리에 비례하므로 양쪽으로 한 번씩 훑는다.
            let mut reach: Vec<(f32, usize)> = (0..limit)
                .map(|k| (best.get(k).copied().unwrap_or(f32::INFINITY), k))
                .collect();
            for k in 1..limit {
                let next = reach[k - 1].0 + bend;
                if next < reach[k].0 {
                    reach[k] = (next, reach[k - 1].1);
                }
            }
            for k in (0..limit.saturating_sub(1)).rev() {
                let next = reach[k + 1].0 + bend;
                if next < reach[k].0 {
                    reach[k] = (next, reach[k + 1].1);
                }
            }
            let mut out = [
                front[..left + 1 - limit.min(left + 1)].iter().sum::<f32>(),
                front[(right + limit).min(w)..].iter().sum::<f32>(),
            ];
            let mut outside = vec![0.0; limit];
            for k in (0..limit).rev() {
                outside[k] = (out[0] / far).min(1.0) + (out[1] / far).min(1.0);
                out[0] += front[left - k];
                out[1] += front[right + k];
            }
            let mut across = 0.0;
            let mut hollow = 0.0f32;
            let mut filled = 0.0;
            let mut row = vec![f32::INFINITY; limit];
            let mut back = vec![usize::MAX; limit];
            for k in 0..limit {
                let sides = edge[left - k] + edge[right + k];
                across += sides;
                hollow += front[left - k] - front[right + k];
                filled += front[left - k] + front[right + k];
                if k < low || k >= high {
                    continue;
                }
                // 바깥에 남은 것과, 한쪽 안에만 든 배경은 손잡이나 물대에 걸렸다는 뜻이다.
                let solid = filled / (2 * k + 2) as f32;
                let own = need - sides - 0.45 * solid
                    + 0.45 * (outside[k] + (hollow.abs() / far).min(1.0));
                let cap = CAP * cell * (0.4 - across / (2 * k + 2) as f32);
                row[k] = own + cap;
                if reach[k].0 < cap {
                    row[k] = own + reach[k].0;
                    back[k] = reach[k].1;
                }
                if row[k] + cap < end.0 {
                    end = (row[k] + cap, y, k);
                }
            }
            best = row;
            from.push(back);
        }
        let (cost, bottom, mut k) = end;
        if cost >= 0.0 {
            return None;
        }
        let mut reach = vec![k];
        let mut y = bottom;
        while from[y][k] != usize::MAX {
            k = from[y][k];
            y -= 1;
            reach.push(k);
        }
        reach.reverse();
        Some(Path {
            cost,
            top: y,
            reach,
        })
    }

    fn outline(&self) -> Result<Outline, GeometryError> {
        const LOST: &str =
            "기물의 윤곽을 찾지 못했습니다. 기물 둘레만 끌어서 고르거나 경계 민감도를 바꿔 보세요";
        // 작게 줄인 사진에서 기울기와 회전축을 고른다.
        let cell = self.width.max(self.height).div_ceil(COARSE);
        let small = self.shrunk(cell);
        let mut best: Option<(f32, f64, usize, Path)> = None;
        let mut consider = |angle: f64, count: usize| {
            let turned = small.rotated(angle);
            let mut tried: Vec<usize> = Vec::new();
            for (_, twice) in turned.symmetry() {
                if tried.iter().any(|t| t.abs_diff(twice) <= 1) {
                    continue;
                }
                if tried.len() == count {
                    break;
                }
                tried.push(twice);
                for near in twice - 1..=twice + 1 {
                    let Some(path) = turned.path(near, 1.0, None) else {
                        continue;
                    };
                    // 비슷하면 덜 기운 쪽을 고른다.
                    let cost = path.cost * (1.0 - 0.6 * angle.abs() as f32);
                    if best.as_ref().is_none_or(|b| cost < b.0) {
                        best = Some((cost, angle, near, path));
                    }
                }
            }
            best.as_ref().map_or(0.0, |b| b.1)
        };
        let mut angle = 0.0;
        for step in [0, 1, -1, 2, -2, 3, -3] {
            angle = consider(step as f64 * 0.05, 4);
        }
        for step in [-0.025, 0.025] {
            consider(angle + step, 2);
        }
        let Some((_, mut angle, twice, rough)) = best else {
            return fail(LOST);
        };
        if rough.reach.len() * 10 < small.height {
            return fail("기물이 사진에서 너무 작습니다. 기물 둘레만 끌어서 골라 보세요");
        }

        // 원래 크기에서 가장자리에 맞춘다.
        let guess = |y: usize| {
            let last = rough.top + rough.reach.len() - 1;
            if y / cell + 1 < rough.top || y / cell > last + 1 {
                return [0, 0];
            }
            let at = (y / cell).clamp(rough.top, last);
            // 입구 타원처럼 빠르게 넓어지는 곳에서는 위아래 줄까지 넓게 본다.
            let i = at - rough.top;
            let near = &rough.reach[i.saturating_sub(1)..(i + 2).min(rough.reach.len())];
            let low = near.iter().min().map_or(0, |k| k * cell);
            let high = near.iter().max().map_or(0, |k| k * cell);
            // 대강 찾을 때는 타원의 꼭대기가 한 칸에 뭉개진다.
            let low = if i <= 1 { 0 } else { low.saturating_sub(cell) };
            [low, high + 2 * cell]
        };
        let mut axis = twice as f64 / 2.0 * cell as f64;
        let mut found = None;
        for round in 0..3 {
            let turned = self.rotated(angle);
            let twice = (axis * 2.0).round() as usize;
            let Some(path) = turned.path(twice, cell as f32, Some(&guess)) else {
                return fail(LOST);
            };
            let (slope, at) = turned.lean(twice, &path);
            found = Some((angle, twice, path, turned));
            let settled = slope.abs() < 0.0045 && (at - axis).abs() < 0.5;
            if settled || round == 2 {
                break;
            }
            axis = at;
            if slope.abs() >= 0.0045 {
                angle -= slope.atan();
            }
        }
        let Some((angle, twice, path, turned)) = found.filter(|f| f.2.reach.len() >= 24) else {
            return fail(LOST);
        };
        // 가로 가장자리는 두 줄 바깥부터 보이기 시작한다.
        const BLUR: usize = 2;
        let reach = &path.reach[BLUR..path.reach.len() - BLUR];
        Ok(Outline {
            angle,
            axis: twice as f64 / 2.0,
            top: path.top + BLUR,
            lopsided: turned.lopsided(twice, &path),
            radii: reach
                .iter()
                .map(|&k| k as f64 + (twice % 2) as f64 / 2.0 + 0.5)
                .collect(),
        })
    }

    /// 양쪽 가장자리를 따로 다시 찾아, 가운데를 지나는 직선의 기울기와 사진 가운데 높이에서의 x를 잰다.
    fn lean(&self, twice: usize, path: &Path) -> (f64, f64) {
        const SLACK: usize = 4;
        let w = self.width;
        let middle = self.height as f64 / 2.0;
        let (left, right) = ((twice - 1) / 2, twice / 2);
        let points: Vec<P> = path
            .reach
            .iter()
            .enumerate()
            .filter_map(|(i, &k)| {
                let y = path.top + i;
                let row = &self.edge[y * w..(y + 1) * w];
                let peak = |x: usize| {
                    let near = x.saturating_sub(SLACK)..(x + SLACK + 1).min(w);
                    let (mut sum, mut weight) = (0.0, 0.0);
                    for at in near {
                        let e = f64::from(row[at]).powi(4);
                        sum += e * at as f64;
                        weight += e;
                    }
                    (weight > 0.02).then_some(sum / weight)
                };
                let (a, b) = (peak(left - k)?, peak(right + k)?);
                Some([(a + b) / 2.0 + 0.5, y as f64 + 0.5 - middle])
            })
            .collect();
        let still = (0.0, twice as f64 / 2.0);
        if points.len() < 16 {
            return still;
        }
        let n = points.len() as f64;
        let mean = [0, 1].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / n);
        let (mut cross, mut square) = (0.0, 0.0);
        for [x, y] in points {
            cross += (x - mean[0]) * (y - mean[1]);
            square += (y - mean[1]) * (y - mean[1]);
        }
        let slope = cross / square;
        (slope, mean[0] - slope * mean[1])
    }

    /// 윤곽 바깥의 한쪽에만 손잡이나 물대가 있는지 여부.
    fn lopsided(&self, twice: usize, path: &Path) -> bool {
        let w = self.width;
        let widest = path.reach.iter().copied().max().unwrap_or(0) as f32;
        let (left, right) = ((twice - 1) / 2, twice / 2);
        let uneven = path.reach.iter().enumerate().filter(|(i, &k)| {
            let row = &self.front[(path.top + i) * w..(path.top + i + 1) * w];
            let skip = k + 4;
            let a: f32 = row[..left.saturating_sub(skip)].iter().sum();
            let b: f32 = row[(right + skip).min(w)..].iter().sum();
            (a - b).abs() > 0.1 * widest
        });
        uneven.count() * 8 > path.reach.len()
    }
}

/// 한두 줄만 튀는 값을 걷어 낸다.
fn steady(raw: &[f64]) -> Vec<f64> {
    (0..raw.len())
        .map(|i| {
            let reach = 2.min(i).min(raw.len() - 1 - i);
            let mut near = raw[i - reach..=i + reach].to_vec();
            near.sort_by(f64::total_cmp);
            near[reach]
        })
        .collect()
}

/// 정면에서 본 것으로 바로잡은 모양.
struct Shape {
    /// 바닥에서 입구까지 한 픽셀 간격의 반지름
    radii: Vec<f64>,
    /// 바닥 가운데보다 아래에 보이는 앞쪽 바닥의 높이
    below: f64,
    view: f64,
}

/// 살짝 내려다보면 입구와 바닥이 타원으로 보인다. 입구 타원의 납작한 정도로 각도를 재어 되돌린다.
///
/// 높이마다의 원은 `너비 : 높이 = 1 : view`인 타원으로 보이고, 실루엣은 그 타원들을 모두 덮는다.
/// 그러므로 그 높이의 반지름은 실루엣 안에 들어가는 가장 큰 타원의 반지름이다.
fn straighten(rows: &[f64]) -> Shape {
    let upward = |rows: &[f64]| rows.iter().rev().copied().collect::<Vec<_>>();
    let Some((view, rim)) = rim_view(rows) else {
        // 둥글게 닫힌 위쪽은 입구를 알 수 없어 넓어진 곳부터 쓴다.
        let widest = rows.iter().copied().fold(0.0, f64::max);
        let start = rows.iter().position(|&r| r > 0.25 * widest).unwrap_or(0);
        return Shape {
            radii: upward(&rows[start..]),
            below: 0.0,
            view: 0.0,
        };
    };
    if view == 0.0 {
        // 입술이 둥글어 좁아진 줄은 바로 아래의 반지름으로 채운다.
        let mut rows = rows.to_vec();
        let lip = rows[rim];
        rows[..rim].fill(lip);
        return Shape {
            radii: upward(&rows),
            below: 0.0,
            view,
        };
    }
    let n = rows.len() as isize;
    let fit = |y: usize| {
        (-1..=n)
            .map(|at| {
                let r = usize::try_from(at)
                    .ok()
                    .and_then(|i| rows.get(i))
                    .copied()
                    .unwrap_or(0.0);
                r.hypot((at - y as isize) as f64 / view)
            })
            .fold(f64::MAX, f64::min)
    };
    let fitted: Vec<f64> = (rim..rows.len()).map(fit).collect();
    // 바닥 가운데보다 아래에서는 사진 아래쪽 끝이 타원의 크기를 정해 `1 / view`로 가파르게 넓어진다.
    let step = (rows.len() / 100).max(3);
    let from_bottom = upward(&fitted);
    let below = (0..from_bottom.len().saturating_sub(step))
        .find(|&i| (from_bottom[i + step] - from_bottom[i]) * view < 0.6 * step as f64)
        .unwrap_or(0);
    Shape {
        radii: upward(&fitted[..fitted.len() - below]),
        below: below as f64,
        view,
    }
}

/// 내려다본 각도의 사인값과 입구 가운데가 있는 줄. 위쪽이 입구로 보이지 않으면 `None`.
fn rim_view(rows: &[f64]) -> Option<(f64, usize)> {
    let step = (rows.len() / 100).max(3);
    let end = (0..rows.len() - step).find(|&i| rows[i + step] - rows[i] < step as f64)?;
    let r = rows[end];
    // 둥글린 입술은 타원이 아니다.
    if end as f64 <= (0.02 * rows.len() as f64).max(0.03 * r) {
        return Some((0.0, end));
    }
    // 기울기가 1인 타원 위의 점: 깊이/반지름 = k(1-v)/√(1-v²), v = k/√(1+k²)
    let ratio = |k: f64| {
        let v = k / k.hypot(1.0);
        k * (1.0 - v) / (1.0 - v * v).sqrt()
    };
    let seen = end as f64 / r;
    let (mut low, mut high) = (0.0, MAX_VIEW);
    if ratio(high) < seen {
        return None;
    }
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if ratio(middle) < seen {
            low = middle;
        } else {
            high = middle;
        }
    }
    let k = low;
    let v = k / k.hypot(1.0);
    let (radius, depth) = (r / (1.0 - v * v).sqrt(), end as f64 / (1.0 - v));
    // 어깨가 둥근 기물의 윗부분은 타원보다 천천히 넓어진다.
    let on_ellipse = [0.25, 0.5].iter().all(|&t| {
        let expected = radius * (1.0f64 - (1.0 - t) * (1.0 - t)).sqrt();
        let actual = rows[(depth * t) as usize];
        (actual - expected).abs() < 0.1 * radius
    });
    if on_ellipse {
        Some((k, depth.round() as usize))
    } else {
        // 타원이 아니어도 금방 넓어지면 물결진 입구로 본다.
        (end * 16 < rows.len()).then_some((0.0, end))
    }
}

impl Shape {
    /// 바깥 선의 점들과 굽의 높이.
    fn outer(&self) -> Result<(Vec<P>, Option<f64>), GeometryError> {
        let n = self.radii.len();
        if n < 16 {
            return fail("옆모습이 보이지 않습니다. 더 정면에서 찍은 사진을 써 주세요");
        }
        let tall = 1.0 / (1.0 - self.view * self.view).sqrt();
        // 바닥과 입술의 둥근 모서리는 형상을 만들 때 따로 넣으므로, 조금 안쪽의 선을 이어 쓴다.
        let edge = (n / 70).max(1);
        let slope = (self.radii[edge] - self.radii[4 * edge]) / (3 * edge) as f64;
        let steady: Vec<f64> = (0..n)
            .map(|i| match i {
                i if i < edge => self.radii[edge] + slope.clamp(-1.0, 1.0) * (edge - i) as f64,
                i => self.radii[i.min(n - 1 - edge)],
            })
            .collect();
        let window = n / 120;
        let line: Vec<P> = (0..n)
            .map(|i| {
                let reach = window.min(i).min(n - 1 - i);
                let near = &steady[i - reach..=i + reach];
                let r = near.iter().sum::<f64>() / near.len() as f64;
                [r, i as f64 * n as f64 / (n - 1) as f64 * tall]
            })
            .collect();
        if line.iter().any(|p| p[0] < 2.0) {
            return fail("윤곽이 끊겨 있습니다. 경계 민감도를 바꿔 보세요");
        }
        Ok((simplify(&line), foot(&line)))
    }
}

/// 곧게 선 부분 위에서 갑자기 벌어지면 굽으로 본다.
fn foot(line: &[P]) -> Option<f64> {
    let widest = line.iter().map(|p| p[0]).fold(0.0, f64::max);
    let (base, height) = (line[0][0], line[line.len() - 1][1]);
    let flare = line.iter().position(|p| p[0] > base + 0.03 * widest)?;
    let top = line[flare][1];
    let after = line.iter().find(|p| p[1] >= top + 0.08 * widest)?;
    let straight = line[flare / 2][0] < base + 0.012 * widest;
    // 처음부터 벌어지는 원뿔이 아니라 도중에 확 벌어져야 한다.
    let before = (line[flare][0] - base) / top;
    let growth = after[0] - line[flare][0];
    let opens = growth > 0.04 * widest && growth > 2.5 * before * (after[1] - top);
    (straight && opens && top > 0.02 * height && top < 0.25 * height).then_some(top)
}

/// 곡선이 `line`에서 벗어나는 가장 먼 곳에 점을 더해 가며 적은 점으로 옮긴다.
fn simplify(line: &[P]) -> Vec<P> {
    let last = line.len() - 1;
    let size = line[last][1].max(line.iter().map(|p| p[0]).fold(0.0, f64::max));
    let mut picked = vec![0, last / 2, last];
    let spacing = (last / 25).max(2);
    while picked.len() < MAX_POINTS {
        let points: Vec<P> = picked.iter().map(|&i| line[i]).collect();
        let curve = smooth(&points);
        let worst = (0..=last)
            .filter(|i| picked.iter().all(|p| p.abs_diff(*i) >= spacing))
            .map(|i| (distance(line[i], &curve), i))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match worst {
            Some((gap, i)) if gap > 0.006 * size => {
                picked.push(i);
                picked.sort_unstable();
            }
            _ => break,
        }
    }
    picked.into_iter().map(|i| line[i]).collect()
}

fn distance(p: P, line: &[P]) -> f64 {
    line.windows(2)
        .map(|w| {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let v = [p[0] - w[0][0], p[1] - w[0][1]];
            let l = d[0] * d[0] + d[1] * d[1];
            let t = if l > 0.0 {
                ((v[0] * d[0] + v[1] * d[1]) / l).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (v[0] - t * d[0]).hypot(v[1] - t * d[1])
        })
        .fold(f64::MAX, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 480;
    const TALL: f64 = 300.0;

    /// 높이 0~1에서 반지름(픽셀)을 주는 기물.
    type Form = fn(f64) -> f64;
    const CUP: Form = |t| 85.0 + 40.0 * t * (2.0 - t);
    const VASE: Form = |t| 60.0 + 55.0 * (t * 3.6).sin();

    struct Scene {
        form: Form,
        tilt: f64,
        view: f64,
        handle: bool,
    }

    const PLAIN: Scene = Scene {
        form: CUP,
        tilt: 0.0,
        view: 0.0,
        handle: false,
    };

    impl Scene {
        fn covers(&self, x: f64, y: f64) -> bool {
            let (sin, cos) = self.tilt.sin_cos();
            // 회전축과 바닥이 원점인 좌표
            let (dx, dy) = (x - 230.0, y - 240.0);
            let (u, v) = (cos * dx + sin * dy, TALL / 2.0 + sin * dx - cos * dy);
            let squash = (1.0 - self.view * self.view).sqrt();
            let body = if self.view == 0.0 {
                (0.0..=TALL).contains(&v) && u.abs() <= (self.form)(v / TALL)
            } else {
                (0..=150).any(|i| {
                    let t = i as f64 / 150.0;
                    let r = (self.form)(t);
                    let e = (v - t * TALL * squash) / self.view;
                    u * u + e * e <= r * r
                })
            };
            let ring = ((u - 110.0) / 75.0).hypot((v - 160.0) / 90.0);
            body || (self.handle && u > 0.0 && (0.78..=1.0).contains(&ring))
        }

        fn draw(&self, paint: impl Fn(bool, usize, usize) -> [u8; 4]) -> Photo {
            let rgba = (0..SIZE * SIZE)
                .flat_map(|i| {
                    let (x, y) = (i % SIZE, i / SIZE);
                    paint(self.covers(x as f64 + 0.5, y as f64 + 0.5), x, y)
                })
                .collect();
            Photo::new(SIZE, SIZE, rgba).unwrap()
        }

        /// 찾은 바깥 선이 원래 모양에서 가장 크게 벗어난 정도(픽셀).
        fn error(&self, trace: &Trace) -> f64 {
            let line = smooth(&trace.outer);
            let height = line[line.len() - 1][1];
            line.iter()
                .map(|p| (p[0] - (self.form)((p[1] / TALL).min(1.0))).abs())
                .fold((height - TALL).abs(), f64::max)
        }
    }

    /// 잡티와 벽·탁자 경계, 옆으로 어두워지는 배경.
    fn studio(on: bool, x: usize, y: usize) -> [u8; 4] {
        let grain = ((x * 7919 + y * 104_729) % 11) as i32 - 5;
        let shade = x as i32 / 24;
        let base = match (on, y > 330) {
            (true, _) => [150 - shade * 2, 105 - shade, 80],
            (_, true) => [205 - shade, 190 - shade, 170 - shade],
            _ => [228 - shade, 230 - shade, 233 - shade],
        };
        let [r, g, b] = base.map(|v: i32| (v + grain).clamp(0, 255) as u8);
        [r, g, b, 255]
    }

    fn near(scene: &Scene, trace: &Trace, limit: f64) {
        let error = scene.error(trace);
        assert!(error < limit, "{error}: {trace:?}");
        assert!(trace.outer.len() <= MAX_POINTS);
    }

    #[test]
    fn follows_a_cup_and_a_vase() {
        for form in [CUP, VASE] {
            let scene = Scene { form, ..PLAIN };
            let trace = scene.draw(studio).trace(0.5).unwrap();
            near(&scene, &trace, 4.0);
            assert!(trace.view == 0.0 && !trace.lopsided && !trace.cropped);
        }
    }

    #[test]
    fn matrix_places_the_photo_on_the_section() {
        for tilt in [0.0, 0.07, -0.1] {
            let scene = Scene { tilt, ..PLAIN };
            let trace = scene.draw(studio).trace(0.5).unwrap();
            near(&scene, &trace, 5.0);
            // 기물 가운데는 축 위의 절반 높이에 온다.
            let [a, b, c, d, e, f] = trace.matrix;
            let at = [a * 230.0 + c * 240.0 + e, b * 230.0 + d * 240.0 + f];
            assert!(at[0].abs() < 3.0 && (at[1] - 150.0).abs() < 3.0, "{at:?}");
            // 기물의 위쪽 방향은 높이 방향이 된다.
            let up = [
                a * tilt.sin() - c * tilt.cos(),
                b * tilt.sin() - d * tilt.cos(),
            ];
            assert!(up[0].abs() < 0.02 && (up[1] - 1.0).abs() < 0.02, "{up:?}");
        }
    }

    #[test]
    fn leaves_out_a_handle() {
        let scene = Scene {
            handle: true,
            ..PLAIN
        };
        let trace = scene.draw(studio).trace(0.5).unwrap();
        near(&scene, &trace, 4.0);
        assert!(trace.lopsided);
    }

    #[test]
    fn undoes_a_view_from_above() {
        const JAR: Form = |t| 90.0 + 30.0 * (t * 3.0).sin();
        for (form, view) in [(CUP, 0.18), (CUP, 0.3), (JAR, 0.2)] {
            let scene = Scene {
                form,
                view,
                ..PLAIN
            };
            let trace = scene.draw(studio).trace(0.5).unwrap();
            assert!((trace.view - view).abs() < 0.04, "{} {view}", trace.view);
            near(&scene, &trace, 7.0);
        }
        // 입구가 좁거나 각도가 작으면 둥근 입술과 구별할 수 없어 정면으로 본다.
        let narrow = Scene {
            form: VASE,
            view: 0.2,
            ..PLAIN
        };
        let trace = narrow.draw(studio).trace(0.5).unwrap();
        assert_eq!(trace.view, 0.0);
    }

    #[test]
    fn reads_line_drawings_and_clear_backgrounds() {
        let drawing = PLAIN.draw(|_, x, y| {
            let around = [(0, 0), (3, 0), (0, 3), (3, 3)]
                .map(|(i, j)| PLAIN.covers((x + i) as f64, (y + j) as f64));
            let ink = around.contains(&true) && around.contains(&false);
            let v = if ink { 40 } else { 250 };
            [v, v, v, 255]
        });
        near(&PLAIN, &drawing.trace(0.5).unwrap(), 6.0);
        let cutout = PLAIN.draw(|on, _, _| [240, 240, 240, if on { 255 } else { 0 }]);
        near(&PLAIN, &cutout.trace(0.5).unwrap(), 4.0);
    }

    #[test]
    fn finds_a_foot_only_under_a_flare() {
        let footed: Form = |t| {
            if t < 0.1 {
                55.0
            } else {
                55.0 + 110.0 * ((t - 0.1) / 0.9).sqrt()
            }
        };
        let foot = |form| {
            let scene = Scene { form, ..PLAIN };
            scene.draw(studio).trace(0.5).unwrap().foot
        };
        let height = foot(footed).unwrap();
        assert!((height - 30.0).abs() < 6.0, "{height}");
        assert_eq!(foot(CUP), None);
        assert_eq!(foot(VASE), None);
        assert_eq!(foot(|t| 50.0 + 100.0 * t), None);
    }

    #[test]
    fn crop_isolates_one_of_two_pots_and_explains_failures() {
        let two = PLAIN.draw(|on, x, y| {
            let other = x > 400 && y > 60 && y < 460;
            studio(on || other, x, y)
        });
        let trace = two.crop([60, 40, 335, 420]).unwrap().trace(0.5).unwrap();
        near(&PLAIN, &trace, 4.0);
        let blank = PLAIN.draw(|_, _, _| [200, 200, 200, 255]);
        assert!(matches!(
            blank.trace(0.5),
            Err(GeometryError::Untraceable(_))
        ));
        assert!(blank.crop([470, 0, 100, 100]).is_err());
    }
}
