use crate::mesh::{cross, dot, sub};

type V = [f64; 3];

const LEAF: usize = 8;

struct Node {
    lo: V,
    hi: V,
    /// 잎이면 `order` 안의 시작 위치, 아니면 오른쪽 자식. 왼쪽 자식은 항상 바로 다음 노드다.
    start: u32,
    /// 잎에 든 삼각형 수. 0이면 가지.
    count: u32,
}

/// 광선과 삼각형의 교차를 빠르게 찾는 경계 상자 트리.
pub(crate) struct Bvh {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

impl Bvh {
    pub fn new(positions: &[V], indices: &[[u32; 3]]) -> Self {
        let centers: Vec<V> = indices
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| positions[i as usize]);
                [0, 1, 2].map(|k| a[k] + b[k] + c[k])
            })
            .collect();
        let mut tree = Self {
            nodes: Vec::with_capacity(indices.len() / 2),
            order: (0..indices.len() as u32).collect(),
        };
        if !indices.is_empty() {
            tree.split(&centers, 0, indices.len());
            tree.refit(positions, indices);
        }
        tree
    }

    fn split(&mut self, centers: &[V], from: usize, to: usize) {
        let index = self.nodes.len();
        self.nodes.push(Node {
            lo: [0.0; 3],
            hi: [0.0; 3],
            start: from as u32,
            count: (to - from) as u32,
        });
        if to - from <= LEAF {
            return;
        }
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for &t in &self.order[from..to] {
            let c = centers[t as usize];
            lo = [0, 1, 2].map(|k| lo[k].min(c[k]));
            hi = [0, 1, 2].map(|k| hi[k].max(c[k]));
        }
        let axis = (0..3)
            .max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b])))
            .expect("축은 세 개다");
        let middle = (to - from) / 2;
        self.order[from..to].select_nth_unstable_by(middle, |&a, &b| {
            centers[a as usize][axis].total_cmp(&centers[b as usize][axis])
        });
        self.split(centers, from, from + middle);
        self.nodes[index].start = self.nodes.len() as u32;
        self.nodes[index].count = 0;
        self.split(centers, from + middle, to);
    }

    /// 연결은 그대로 두고 정점만 움직인 뒤 경계 상자를 다시 잰다.
    pub fn refit(&mut self, positions: &[V], indices: &[[u32; 3]]) {
        for i in (0..self.nodes.len()).rev() {
            let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            let mut grow = |a: V, b: V| {
                lo = [0, 1, 2].map(|k| lo[k].min(a[k]));
                hi = [0, 1, 2].map(|k| hi[k].max(b[k]));
            };
            let Node { start, count, .. } = self.nodes[i];
            if count == 0 {
                for child in [i + 1, start as usize] {
                    grow(self.nodes[child].lo, self.nodes[child].hi);
                }
            } else {
                for &t in &self.order[start as usize..(start + count) as usize] {
                    for v in indices[t as usize] {
                        grow(positions[v as usize], positions[v as usize]);
                    }
                }
            }
            (self.nodes[i].lo, self.nodes[i].hi) = (lo, hi);
        }
    }

    /// 가장 먼저 만나는 삼각형까지의 거리(`direction` 길이 단위)와 번호.
    pub fn first_hit(
        &self,
        positions: &[V],
        indices: &[[u32; 3]],
        origin: V,
        direction: V,
    ) -> Option<(f64, u32)> {
        let inverse = direction.map(|v| 1.0 / v);
        let enter = |node: &Node| {
            let (mut near, mut far) = (0.0_f64, f64::INFINITY);
            for k in 0..3 {
                if direction[k] == 0.0 {
                    if origin[k] < node.lo[k] || origin[k] > node.hi[k] {
                        return f64::INFINITY;
                    }
                    continue;
                }
                let a = (node.lo[k] - origin[k]) * inverse[k];
                let b = (node.hi[k] - origin[k]) * inverse[k];
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
            if near <= far {
                near
            } else {
                f64::INFINITY
            }
        };
        let mut best: Option<(f64, u32)> = None;
        let mut stack = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            stack.push((0, enter(&self.nodes[0])));
        }
        while let Some((i, near)) = stack.pop() {
            if near >= best.map_or(f64::INFINITY, |b| b.0) {
                continue;
            }
            let node = &self.nodes[i];
            if node.count == 0 {
                let mut children = [i + 1, node.start as usize].map(|c| (c, enter(&self.nodes[c])));
                // 가까운 쪽을 먼저 꺼내도록 나중에 넣는다.
                children.sort_by(|a, b| b.1.total_cmp(&a.1));
                stack.extend(children);
                continue;
            }
            for &t in &self.order[node.start as usize..(node.start + node.count) as usize] {
                let triangle = indices[t as usize].map(|v| positions[v as usize]);
                if let Some(distance) = hit(triangle, origin, direction) {
                    if best.is_none_or(|b| distance < b.0) {
                        best = Some((distance, t));
                    }
                }
            }
        }
        best
    }

    /// `p`에서 가장 가까운 표면의 점과 삼각형 번호. `within`보다 먼 표면은 찾지 않는다.
    pub fn nearest(
        &self,
        positions: &[V],
        indices: &[[u32; 3]],
        p: V,
        within: f64,
    ) -> Option<(V, u32)> {
        let gap = |node: &Node| {
            (0..3)
                .map(|k| (node.lo[k] - p[k]).max(p[k] - node.hi[k]).max(0.0).powi(2))
                .sum::<f64>()
        };
        let mut least = within * within;
        let mut best = None;
        let mut stack = Vec::with_capacity(64);
        stack.push((0, gap(self.nodes.first()?)));
        while let Some((i, near)) = stack.pop() {
            if near >= least {
                continue;
            }
            let node = &self.nodes[i];
            if node.count == 0 {
                let mut children = [i + 1, node.start as usize].map(|c| (c, gap(&self.nodes[c])));
                children.sort_by(|a, b| b.1.total_cmp(&a.1));
                stack.extend(children);
                continue;
            }
            for &t in &self.order[node.start as usize..(node.start + node.count) as usize] {
                let at = nearest_on(indices[t as usize].map(|v| positions[v as usize]), p);
                let away = sub(at, p);
                let distance = dot(away, away);
                if distance < least {
                    least = distance;
                    best = Some((at, t));
                }
            }
        }
        best
    }

    /// 변 `[a, b]`가 뚫고 지나가는 삼각형. 두 끝점 가운데 하나라도 함께 쓰는 삼각형은 보지 않는다.
    pub fn pierced(&self, positions: &[V], indices: &[[u32; 3]], [a, b]: [u32; 2]) -> Option<u32> {
        let (p, q) = (positions[a as usize], positions[b as usize]);
        let lo = [0, 1, 2].map(|k| p[k].min(q[k]));
        let hi = [0, 1, 2].map(|k| p[k].max(q[k]));
        let mut stack = vec![0];
        while let Some(i) = stack.pop() {
            let node: &Node = self.nodes.get(i)?;
            if (0..3).any(|k| node.lo[k] > hi[k] || node.hi[k] < lo[k]) {
                continue;
            }
            if node.count == 0 {
                stack.extend([i + 1, node.start as usize]);
                continue;
            }
            for &t in &self.order[node.start as usize..(node.start + node.count) as usize] {
                let corners = indices[t as usize];
                if corners.contains(&a) || corners.contains(&b) {
                    continue;
                }
                let triangle = corners.map(|v| positions[v as usize]);
                if hit(triangle, p, sub(q, p)).is_some_and(|t| t < 1.0) {
                    return Some(t);
                }
            }
        }
        None
    }
}

/// 삼각형에서 `p`와 가장 가까운 점.
fn nearest_on([a, b, c]: [V; 3], p: V) -> V {
    let (ab, ac) = (sub(b, a), sub(c, a));
    let n = cross(ab, ac);
    let square = dot(n, n);
    if square > 0.0 {
        let ap = sub(p, a);
        let v = dot(cross(ap, ac), n) / square;
        let w = dot(cross(ab, ap), n) / square;
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            return [0, 1, 2].map(|k| a[k] + v * ab[k] + w * ac[k]);
        }
    }
    [(a, b), (b, c), (c, a)]
        .map(|(from, to)| {
            let along = sub(to, from);
            let length = dot(along, along);
            let t = if length > 0.0 {
                (dot(sub(p, from), along) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            [0, 1, 2].map(|k| from[k] + t * along[k])
        })
        .into_iter()
        .min_by(|x, y| {
            let gap = |q: &V| dot(sub(*q, p), sub(*q, p));
            gap(x).total_cmp(&gap(y))
        })
        .expect("변은 세 개다")
}

fn hit([a, b, c]: [V; 3], origin: V, direction: V) -> Option<f64> {
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(direction, e2);
    let det = dot(e1, p);
    if det == 0.0 {
        return None;
    }
    let s = sub(origin, a);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(direction, q) / det;
    let t = dot(e2, q) / det;
    // 모서리를 정확히 지나는 광선이 새지 않도록 조금 넉넉하게 본다.
    (u >= -1e-9 && v >= -1e-9 && u + v <= 1.0 + 1e-9 && t > 0.0).then_some(t)
}
