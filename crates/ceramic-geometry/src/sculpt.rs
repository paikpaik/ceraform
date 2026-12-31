//! 표면을 손으로 빚는 동작. 정점의 연결은 그대로 두고 위치만 옮긴다.

use crate::bvh::Bvh;
use crate::mesh::{cross, dot, sub};
use crate::TriangleMesh;
use std::f64::consts::TAU;

type V = [f64; 3];

/// 브러시를 이 비율(반지름 기준)만큼 움직일 때마다 한 번씩 누른다.
const SPACING: f64 = 0.2;
/// 한 번에 이어 붙일 최대 횟수. 화면 밖에서 돌아온 커서가 긴 자국을 남기지 않게 한다.
const MAX_STEPS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SculptTool {
    /// 벽을 안팎에서 집어 얇게 한다. 뒤집으면 두껍게 한다.
    Pinch,
    /// 벽 두께를 지키며 통째로 밀어 넣는다. 뒤집으면 반대쪽에서 밀어낸다.
    Push,
    /// 잡은 부분을 커서를 따라 늘린다.
    Pull,
    /// 누른 면에 점토를 붙인다. 뒤집으면 깎아 낸다.
    Build,
    /// 두드려서 평평하게 한다.
    Paddle,
    /// 울퉁불퉁한 곳을 문질러 고르게 한다.
    Smooth,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Brush {
    pub tool: SculptTool,
    pub radius: f64,
    /// 한 획에 움직이는 최대 거리(mm). 두드리기와 다듬기에서는 1을 가장 센 힘으로 본다.
    pub depth: f64,
    /// 벽이 이보다 얇아지지 않게 한다.
    pub min_wall: f64,
    /// Y축 둘레로 똑같이 되풀이할 횟수. 1이면 되풀이하지 않는다.
    pub repeat: u32,
    pub invert: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    pub origin: V,
    pub direction: V,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub point: V,
    pub normal: V,
}

struct Grab {
    start: V,
    /// 커서가 움직이는 평면의 법선.
    facing: V,
    /// 되풀이 순서, 정점, 가중치
    region: Vec<(u32, u32, f64)>,
    walls: Vec<Wall>,
}

/// 정점과 그 맞은편 벽면. 늘리는 동안 벽 두께를 지키는 데 쓴다.
struct Wall {
    vertex: u32,
    /// 정점이 속한 삼각형
    own: u32,
    opposite: u32,
    /// `opposite` 안에서의 위치
    at: V,
    /// 맞은편 면과 자기 면에서 각각 잰, 이보다 얇아지면 안 되는 두께
    least: [f64; 2],
}

struct Stroke {
    brush: Brush,
    /// 이번 획에서 정점마다 이미 받은 힘. 겹쳐 지나가도 한 획의 깊이를 넘지 않는다.
    weight: Vec<f64>,
    /// 안쪽으로 더 들어갈 수 있는 거리. 필요할 때 재며 그전에는 NaN.
    room: Vec<f64>,
    last: (Ray, V),
    grab: Option<Grab>,
    changed: bool,
}

/// 조각 중인 메시. 획을 끝낼 때까지 시작할 때의 형상을 기준으로 삼는다.
pub struct Sculptor {
    indices: Vec<[u32; 3]>,
    /// 정점 `v`의 이웃은 `neighbors[first[v]..first[v + 1]]`.
    first: Vec<u32>,
    neighbors: Vec<u32>,
    base: Vec<V>,
    normals: Vec<V>,
    positions: Vec<V>,
    bvh: Bvh,
    stroke: Option<Stroke>,
}

fn add(a: V, b: V, k: f64) -> V {
    [0, 1, 2].map(|i| a[i] + b[i] * k)
}

fn length(a: V) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: V) -> Option<V> {
    let l = length(a);
    (l > 0.0 && l.is_finite()).then(|| a.map(|v| v / l))
}

/// Y축 둘레로 전체의 `k / n`만큼 돌린다.
fn turned(p: V, k: u32, n: u32) -> V {
    if k == 0 {
        return p;
    }
    let (s, c) = (TAU * k as f64 / n as f64).sin_cos();
    [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s]
}

fn falloff(distance: f64, radius: f64) -> f64 {
    let t = distance / radius;
    if t < 1.0 {
        (1.0 - t * t).powi(2)
    } else {
        0.0
    }
}

fn vertex_normals(positions: &[V], indices: &[[u32; 3]]) -> Vec<V> {
    let mut normals = vec![[0.0; 3]; positions.len()];
    for t in indices {
        let [a, b, c] = t.map(|i| positions[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        for v in t {
            normals[*v as usize] = add(normals[*v as usize], n, 1.0);
        }
    }
    normals
        .into_iter()
        .map(|n| unit(n).unwrap_or([0.0; 3]))
        .collect()
}

impl Sculptor {
    pub fn new(mesh: &TriangleMesh) -> Self {
        let count = mesh.positions.len();
        // 닫힌 메시에서는 방향 있는 모서리마다 이웃이 하나씩 대응한다.
        let mut first = vec![0u32; count + 1];
        for v in mesh.indices.iter().flatten() {
            first[*v as usize + 1] += 1;
        }
        for v in 0..count {
            first[v + 1] += first[v];
        }
        let mut next = first.clone();
        let mut neighbors = vec![0; mesh.indices.len() * 3];
        for t in &mesh.indices {
            for (from, to) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                neighbors[next[from as usize] as usize] = to;
                next[from as usize] += 1;
            }
        }
        Self {
            first,
            neighbors,
            normals: vertex_normals(&mesh.positions, &mesh.indices),
            bvh: Bvh::new(&mesh.positions, &mesh.indices),
            base: mesh.positions.clone(),
            positions: mesh.positions.clone(),
            indices: mesh.indices.clone(),
            stroke: None,
        }
    }

    pub fn positions(&self) -> &[V] {
        &self.positions
    }

    /// 획을 시작할 때의 표면에서 광선이 처음 닿는 곳.
    pub fn pick(&self, ray: Ray) -> Option<Hit> {
        let direction = unit(ray.direction)?;
        let (distance, t) = self.cast(ray.origin, direction)?;
        let [a, b, c] = self.indices[t as usize].map(|v| self.base[v as usize]);
        Some(Hit {
            point: add(ray.origin, direction, distance),
            normal: unit(cross(sub(b, a), sub(c, a)))?,
        })
    }

    fn cast(&self, origin: V, direction: V) -> Option<(f64, u32)> {
        self.bvh
            .first_hit(&self.base, &self.indices, origin, direction)
    }

    /// 획을 시작한다. 표면에 닿지 않으면 `None`, 닿으면 움직인 정점 번호를 돌려준다.
    pub fn begin(&mut self, brush: Brush, ray: Ray) -> Option<Vec<u32>> {
        self.cancel();
        let hit = self.pick(ray)?;
        let mut stroke = Stroke {
            weight: vec![0.0; self.base.len()],
            room: vec![f64::NAN; self.base.len()],
            last: (ray, hit.point),
            grab: None,
            changed: false,
            brush,
        };
        let mut moved = Vec::new();
        if brush.tool == SculptTool::Pull {
            let normal = self.average_normal(hit, brush.radius);
            let region: Vec<(u32, u32, f64)> = (0..brush.repeat)
                .flat_map(|k| {
                    let at = turned(hit.point, k, brush.repeat);
                    let n = turned(normal, k, brush.repeat);
                    self.through_wall(at, n, brush.radius)
                        .into_iter()
                        .map(move |(v, w)| (k, v, w))
                })
                .collect();
            stroke.grab = Some(Grab {
                start: hit.point,
                facing: unit(ray.direction)?,
                walls: self.walls(&region, brush.min_wall),
                region,
            });
        } else {
            self.dab(&mut stroke, hit, &mut moved);
        }
        self.stroke = Some(stroke);
        Some(moved)
    }

    /// 커서가 지나간 광선을 따라 획을 잇고 움직인 정점 번호를 돌려준다.
    pub fn extend(&mut self, rays: &[Ray]) -> Vec<u32> {
        let Some(mut stroke) = self.stroke.take() else {
            return Vec::new();
        };
        let mut moved = Vec::new();
        if stroke.grab.is_some() {
            if let Some(ray) = rays.last() {
                self.pull(&mut stroke, *ray, &mut moved);
            }
        } else {
            for &ray in rays {
                self.follow(&mut stroke, ray, &mut moved);
            }
        }
        self.stroke = Some(stroke);
        moved.sort_unstable();
        moved.dedup();
        moved
    }

    fn follow(&mut self, stroke: &mut Stroke, ray: Ray, moved: &mut Vec<u32>) {
        let Some(hit) = self.pick(ray) else {
            return;
        };
        let (from, point) = stroke.last;
        let steps = length(sub(hit.point, point)) / (stroke.brush.radius * SPACING);
        if steps < 1.0 {
            return;
        }
        let steps = (steps.floor() as usize).min(MAX_STEPS);
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            let between = Ray {
                origin: add(from.origin, sub(ray.origin, from.origin), t),
                direction: add(from.direction, sub(ray.direction, from.direction), t),
            };
            if let Some(hit) = self.pick(between) {
                self.dab(stroke, hit, moved);
            }
        }
        stroke.last = (ray, hit.point);
    }

    /// 획을 마친다. 바뀐 것이 있으면 저장할 위치를 돌려주고, 다음 획의 기준으로 삼는다.
    pub fn finish(&mut self) -> Option<Vec<[f32; 3]>> {
        let stroke = self.stroke.take()?;
        if !stroke.changed {
            return None;
        }
        // 저장한 뒤 다시 열었을 때와 똑같은 위치에서 이어 가도록 저장 정밀도에 맞춘다.
        let stored: Vec<[f32; 3]> = self.positions.iter().map(|p| p.map(|v| v as f32)).collect();
        self.positions = stored.iter().map(|p| p.map(f64::from)).collect();
        self.base.clone_from(&self.positions);
        self.normals = vertex_normals(&self.base, &self.indices);
        self.bvh.refit(&self.base, &self.indices);
        Some(stored)
    }

    pub fn cancel(&mut self) {
        if self.stroke.take().is_some() {
            self.positions.clone_from(&self.base);
        }
    }

    /// 브러시 안쪽 표면의 평균 방향. 코일 자국 같은 잔굴곡에 흔들리지 않는다.
    fn average_normal(&self, hit: Hit, radius: f64) -> V {
        let mut sum = [0.0; 3];
        for (p, n) in self.base.iter().zip(&self.normals) {
            let w = falloff(length(sub(*p, hit.point)), radius);
            if w > 0.0 && dot(*n, hit.normal) > 0.0 {
                sum = add(sum, *n, w);
            }
        }
        unit(sum).unwrap_or(hit.normal)
    }

    /// 누른 면만 고른다. 얇은 벽의 반대쪽 면은 빠진다.
    fn facing_side(&self, at: V, normal: V, radius: f64) -> Vec<(u32, f64)> {
        self.select(|v, p| {
            let w = falloff(length(sub(p, at)), radius);
            if w == 0.0 {
                return 0.0;
            }
            let t = ((dot(self.normals[v], normal) + 0.1) / 0.4).clamp(0.0, 1.0);
            w * t * t * (3.0 - 2.0 * t)
        })
    }

    /// 벽을 통째로 고른다. 벽 두께만큼은 깊이를 따지지 않아 안팎이 같은 힘을 받는다.
    fn through_wall(&self, at: V, normal: V, radius: f64) -> Vec<(u32, f64)> {
        let inward = normal.map(|v| -v);
        let depth = self
            .cast(add(at, inward, 1e-3), inward)
            .map_or(0.0, |(distance, _)| distance);
        let depth = if depth <= radius { depth } else { 0.0 };
        self.select(|_, p| {
            let d = sub(p, at);
            let along = dot(d, inward).clamp(0.0, depth);
            falloff(length(add(d, inward, -along)), radius)
        })
    }

    fn select(&self, weigh: impl Fn(usize, V) -> f64) -> Vec<(u32, f64)> {
        self.base
            .iter()
            .enumerate()
            .filter_map(|(v, p)| {
                let w = weigh(v, *p);
                (w > 0.0).then_some((v as u32, w))
            })
            .collect()
    }

    fn dab(&mut self, stroke: &mut Stroke, hit: Hit, moved: &mut Vec<u32>) {
        let brush = stroke.brush;
        let normal = self.average_normal(hit, brush.radius);
        let sign = if brush.invert { -1.0 } else { 1.0 };
        for k in 0..brush.repeat {
            let at = turned(hit.point, k, brush.repeat);
            let n = turned(normal, k, brush.repeat);
            let region = match brush.tool {
                SculptTool::Pinch | SculptTool::Push => self.through_wall(at, n, brush.radius),
                _ => self.facing_side(at, n, brush.radius),
            };
            let strength = brush.depth.min(1.0);
            // 이웃의 위치를 읽는 도구가 있으므로 모두 계산한 뒤에 옮긴다.
            let next: Vec<V> = match brush.tool {
                SculptTool::Smooth => region
                    .iter()
                    .map(|&(v, w)| {
                        let p = self.positions[v as usize];
                        add(p, sub(self.neighbor_center(v), p), w * strength * 0.5)
                    })
                    .collect(),
                SculptTool::Paddle => {
                    let total: f64 = region.iter().map(|r| r.1).sum();
                    let height = |v: u32| dot(sub(self.positions[v as usize], at), n);
                    let level = region.iter().map(|&(v, w)| height(v) * w).sum::<f64>() / total;
                    region
                        .iter()
                        .map(|&(v, w)| {
                            let above = (height(v) - level).max(0.0);
                            add(self.positions[v as usize], n, -above * w * strength * 0.5)
                        })
                        .collect()
                }
                _ => region
                    .iter()
                    .map(|&(v, w)| {
                        let v = v as usize;
                        let step = brush.depth * (w - stroke.weight[v]).max(0.0);
                        stroke.weight[v] = stroke.weight[v].max(w);
                        let amount = match brush.tool {
                            // 안팎이 절반씩 다가간다. 입술 윗면처럼 옆을 보는 면은 그대로 둔다.
                            SculptTool::Pinch => -0.5 * dot(self.normals[v], n),
                            SculptTool::Push => -1.0,
                            _ => 1.0,
                        };
                        add(self.positions[v], n, step * sign * amount)
                    })
                    .collect(),
            };
            let share = if brush.tool == SculptTool::Pinch {
                0.5
            } else {
                1.0
            };
            for (&(v, _), p) in region.iter().zip(next) {
                let p = if brush.tool == SculptTool::Push {
                    p
                } else {
                    self.keep_wall(stroke, v as usize, p, share)
                };
                if p != self.positions[v as usize] {
                    self.positions[v as usize] = p;
                    moved.push(v);
                    stroke.changed = true;
                }
            }
        }
    }

    fn neighbor_center(&self, v: u32) -> V {
        let [from, to] = [v, v + 1].map(|i| self.first[i as usize] as usize);
        let around = &self.neighbors[from..to];
        let sum = around.iter().fold([0.0; 3], |sum, &n| {
            add(sum, self.positions[n as usize], 1.0)
        });
        sum.map(|s| s / around.len() as f64)
    }

    /// 벽이 최소 두께보다 얇아지지 않도록 안쪽으로 들어간 거리를 제한한다.
    fn keep_wall(&self, stroke: &mut Stroke, v: usize, p: V, share: f64) -> V {
        let n = self.normals[v];
        let inward = -dot(sub(p, self.base[v]), n);
        if inward <= 0.0 {
            return p;
        }
        // 비탈에서는 옆 정점이 있는 곳의 벽이 더 얇을 수 있으므로 이웃까지 보고 가장 좁은 여유를 따른다.
        let [from, to] = [v, v + 1].map(|i| self.first[i] as usize);
        let room = self.neighbors[from..to]
            .iter()
            .fold(self.room(stroke, v), |room, &n| {
                room.min(self.room(stroke, n as usize))
            });
        add(p, n, (inward - room * share).max(0.0))
    }

    fn room(&self, stroke: &mut Stroke, v: usize) -> f64 {
        if stroke.room[v].is_nan() {
            let into = self.normals[v].map(|x| -x);
            stroke.room[v] = self
                .cast(add(self.base[v], into, 1e-3), into)
                .map_or(f64::INFINITY, |(d, _)| {
                    (d + 1e-3 - stroke.brush.min_wall).max(0.0)
                });
        }
        stroke.room[v]
    }

    fn pull(&mut self, stroke: &mut Stroke, ray: Ray, moved: &mut Vec<u32>) {
        let Some(grab) = &stroke.grab else {
            return;
        };
        let slope = dot(ray.direction, grab.facing);
        let distance = dot(sub(grab.start, ray.origin), grab.facing) / slope;
        if !distance.is_finite() || distance <= 0.0 {
            return;
        }
        let by = sub(add(ray.origin, ray.direction, distance), grab.start);
        // 되풀이한 영역이 겹치면 나누어 받는다.
        for &(_, v, _) in &grab.region {
            stroke.weight[v as usize] = 0.0;
            moved.push(v);
        }
        for &(_, v, w) in &grab.region {
            stroke.weight[v as usize] += w;
        }
        let mut place = |scale: f64| {
            for &(_, v, _) in &grab.region {
                self.positions[v as usize] = self.base[v as usize];
            }
            for &(k, v, w) in &grab.region {
                let v = v as usize;
                let share = scale * w / stroke.weight[v].max(1.0);
                let by = turned(by, k, stroke.brush.repeat);
                self.positions[v] = add(self.positions[v], by, share);
            }
            grab.walls.iter().all(|wall| self.holds(wall))
        };
        // 벽이 찢어지기 전에 멈춘다. 커서가 더 멀리 가도 견디는 만큼만 따라간다.
        if !place(1.0) {
            let (mut good, mut bad) = (0.0, 1.0);
            for _ in 0..8 {
                let middle = (good + bad) / 2.0;
                if place(middle) {
                    good = middle;
                } else {
                    bad = middle;
                }
            }
            place(good);
        }
        stroke.changed = true;
    }

    /// 움직일 영역에서 서로 마주 보는 벽면을 찾는다.
    fn walls(&self, region: &[(u32, u32, f64)], min_wall: f64) -> Vec<Wall> {
        let mut inside = vec![false; self.base.len()];
        for &(_, v, _) in region {
            inside[v as usize] = true;
        }
        // 정점마다 맞은편 벽과 가장 나란한 자기 쪽 면을 고른다.
        let mut across: Vec<Option<(u32, V)>> = vec![None; self.base.len()];
        for &(_, v, _) in region {
            let into = self.normals[v as usize].map(|x| -x);
            across[v as usize] = self
                .cast(add(self.base[v as usize], into, 1e-3), into)
                .and_then(|(_, t)| Some((t, self.face_normal(&self.base, t)?)));
        }
        let mut own: Vec<(u32, f64)> = vec![(0, 0.0); self.base.len()];
        for (i, t) in self.indices.iter().enumerate() {
            if !t.iter().any(|&v| inside[v as usize]) {
                continue;
            }
            let Some(n) = self.face_normal(&self.base, i as u32) else {
                continue;
            };
            for &v in t {
                if let Some((_, facing)) = across[v as usize] {
                    let parallel = -dot(n, facing);
                    if parallel > own[v as usize].1 {
                        own[v as usize] = (i as u32, parallel);
                    }
                }
            }
        }
        let mut walls = Vec::new();
        for (v, (across, (own, parallel))) in across.iter().zip(own).enumerate() {
            let Some((opposite, _)) = *across else {
                continue;
            };
            // 모서리나 입술처럼 비스듬히 만나는 면은 벽 두께로 보지 않는다.
            if parallel < 0.7 {
                continue;
            }
            let corners = self.indices[opposite as usize].map(|v| self.base[v as usize]);
            let wall = Wall {
                vertex: v as u32,
                own,
                opposite,
                at: barycentric(corners, self.base[v]),
                least: [0.0; 2],
            };
            let least = self.thickness(&wall).map(|now| min_wall.min(now * 0.98));
            walls.push(Wall { least, ..wall });
        }
        walls
    }

    fn face_normal(&self, positions: &[V], triangle: u32) -> Option<V> {
        let [a, b, c] = self.indices[triangle as usize].map(|v| positions[v as usize]);
        unit(cross(sub(b, a), sub(c, a)))
    }

    /// 지금 모양에서 맞은편 면과 자기 면을 기준으로 잰 벽 두께. 안팎이 뒤집혔으면 음수.
    fn thickness(&self, wall: &Wall) -> [f64; 2] {
        let corners = self.indices[wall.opposite as usize].map(|v| self.positions[v as usize]);
        let foot = [0, 1, 2].map(|k| (0..3).map(|i| corners[i][k] * wall.at[i]).sum::<f64>());
        let across = sub(self.positions[wall.vertex as usize], foot);
        let along = |triangle| {
            self.face_normal(&self.positions, triangle)
                .map_or(0.0, |n| dot(across, n))
        };
        [-along(wall.opposite), along(wall.own)]
    }

    fn holds(&self, wall: &Wall) -> bool {
        let now = self.thickness(wall);
        now[0] >= wall.least[0] && now[1] >= wall.least[1]
    }
}

/// 점을 삼각형 평면에 내린 자리의 무게중심 좌표.
fn barycentric([a, b, c]: [V; 3], p: V) -> V {
    let n = cross(sub(b, a), sub(c, a));
    let area = dot(n, n);
    let part = |u: V, v: V| dot(cross(sub(v, u), sub(p, u)), n) / area;
    let (x, y) = (part(b, c), part(c, a));
    [x, y, 1.0 - x - y]
}

/// 면의 가장 짧은 높이가 이보다 작으면 방향을 믿지 않는다.
const NEEDLE_MM: f64 = 0.05;

/// 벽이 가장 얇은 곳의 두께와 위치. 뾰족한 모서리처럼 마주 보지 않는 면은 빼고 잰다.
pub fn thinnest(mesh: &TriangleMesh) -> Option<(f64, V)> {
    let bvh = Bvh::new(&mesh.positions, &mesh.indices);
    let corners = |t: [u32; 3]| t.map(|v| mesh.positions[v as usize]);
    // 합친 이음매의 바늘 같은 면은 조금만 휘어도 엉뚱한 쪽을 보므로 재지 않는다.
    let normal = |[a, b, c]: [V; 3]| {
        let n = cross(sub(b, a), sub(c, a));
        let long = [sub(b, a), sub(c, b), sub(a, c)]
            .iter()
            .map(|e| dot(*e, *e))
            .fold(0.0, f64::max);
        (dot(n, n) > long * NEEDLE_MM * NEEDLE_MM)
            .then(|| unit(n))
            .flatten()
    };
    mesh.indices
        .iter()
        .filter_map(|&t| {
            let [a, b, c] = corners(t);
            let n = normal([a, b, c])?;
            let center = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            let into = n.map(|v| -v);
            let (distance, other) = bvh.first_hit(
                &mesh.positions,
                &mesh.indices,
                add(center, into, 1e-3),
                into,
            )?;
            let opposite = normal(corners(mesh.indices[other as usize]))?;
            (dot(n, opposite) < -0.7).then_some((distance + 1e-3, center))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cup, refine};

    fn clay_cup() -> TriangleMesh {
        refine(&cup(40.0, 90.0, 4.0, 128).unwrap(), 2.0).unwrap()
    }

    /// 바깥에서 축을 향해 높이 `y`를 겨눈다.
    fn from_side(y: f64) -> Ray {
        Ray {
            origin: [100.0, y, 0.0],
            direction: [-1.0, 0.0, 0.0],
        }
    }

    fn brush(tool: SculptTool, depth: f64) -> Brush {
        Brush {
            tool,
            radius: 15.0,
            depth,
            min_wall: 2.0,
            repeat: 1,
            invert: false,
        }
    }

    fn shape(s: &Sculptor) -> TriangleMesh {
        TriangleMesh {
            positions: s.positions.clone(),
            indices: s.indices.clone(),
        }
    }

    /// 바깥에서 본 벽면의 x와 그 자리의 벽 두께
    fn wall_at(s: &Sculptor, y: f64) -> (f64, f64) {
        let mesh = shape(s);
        let bvh = Bvh::new(&mesh.positions, &mesh.indices);
        let cast = |x: f64| {
            let origin = [x, y, 0.01];
            bvh.first_hit(&mesh.positions, &mesh.indices, origin, [-1.0, 0.0, 0.0])
                .unwrap()
                .0
        };
        let outer = 100.0 - cast(100.0);
        (outer, cast(outer - 1e-6))
    }

    #[test]
    fn push_dents_the_wall_and_keeps_its_thickness() {
        let mut s = Sculptor::new(&clay_cup());
        assert!(s
            .begin(brush(SculptTool::Push, 3.0), from_side(45.0))
            .is_some());
        let (outer, wall) = wall_at(&s, 45.0);
        assert!((outer - 37.0).abs() < 0.1, "{outer}");
        assert!((wall - 4.0).abs() < 0.1, "{wall}");
        // 브러시 밖은 그대로다.
        assert!((wall_at(&s, 70.0).0 - 40.0).abs() < 1e-3);
        s.cancel();
        assert_eq!(s.positions, clay_cup().positions);
    }

    #[test]
    fn going_over_the_same_place_in_one_stroke_adds_no_depth() {
        let mut s = Sculptor::new(&clay_cup());
        s.begin(brush(SculptTool::Push, 2.0), from_side(45.0));
        for _ in 0..3 {
            s.extend(&[from_side(55.0), from_side(35.0), from_side(45.0)]);
        }
        let (outer, _) = wall_at(&s, 45.0);
        assert!((outer - 38.0).abs() < 0.1, "{outer}");
        assert!(s.finish().is_some());
        assert_eq!(shape(&s).validate(), Ok(()));
    }

    #[test]
    fn pinch_thins_from_both_sides_but_not_past_the_limit() {
        let mut s = Sculptor::new(&clay_cup());
        s.begin(brush(SculptTool::Pinch, 1.0), from_side(45.0));
        let (outer, wall) = wall_at(&s, 45.0);
        assert!(
            (outer - 39.5).abs() < 0.1 && (wall - 3.0).abs() < 0.1,
            "{outer} {wall}"
        );
        s.finish();
        for _ in 0..5 {
            s.begin(brush(SculptTool::Pinch, 1.0), from_side(45.0));
            s.finish();
        }
        let (_, wall) = wall_at(&s, 45.0);
        assert!((wall - 2.0).abs() < 0.05, "{wall}");
        let (thin, at) = thinnest(&shape(&s)).unwrap();
        assert!(thin > 1.9 && (at[1] - 45.0).abs() < 15.0, "{thin} {at:?}");
    }

    #[test]
    fn building_and_carving_touch_one_side_only() {
        for (invert, expected) in [(false, 41.0), (true, 39.0)] {
            let mut s = Sculptor::new(&clay_cup());
            let brush = Brush {
                invert,
                ..brush(SculptTool::Build, 1.0)
            };
            s.begin(brush, from_side(45.0));
            let (outer, wall) = wall_at(&s, 45.0);
            assert!((outer - expected).abs() < 0.1, "{outer}");
            assert!((outer - wall - 36.0).abs() < 0.05, "{outer} {wall}");
        }
    }

    #[test]
    fn pull_follows_the_cursor_and_returns() {
        let mut s = Sculptor::new(&clay_cup());
        s.begin(brush(SculptTool::Pull, 1.0), from_side(88.0));
        s.extend(&[from_side(98.0)]);
        let top = |s: &Sculptor| s.positions.iter().map(|p| p[1]).fold(0.0, f64::max);
        assert!(top(&s) > 98.0 && top(&s) < 100.1, "{}", top(&s));
        s.extend(&[from_side(88.0)]);
        assert!((top(&s) - 90.0).abs() < 1e-9);
    }

    /// 옆이나 바깥으로 아무리 멀리 끌어도 벽이 찢어지지 않는다.
    #[test]
    fn pulling_too_far_never_tears_the_wall() {
        for (y, z, x) in [(45.0, 40.0, 100.0), (75.0, 0.0, 100.0), (45.0, 0.0, 160.0)] {
            let mut s = Sculptor::new(&clay_cup());
            // 비스듬히 겨눠서 옆과 바깥으로 함께 끌리게 한다.
            let aim = |y: f64, z: f64, x: f64| Ray {
                origin: [x, y, 60.0 + z],
                direction: [-1.0, 0.0, -0.8],
            };
            s.begin(brush(SculptTool::Pull, 1.0), aim(45.0, 0.0, 100.0))
                .unwrap();
            s.extend(&[aim(y, z, x)]);
            let pulled = shape(&s);
            assert_ne!(pulled, clay_cup());
            assert!(!crate::self_intersects(&pulled).unwrap(), "{y} {z}");
            let wall = thinnest(&pulled).unwrap().0;
            assert!(wall > 1.6, "{y} {z}: {wall}");
        }
    }

    #[test]
    fn smoothing_and_paddling_reduce_bumps() {
        for tool in [SculptTool::Smooth, SculptTool::Paddle] {
            let mut s = Sculptor::new(&clay_cup());
            let bump = Brush {
                radius: 5.0,
                ..brush(SculptTool::Build, 2.0)
            };
            s.begin(bump, from_side(45.0));
            s.finish();
            let before = wall_at(&s, 45.0).0;
            for _ in 0..5 {
                s.begin(brush(tool, 1.0), from_side(45.0));
                s.finish();
            }
            let after = wall_at(&s, 45.0).0;
            assert!(after < before - 0.5, "{tool:?} {before} {after}");
        }
    }

    #[test]
    fn repeating_makes_the_same_mark_around_the_axis() {
        let mut s = Sculptor::new(&clay_cup());
        let brush = Brush {
            repeat: 4,
            ..brush(SculptTool::Push, 3.0)
        };
        s.begin(brush, from_side(45.0));
        let near = |x: f64, z: f64| {
            s.positions
                .iter()
                .filter(|p| {
                    (p[1] - 45.0).abs() < 1.5 && (x * p[0] + z * p[2]) > 0.999 * p[0].hypot(p[2])
                })
                .map(|p| p[0].hypot(p[2]))
                .fold(0.0, f64::max)
        };
        for (x, z) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
            assert!((near(x, z) - 37.0).abs() < 0.2, "{}", near(x, z));
        }
        let diagonal = std::f64::consts::FRAC_1_SQRT_2;
        assert!((near(diagonal, diagonal) - 40.0).abs() < 0.05);
    }

    #[test]
    fn missing_the_surface_starts_nothing() {
        let mut s = Sculptor::new(&clay_cup());
        assert!(s
            .begin(brush(SculptTool::Push, 1.0), from_side(200.0))
            .is_none());
        assert!(s.extend(&[from_side(45.0)]).is_empty());
        assert!(s.finish().is_none());
    }
}
