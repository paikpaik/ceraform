//! 고리마다 놓인 점을 지나는 매끈한 겉면과, 거기서 두께만큼 들어간 안쪽 면으로 만든 기물.
//!
//! 겉면은 둘레 방향으로 닫히고 위아래로 열린 삼차 스플라인 곡면이다. 두 방향 모두 곡률까지 이어진다.

use crate::bvh::Bvh;
use crate::loft::loft_between;
use crate::mesh::{cross, dot, sub};
use crate::polygon::{is_simple, signed_area, triangulate};
use crate::{positive, self_intersects, thinnest, GeometryError, TriangleMesh};

type V = [f64; 3];

/// 표면을 나누는 간격(mm)
const STEP_MM: f64 = 3.0;
/// 점 사이를 나누는 수의 범위
const STEPS: [usize; 2] = [5, 24];
const LIP_STEPS: usize = 10;
/// 입술이 솟는 방향을 옆으로 고르게 하는 횟수
const LIP_SMOOTHING: usize = 24;
const CORNER_STEPS: usize = 6;
/// 바닥판과 만나는 벽이 이보다 누우면 바닥과 벽을 가를 수 없다.
const FLATTEST: f64 = 0.15;
/// 정한 두께의 이 비율보다 얇은 곳이 생기면 만들지 않는다.
const THINNEST: f64 = 0.6;
/// 입구 안쪽 둘레가 바깥의 이 비율보다 촘촘해지면 입술에 주름이 진다.
const PINCHED: f64 = 0.4;
/// 모든 점이 이보다 적게 움직이면 다 펴진 것으로 본다.
const STILL_MM: f64 = 0.01;
/// 접힌 곳을 펼 때 벽이 두꺼워지는 쪽으로 고르는 정도. 작을수록 정한 두께에 가깝고, 클수록 잘 펴진다.
const SOFT: [f64; 4] = [0.1, 0.3, 0.6, 1.0];

fn failed(reason: &'static str) -> GeometryError {
    GeometryError::InvalidProfile(reason)
}
const KINKED: &str = "겉면이 접힌 곳이 있습니다. 점을 벌려 주세요";
const NARROW: &str =
    "벽이 서로 닿을 만큼 좁거나 겉면이 꼬인 곳이 있습니다. 점을 벌리거나 벽을 얇게 해 주세요";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreeformSpec<'a> {
    /// 바닥에서 입구까지의 고리. 점은 위에서 볼 때 +X에서 시작해 반시계 방향으로 놓이고, 고리마다 개수가 같다.
    pub rings: &'a [Vec<V>],
    /// 바닥 쪽 벽 두께
    pub wall: f64,
    /// 입구 쪽 벽 두께. 사이는 고르게 바뀐다.
    pub rim: f64,
    pub floor: f64,
    /// 안쪽 바닥과 벽이 만나는 구석을 둥글리는 크기
    pub corner: f64,
}

/// 자유형 기물.
#[derive(Debug, Clone, PartialEq)]
pub struct Freeform {
    /// 겉의 바닥 둘레에서 입술을 넘어 안쪽 바닥 둘레까지 차례로 이은 고리
    rings: Vec<Vec<V>>,
    /// 입술에서 가장 높은 고리의 번호
    crest: usize,
}

fn add(a: V, b: V, k: f64) -> V {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

fn unit(v: V) -> Option<V> {
    let length = dot(v, v).sqrt();
    (length > 1e-9).then(|| v.map(|c| c / length))
}

/// 위에서 본 좌표. 반시계 방향이 양의 넓이가 된다.
fn flat(ring: &[V]) -> Vec<[f64; 2]> {
    ring.iter().map(|p| [p[0], -p[2]]).collect()
}

/// 매듭에서의 값을 매듭에서의 기울기로 옮기는 삼차 스플라인. 두 번째 미분까지 이어진다.
struct Spline {
    /// 닫힌 곡선이면 처음으로 돌아온 매듭까지 담는다.
    knots: Vec<f64>,
    slopes: Vec<Vec<f64>>,
}

impl Spline {
    fn new(gaps: &[f64], closed: bool) -> Self {
        let mut knots = vec![0.0];
        for gap in gaps {
            knots.push(knots[knots.len() - 1] + gap);
        }
        let n = if closed { gaps.len() } else { gaps.len() + 1 };
        // 왼쪽은 기울기의 계수, 오른쪽은 값의 계수
        let mut rows = vec![vec![0.0; 2 * n]; n];
        for (a, gap) in gaps.iter().enumerate() {
            let b = (a + 1) % n;
            for (row, other) in [(a, b), (b, a)] {
                rows[row][row] += 2.0 / gap;
                rows[row][other] += 1.0 / gap;
                rows[row][n + b] += 3.0 / (gap * gap);
                rows[row][n + a] -= 3.0 / (gap * gap);
            }
        }
        for i in 0..n {
            let pivot = rows[i][i];
            rows[i].iter_mut().for_each(|v| *v /= pivot);
            let lead = rows[i].clone();
            for (k, row) in rows.iter_mut().enumerate() {
                let by = row[i];
                if k != i && by != 0.0 {
                    row.iter_mut().zip(&lead).for_each(|(v, l)| *v -= by * l);
                }
            }
        }
        Self {
            knots,
            slopes: rows.into_iter().map(|row| row[n..].to_vec()).collect(),
        }
    }

    fn slopes(&self, values: &[V]) -> Vec<V> {
        let slope = |row: &Vec<f64>| {
            row.iter()
                .zip(values)
                .fold([0.0; 3], |sum, (k, v)| add(sum, *v, *k))
        };
        self.slopes.iter().map(slope).collect()
    }

    /// 값과 기울기
    fn at(&self, values: &[V], slopes: &[V], x: f64) -> (V, V) {
        let i = self
            .knots
            .partition_point(|k| *k <= x)
            .clamp(1, self.knots.len() - 1)
            - 1;
        let h = self.knots[i + 1] - self.knots[i];
        let t = (x - self.knots[i]) / h;
        let j = (i + 1) % values.len();
        let (a, b, ma, mb) = (values[i], values[j], slopes[i], slopes[j]);
        let (t2, t3) = (t * t, t * t * t);
        (
            [0, 1, 2].map(|c| {
                (2.0 * t3 - 3.0 * t2 + 1.0) * a[c]
                    + (t3 - 2.0 * t2 + t) * h * ma[c]
                    + (3.0 * t2 - 2.0 * t3) * b[c]
                    + (t3 - t2) * h * mb[c]
            }),
            [0, 1, 2].map(|c| {
                (6.0 * t2 - 6.0 * t) / h * (a[c] - b[c])
                    + (3.0 * t2 - 4.0 * t + 1.0) * ma[c]
                    + (3.0 * t2 - 2.0 * t) * mb[c]
            }),
        )
    }

    /// 매듭 사이를 고르게 나눈 자리. 닫힌 곡선이면 처음으로 돌아온 끝은 뺀다.
    fn samples(&self, steps: &[usize], closed: bool) -> Vec<f64> {
        let mut out: Vec<f64> = (0..steps.len())
            .flat_map(|i| {
                let (from, to) = (self.knots[i], self.knots[i + 1]);
                (0..steps[i]).map(move |s| from + (to - from) * s as f64 / steps[i] as f64)
            })
            .collect();
        if !closed {
            out.push(self.knots[self.knots.len() - 1]);
        }
        out
    }
}

fn distance(a: V, b: V) -> f64 {
    let d = sub(b, a);
    dot(d, d).sqrt()
}

/// 둘레의 한 자리를 따라 아래에서 위로 가는 겉면의 세로줄
struct Column<'a> {
    up: &'a Spline,
    points: Vec<V>,
    rises: Vec<V>,
    /// 둘레 방향 기울기와 그것의 세로 변화
    arounds: Vec<V>,
    twists: Vec<V>,
}

impl Column<'_> {
    /// 겉면의 점과 위쪽 방향, 바깥 방향. 바닥보다 아래는 벽을 곧게 늘여 읽는다.
    fn at(&self, v: f64) -> Option<(V, V, V)> {
        let (p, rise) = self.up.at(&self.points, &self.rises, v.max(0.0));
        let (around, _) = self.up.at(&self.arounds, &self.twists, v.max(0.0));
        let out = unit(cross(around, rise))?;
        Some((add(p, rise, v.min(0.0)), rise, out))
    }
}

pub fn freeform(spec: &FreeformSpec) -> Result<Freeform, GeometryError> {
    let FreeformSpec {
        rings,
        wall,
        rim,
        floor,
        corner,
    } = *spec;
    positive(wall, "벽 두께")?;
    positive(rim, "입구 두께")?;
    positive(floor, "바닥 두께")?;
    let columns = rings.first().map_or(0, Vec::len);
    if rings.len() < 2 || columns < 3 || rings.iter().any(|ring| ring.len() != columns) {
        return Err(failed(
            "고리는 둘 이상, 고리마다 점은 셋 이상이고 개수가 같아야 합니다",
        ));
    }
    if rings[0].iter().any(|p| p[1].abs() > 1e-6) {
        return Err(failed("맨 아래 고리의 점은 높이가 0이어야 합니다"));
    }
    // 간격의 제곱근으로 매듭을 놓아야 점이 고르지 않아도 곡선이 부풀지 않는다.
    let mean = |lengths: &dyn Fn(usize) -> f64, count: usize| -> f64 {
        (0..count).map(lengths).sum::<f64>() / count as f64
    };
    let around_gaps: Vec<f64> = (0..columns)
        .map(|j| {
            mean(
                &|i| distance(rings[i][j], rings[i][(j + 1) % columns]).sqrt(),
                rings.len(),
            )
        })
        .collect();
    let up_gaps: Vec<f64> = (0..rings.len() - 1)
        .map(|i| mean(&|j| distance(rings[i][j], rings[i + 1][j]).sqrt(), columns))
        .collect();
    if around_gaps.iter().chain(&up_gaps).any(|gap| *gap < 0.1) {
        return Err(failed("점이 서로 겹쳐 있습니다"));
    }
    let steps = |gaps: &[f64]| -> Vec<usize> {
        gaps.iter()
            .map(|gap| ((gap * gap / STEP_MM).ceil() as usize).clamp(STEPS[0], STEPS[1]))
            .collect()
    };
    let around = Spline::new(&around_gaps, true);
    let up = Spline::new(&up_gaps, false);
    let ring_slopes: Vec<Vec<V>> = rings.iter().map(|ring| around.slopes(ring)).collect();
    let lines: Vec<Column> = around
        .samples(&steps(&around_gaps), true)
        .into_iter()
        .map(|u| {
            let (points, arounds): (Vec<V>, Vec<V>) = rings
                .iter()
                .zip(&ring_slopes)
                .map(|(ring, slopes)| around.at(ring, slopes, u))
                .unzip();
            Column {
                rises: up.slopes(&points),
                twists: up.slopes(&arounds),
                up: &up,
                points,
                arounds,
            }
        })
        .collect();

    let heights = up.samples(&steps(&up_gaps), false);
    let top = heights[heights.len() - 1];
    let kinked = || failed(KINKED);
    let grid = |at: &dyn Fn(&Column, usize) -> Option<V>, rows: usize| -> Option<Vec<Vec<V>>> {
        (0..rows)
            .map(|i| lines.iter().map(|line| at(line, i)).collect())
            .collect()
    };
    let outer = grid(&|line, i| Some(line.at(heights[i])?.0), heights.len()).ok_or_else(kinked)?;
    if outer.iter().flatten().any(|p| p[1] < -0.05) {
        return Err(failed(
            "벽이 바닥보다 아래로 내려간 곳이 있습니다. 둘째 고리를 올리거나 안으로 옮겨 주세요",
        ));
    }
    let base = flat(&outer[0]);
    if signed_area(&base) <= 0.0 || !is_simple(&base) {
        return Err(failed("바닥 둘레가 꼬였거나 뒤집혔습니다"));
    }

    let thick = |v: f64| wall + (rim - wall) * (v / top).clamp(0.0, 1.0);
    // 세로줄마다 안쪽 바닥과 만나는 자리와 구석의 둥근 부분이 끝나는 자리
    let feet: Vec<[f64; 2]> = lines
        .iter()
        .map(|line| foot(line, &heights, &thick, floor, corner))
        .collect::<Result<_, _>>()?;
    let rows = CORNER_STEPS + heights.len();
    let place = |line: usize, i: usize| {
        let [from, to] = feet[line];
        if i < CORNER_STEPS {
            from + (to - from) * i as f64 / CORNER_STEPS as f64
        } else {
            to + (top - to) * (i - CORNER_STEPS) as f64 / (heights.len() - 1) as f64
        }
    };
    let mut inner = Vec::with_capacity(rows);
    let mut depths = Vec::with_capacity(rows);
    for i in 0..rows {
        let mut ring = Vec::with_capacity(lines.len());
        let mut depth = Vec::with_capacity(lines.len());
        for (j, line) in lines.iter().enumerate() {
            let v = place(j, i);
            let (p, _, out) = line.at(v).ok_or_else(kinked)?;
            ring.push(add(p, out, -thick(v)));
            depth.push(thick(v));
        }
        inner.push(ring);
        depths.push(depth);
    }
    let least = THINNEST * wall.min(rim).min(floor);
    let skin = Skin::new(&outer);
    let mut refused = failed(NARROW);
    for soft in SOFT {
        let mut inner = inner.clone();
        let creased = unfold_creases(&mut inner, &depths, &skin, &outer[outer.len() - 1], soft);
        match closed(&outer, inner, &lines, top, corner, least) {
            Err(reason) if creased => refused = reason,
            made => return made,
        }
    }
    Err(refused)
}

/// 겉면과 안쪽 면을 반원 입술로 잇는다. 스스로 닿거나 `least`보다 얇은 곳이 있으면 거절한다.
fn closed(
    outer: &[Vec<V>],
    mut inner: Vec<Vec<V>>,
    lines: &[Column],
    top: f64,
    corner: f64,
    least: f64,
) -> Result<Freeform, GeometryError> {
    let kinked = || failed(KINKED);
    if corner > 0.0 {
        round_corner(&mut inner)?;
    }
    let mut rings = outer.to_vec();
    let edge = rings.len() - 1;
    let brim = &inner[inner.len() - 1];
    let mut rises = lines
        .iter()
        .map(|line| unit(line.at(top)?.1))
        .collect::<Option<Vec<V>>>()
        .ok_or_else(kinked)?;
    // 급히 꺾인 자리에서 옆 줄과 방향이 어긋나면 입술에 주름이 진다.
    for _ in 0..LIP_SMOOTHING {
        rises = (0..rises.len())
            .map(|j| {
                let n = rises.len();
                add(
                    add(rises[j], rises[(j + 1) % n], 0.5),
                    rises[(j + n - 1) % n],
                    0.5,
                )
                .map(|c| c / 2.0)
            })
            .collect();
    }
    let mut lip = vec![Vec::new(); LIP_STEPS - 1];
    for (j, rise) in rises.iter().enumerate() {
        let across = sub(rings[edge][j], brim[j]).map(|c| c / 2.0);
        let half = dot(across, across).sqrt();
        let along = unit(across).ok_or_else(kinked)?;
        let above = unit(add(*rise, along, -dot(*rise, along))).ok_or_else(kinked)?;
        let center = add(brim[j], across, 1.0);
        for (s, ring) in lip.iter_mut().enumerate() {
            let (sin, cos) = (std::f64::consts::PI * (s + 1) as f64 / LIP_STEPS as f64).sin_cos();
            ring.push(add(add(center, across, cos), above, half * sin));
        }
    }
    rings.extend(lip);
    rings.extend(inner.into_iter().rev());
    let made = Freeform {
        rings,
        crest: edge + LIP_STEPS / 2,
    };
    let mesh = made.mesh()?;
    if self_intersects(&mesh)? || thinnest(&mesh).is_none_or(|(thin, _)| thin < least) {
        return Err(failed(NARROW));
    }
    Ok(made)
}

fn foot(
    line: &Column,
    heights: &[f64],
    thick: &dyn Fn(f64) -> f64,
    floor: f64,
    corner: f64,
) -> Result<[f64; 2], GeometryError> {
    let kinked = || failed(KINKED);
    let inside = |v: f64| -> Result<V, GeometryError> {
        let (p, _, out) = line.at(v).ok_or_else(kinked)?;
        Ok(add(p, out, -thick(v)))
    };
    let start = inside(0.0)?[1];
    let from = if start > floor {
        // 낮게 누운 벽은 두께 때문에 안쪽 면이 바닥보다 위에서 시작한다. 벽을 아래로 늘여 만나게 한다.
        let (_, rise, _) = line.at(0.0).ok_or_else(kinked)?;
        if rise[1] < FLATTEST * dot(rise, rise).sqrt() {
            return Err(failed(
                "바닥에서 벽이 너무 누워 올라갑니다. 둘째 고리를 올리거나 바닥을 넓혀 주세요",
            ));
        }
        (floor - start) / rise[1]
    } else {
        let mut last = 0.0;
        let mut above = None;
        for &v in &heights[1..] {
            if inside(v)?[1] > floor {
                above = Some(v);
                break;
            }
            last = v;
        }
        let mut high = above.ok_or(GeometryError::InvalidDimension("바닥 두께"))?;
        for _ in 0..40 {
            let middle = (last + high) / 2.0;
            if inside(middle)?[1] > floor {
                high = middle;
            } else {
                last = middle;
            }
        }
        high
    };
    let top = heights[heights.len() - 1];
    let (_, rise, _) = line.at(from).ok_or_else(kinked)?;
    let reach = corner.max(STEP_MM) / dot(rise, rise).sqrt();
    Ok([from, from + reach.min((top - from) * 0.5)])
}

/// 두께보다 급하게 휜 곳에서는 안쪽 면이 스스로 접힌다. 접힌 자리를 매끈한 막으로 갈아 끼운 뒤,
/// 겉면에서 두께만큼 떨어질 때까지 고르며 밀어낸다. 접힌 자리가 없으면 `false`.
///
/// 흙에서도 그런 구석의 안쪽은 겉보다 둥글고 벽은 두꺼워진다.
fn unfold_creases(
    inner: &mut [Vec<V>],
    depths: &[Vec<f64>],
    skin: &Skin,
    edge: &[V],
    soft: f64,
) -> bool {
    let (rows, n) = (inner.len(), inner[0].len());
    let mut held: Vec<Vec<Held>> = inner
        .iter()
        .map(|ring| ring.iter().map(|p| skin.held(*p, f64::INFINITY)).collect())
        .collect();
    let mut loose: Vec<Vec<bool>> = (0..rows)
        .map(|i| {
            (0..n)
                .map(|j| {
                    let mut faces = [i.saturating_sub(1), i.min(rows - 2)].into_iter();
                    let k = (j + 1) % n;
                    // 접힌 칸은 면이 바깥이 아니라 엉뚱한 쪽을 본다.
                    let step = sub(edge[k], edge[j]);
                    let pinched = i + 1 == rows
                        && dot(sub(inner[i][k], inner[i][j]), step) < PINCHED * dot(step, step);
                    pinched
                        || held[i][j].gap < depths[i][j] * 0.95
                        || faces.any(|i| {
                            let face = cross(
                                sub(inner[i + 1][k], inner[i][j]),
                                sub(inner[i + 1][j], inner[i][k]),
                            );
                            dot(face, held[i][j].inward) > -0.1 * dot(face, face).sqrt()
                        })
                })
                .collect()
        })
        .collect();
    if !loose.iter().flatten().any(|l| *l) {
        return false;
    }
    // 펴질 자리가 있도록 둘레의 점도 함께 움직인다.
    for _ in 0..5 {
        let old = loose.clone();
        for i in 0..rows {
            for j in 0..n {
                loose[i][j] |= old[i][(j + 1) % n]
                    || old[i][(j + n - 1) % n]
                    || (i > 0 && old[i - 1][j])
                    || (i + 1 < rows && old[i + 1][j]);
            }
        }
    }
    let spots: Vec<(usize, usize)> = (0..rows)
        .flat_map(|i| (0..n).map(move |j| (i, j)))
        .filter(|&(i, j)| loose[i][j])
        .collect();
    let middle = |inner: &[Vec<V>], i: usize, j: usize| {
        let sides = add(inner[i][(j + 1) % n], inner[i][(j + n - 1) % n], 1.0);
        // 바닥과 입구의 둘레는 옆으로만 고른다.
        if i == 0 || i + 1 == rows {
            return sides.map(|c| c / 2.0);
        }
        add(add(sides, inner[i - 1][j], 1.0), inner[i + 1][j], 1.0).map(|c| c / 4.0)
    };
    for _ in 0..150 {
        for &(i, j) in &spots {
            inner[i][j] = middle(inner, i, j);
        }
    }
    for &(i, j) in &spots {
        held[i][j] = skin.held(inner[i][j], f64::INFINITY);
    }
    for _ in 0..100 {
        let mut far: f64 = 0.0;
        for &(i, j) in &spots {
            let (p, depth) = (inner[i][j], depths[i][j]);
            let Held { near, inward, .. } = held[i][j];
            let ease = sub(middle(inner, i, j), p);
            // 면을 따라서는 마음껏 고르고, 벽을 두껍게 만드는 쪽으로는 조금만 고른다.
            let moved = add(add(p, ease, 1.0), inward, (soft - 1.0) * dot(ease, inward));
            // 앞서 찾은 자리보다 먼 겉면은 볼 필요가 없다.
            let now = skin.held(moved, distance(moved, near) + 1e-6);
            let share = if now.gap < depth { 1.0 } else { 1.0 - soft };
            let mut next = add(moved, now.inward, (depth - now.gap) * share);
            if i == 0 {
                next[1] = p[1];
            }
            far = far.max(distance(p, next));
            inner[i][j] = next;
            held[i][j] = now;
        }
        if far < STILL_MM {
            break;
        }
    }
    true
}

/// 겉면에서 가장 가까운 자리를 찾는다.
struct Skin {
    mesh: TriangleMesh,
    tree: Bvh,
}

impl Skin {
    fn new(rings: &[Vec<V>]) -> Self {
        let mesh = loft_between(rings, [&[], &[]]);
        let tree = Bvh::new(&mesh.positions, &mesh.indices);
        Self { mesh, tree }
    }

    /// `within`보다 가까운 겉면이 있어야 한다.
    fn held(&self, p: V, within: f64) -> Held {
        let (near, t) = self
            .tree
            .nearest(&self.mesh.positions, &self.mesh.indices, p, within)
            .expect("찾는 범위에 겉면이 있다");
        let [a, b, c] = self.mesh.indices[t as usize].map(|i| self.mesh.positions[i as usize]);
        let out = unit(cross(sub(b, a), sub(c, a))).unwrap_or([0.0, 1.0, 0.0]);
        let away = sub(p, near);
        let gap = dot(away, away).sqrt();
        if dot(away, out) >= 0.0 || gap < 1e-6 {
            Held {
                near,
                gap: -gap,
                inward: out.map(|c| -c),
            }
        } else {
            Held {
                near,
                gap,
                inward: away.map(|c| c / gap),
            }
        }
    }
}

/// 안쪽 면의 점에서 본 겉면
#[derive(Clone, Copy)]
struct Held {
    /// 가장 가까운 겉면의 점
    near: V,
    /// 거기까지의 거리. 겉면 밖이면 음수다.
    gap: f64,
    /// 겉면에서 멀어지는 방향
    inward: V,
}

/// 안쪽 바닥과 벽 사이의 구석을 둥글린다. 처음 `CORNER_STEPS` 고리를 바꾼다.
///
/// 바닥 둘레가 좁아 둥근 부분이 서로 부딪치는 곳에서는 그만큼 작게 둥글린다.
fn round_corner(inner: &mut [Vec<V>]) -> Result<(), GeometryError> {
    let n = inner[0].len();
    let bend = inner[0].clone();
    let end = inner[CORNER_STEPS].clone();
    let floor = (0..6)
        .find_map(|halved| {
            let share = 0.5_f64.powi(halved);
            shrunk(&bend, |j| share * distance(bend[j], end[j]))
        })
        .ok_or(failed(NARROW))?;
    for (i, ring) in inner.iter_mut().take(CORNER_STEPS).enumerate() {
        let t = i as f64 / CORNER_STEPS as f64;
        let u = 1.0 - t;
        for j in 0..n {
            ring[j] = [0, 1, 2]
                .map(|k| u * u * floor[j][k] + 2.0 * u * t * bend[j][k] + t * t * end[j][k]);
        }
    }
    Ok(())
}

/// 평평한 둘레를 안으로 `by`만큼 줄인다. 겹치는 곳은 고르게 펴고, 그래도 꼬이면 `None`.
fn shrunk(ring: &[V], by: impl Fn(usize) -> f64) -> Option<Vec<V>> {
    let n = ring.len();
    let sides = |ring: &[V], j: usize| (ring[(j + n - 1) % n], ring[(j + 1) % n]);
    let mut out = Vec::with_capacity(n);
    for j in 0..n {
        let (before, after) = sides(ring, j);
        let side = sub(after, before);
        out.push(add(ring[j], unit([-side[2], 0.0, side[0]])?, -by(j)));
    }
    for _ in 0..200 {
        let turned: Vec<bool> = (0..n)
            .map(|j| {
                let k = (j + 1) % n;
                let (old, new) = (sub(ring[k], ring[j]), sub(out[k], out[j]));
                dot(old, new) < 0.15 * dot(old, old)
            })
            .collect();
        if !turned.contains(&true) {
            break;
        }
        let old = out.clone();
        for j in 0..n {
            if (0..3).any(|k| turned[(j + k + n - 2) % n]) || turned[(j + 1) % n] {
                let (before, after) = sides(&old, j);
                out[j] = [0, 1, 2].map(|k| (before[k] + after[k]) / 2.0);
            }
        }
    }
    let seen = flat(&out);
    (signed_area(&seen) > 0.0 && is_simple(&seen)).then_some(out)
}

impl Freeform {
    pub fn mesh(&self) -> Result<TriangleMesh, GeometryError> {
        close(&self.rings)
    }

    /// 입술에서 가장 높은 곳까지의 안쪽 공간. 벽과 닿는 면은 기물의 안쪽 면과 정확히 같다.
    pub fn cavity(&self) -> Result<TriangleMesh, GeometryError> {
        let rings: Vec<_> = self.rings[self.crest..].iter().rev().cloned().collect();
        close(&rings)
    }

    /// 겉의 바닥 둘레 `[x, z]`
    pub fn base(&self) -> Vec<[f64; 2]> {
        self.rings[0].iter().map(|p| [p[0], p[2]]).collect()
    }
}

fn close(rings: &[Vec<V>]) -> Result<TriangleMesh, GeometryError> {
    let cap = |ring: &Vec<V>| triangulate(&flat(ring));
    let caps = [cap(&rings[0])?, cap(&rings[rings.len() - 1])?];
    Ok(loft_between(rings, [&caps[0], &caps[1]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::water;
    use std::f64::consts::{PI, TAU};

    /// 고리마다 `(높이, 자리마다의 반지름)`
    fn rings(count: usize, levels: &[f64], radius: impl Fn(usize, f64) -> f64) -> Vec<Vec<V>> {
        levels
            .iter()
            .enumerate()
            .map(|(i, y)| {
                (0..count)
                    .map(|j| {
                        let a = TAU * j as f64 / count as f64;
                        let r = radius(i, a);
                        [r * a.cos(), *y, -r * a.sin()]
                    })
                    .collect()
            })
            .collect()
    }

    fn spec(rings: &[Vec<V>]) -> FreeformSpec<'_> {
        FreeformSpec {
            rings,
            wall: 6.0,
            rim: 6.0,
            floor: 7.0,
            corner: 6.0,
        }
    }

    fn checked(spec: &FreeformSpec, case: &str) -> TriangleMesh {
        let made = freeform(spec).unwrap_or_else(|e| panic!("{case}: {e}"));
        let mesh = made.mesh().unwrap();
        assert_eq!(mesh.validate(), Ok(()), "{case}");
        assert_eq!(made.cavity().unwrap().validate(), Ok(()), "{case}");
        mesh
    }

    #[test]
    fn surface_passes_through_every_point_smoothly() {
        let gaps = [3.0, 5.0, 2.0, 4.0];
        for closed in [true, false] {
            let line = Spline::new(&gaps, closed);
            let count = if closed { 4 } else { 5 };
            let values: Vec<V> = (0..count)
                .map(|i| [(i * i) as f64, (7 * i % 5) as f64, -(i as f64)])
                .collect();
            let slopes = line.slopes(&values);
            for (i, value) in values.iter().enumerate() {
                assert!(distance(line.at(&values, &slopes, line.knots[i]).0, *value) < 1e-9);
            }
            // 매듭의 양쪽에서 기울기와 휘는 정도가 같다.
            for knot in &line.knots[1..4] {
                let slope = |x: f64| line.at(&values, &slopes, x).1;
                let e = 1e-5;
                let bend = |a: f64, b: f64| sub(slope(b), slope(a)).map(|c| c / (b - a));
                let gap = distance(
                    bend(knot - 2.0 * e, knot - e),
                    bend(knot + e, knot + 2.0 * e),
                );
                assert!(gap < 1e-3, "{closed} {knot} {gap}");
            }
        }
    }

    #[test]
    fn upright_cylinder_has_the_size_it_was_given() {
        let made = rings(8, &[0.0, 40.0, 80.0], |_, _| 40.0);
        let spec = FreeformSpec {
            corner: 0.0,
            ..spec(&made)
        };
        let mesh = checked(&spec, "원통");
        let (lo, hi) = mesh.bounds().unwrap();
        assert!((hi[1] - 83.0).abs() < 1e-6 && lo[1] == 0.0, "{hi:?}");
        assert!((hi[0] - 40.0).abs() < 0.05);
        let solid = PI * (40.0_f64.powi(2) * 80.0 - 34.0_f64.powi(2) * 73.0);
        // 반원 입술을 더한다.
        let lip = PI * 9.0 / 2.0 * TAU * 37.0;
        assert!((mesh.volume() / (solid + lip) - 1.0).abs() < 0.01);
        assert!((thinnest(&mesh).unwrap().0 - 6.0).abs() < 0.05);
    }

    #[test]
    fn walls_keep_their_thickness_in_uneven_shapes() {
        let levels = [0.0, 25.0, 55.0, 85.0];
        type Shape = fn(usize, f64) -> f64;
        let shapes: [(&str, Shape); 6] = [
            ("벌어진 볼", |i, _| 30.0 + 22.0 * i as f64),
            ("조약돌", |i, a| {
                [34.0, 58.0, 62.0, 44.0][i] * (1.0 + 0.18 * a.cos() + 0.1 * (2.0 * a).sin())
            }),
            ("물방울", |i, a| {
                [28.0, 44.0, 46.0, 40.0][i] * (1.0 + 0.55 * ((1.0 + a.cos()) / 2.0).powi(5))
            }),
            ("세 갈래", |i, a| {
                [40.0, 55.0, 55.0, 50.0][i] * (1.0 + 0.16 * (3.0 * a).cos())
            }),
            ("허리가 잘록함", |i, _| [48.0, 30.0, 34.0, 52.0][i]),
            ("낮게 누움", |i, _| [30.0, 70.0, 95.0, 105.0][i]),
        ];
        for (name, shape) in shapes {
            for count in [8, 12] {
                for (wall, rim) in [(6.0, 6.0), (9.0, 4.0)] {
                    let made = rings(count, &levels, shape);
                    let case = format!("{name} {count} {wall} {rim}");
                    let mesh = checked(
                        &FreeformSpec {
                            wall,
                            rim,
                            ..spec(&made)
                        },
                        &case,
                    );
                    let thin = thinnest(&mesh).unwrap().0;
                    assert!(thin > 0.93 * wall.min(rim), "{case}: {thin}");
                }
            }
        }
    }

    #[test]
    fn tight_noses_thicken_instead_of_folding() {
        // 끝이 두께보다 급하게 휜 잎 모양
        for (sharp, wall) in [(0.45, 6.0), (0.3, 8.0)] {
            let leaf = |i: usize, a: f64| {
                let (long, short) = ([60.0, 80.0, 90.0][i], [60.0, 80.0, 90.0][i] * sharp);
                long * short / (short * a.cos()).hypot(long * a.sin())
            };
            let made = rings(16, &[0.0, 22.0, 45.0], leaf);
            let case = format!("{sharp} {wall}");
            let mesh = checked(
                &FreeformSpec {
                    wall,
                    rim: wall,
                    ..spec(&made)
                },
                &case,
            );
            let thin = thinnest(&mesh).unwrap().0;
            assert!(thin > 0.93 * wall.min(7.0), "{case}: {thin}");
        }
    }

    /// 무작위로 흔든 기물은 만들어지거나 까닭을 말한다. 만들어졌으면 닫혀 있고 두께를 지킨다.
    #[test]
    fn shaken_vessels_are_sound_or_refused() {
        std::thread::scope(|scope| {
            for (shake, seed, least) in [(4.0, 7, 30), (6.5, 8, 29), (9.0, 9, 28)] {
                scope.spawn(move || shake_vessels(shake, seed, least));
            }
        });
    }

    fn shake_vessels(shake: f64, mut seed: u64, least: usize) {
        let mut random = || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as f64 / (1_u64 << 31) as f64 * 2.0 - 1.0
        };
        let mut built = 0;
        for case in 0..30 {
            let mut made = rings(8, &[0.0, 28.0, 58.0, 90.0], |i, _| {
                [36.0, 50.0, 48.0, 40.0][i]
            });
            for (i, p) in made
                .iter_mut()
                .enumerate()
                .flat_map(|(i, r)| r.iter_mut().map(move |p| (i, p)))
            {
                *p = [
                    p[0] + shake * random(),
                    p[1] + if i > 0 { shake * random() } else { 0.0 },
                    p[2] + shake * random(),
                ];
            }
            let Ok(vessel) = freeform(&spec(&made)) else {
                continue;
            };
            built += 1;
            let mesh = vessel.mesh().unwrap();
            assert_eq!(mesh.validate(), Ok(()), "{shake} {case}");
            let cavity = vessel.cavity().unwrap();
            assert_eq!(cavity.validate(), Ok(()), "{shake} {case}");
            let thin = thinnest(&mesh).unwrap().0;
            assert!(thin >= THINNEST * 6.0, "{shake} {case}: {thin}");
        }
        assert!(built >= least, "{shake}: {built}");
    }

    #[test]
    fn cavity_holds_what_the_vessel_holds() {
        let made = rings(8, &[0.0, 30.0, 60.0], |i, a| {
            [35.0, 50.0, 48.0][i] * (1.0 + 0.1 * a.cos())
        });
        let vessel = freeform(&spec(&made)).unwrap();
        let held = water(&vessel.mesh().unwrap()).volume;
        let space = vessel.cavity().unwrap().volume();
        assert!((held / space - 1.0).abs() < 0.01, "{held} {space}");
    }

    #[test]
    fn impossible_shapes_say_why() {
        let good = rings(8, &[0.0, 40.0], |_, _| 40.0);
        let reason = |rings: &[Vec<V>], change: fn(&mut FreeformSpec)| {
            let mut spec = spec(rings);
            change(&mut spec);
            freeform(&spec).unwrap_err().to_string()
        };
        assert!(reason(&good, |s| s.floor = 60.0).contains("바닥 두께"));
        assert!(reason(&good, |s| s.wall = 0.0).contains("벽 두께"));
        let mut lifted = good.clone();
        lifted[0][2][1] = 3.0;
        assert!(reason(&lifted, |_| ()).contains("높이가 0"));
        let mut mirrored = good.clone();
        mirrored.iter_mut().for_each(|ring| ring.reverse());
        assert!(reason(&mirrored, |_| ()).contains("뒤집"));
        let neck = rings(8, &[0.0, 30.0, 60.0], |i, _| [40.0, 5.0, 30.0][i]);
        assert!(reason(&neck, |_| ()).contains("좁"));
        let plate = rings(8, &[0.0, 1.0], |i, _| [40.0, 90.0][i]);
        assert!(reason(&plate, |s| s.floor = 4.0).contains("누워"));
    }
}
