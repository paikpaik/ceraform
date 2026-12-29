use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TriangleMesh {
    pub positions: Vec<[f64; 3]>,
    pub indices: Vec<[u32; 3]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeshDefect {
    Empty,
    NonFiniteVertex(usize),
    IndexOutOfRange(usize),
    DegenerateTriangle(usize),
    /// 이웃 삼각형이 없거나, 방향이 어긋나거나, 셋 이상이 공유하는 모서리.
    OpenOrNonManifoldEdge(u32, u32),
    /// 닫혀 있지만 면이 안쪽을 향함.
    InsideOut,
}

impl TriangleMesh {
    /// 부호 있는 체적(mm³). 닫힌 메시에서만 의미가 있다.
    pub fn volume(&self) -> f64 {
        self.indices
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.positions[i as usize]);
                dot(a, cross(b, c)) / 6.0
            })
            .sum()
    }

    /// 이어진 표면마다의 부호 있는 체적. 양수는 떨어진 덩어리, 음수는 안에 갇힌 빈 공간이다.
    pub fn shell_volumes(&self) -> Vec<f64> {
        self.shells().iter().map(Self::volume).collect()
    }

    /// 이어진 표면마다 따로 떼어 낸 메시.
    pub fn shells(&self) -> Vec<Self> {
        fn root(parent: &mut [u32], mut v: u32) -> u32 {
            while parent[v as usize] != v {
                parent[v as usize] = parent[parent[v as usize] as usize];
                v = parent[v as usize];
            }
            v
        }
        let mut parent: Vec<u32> = (0..self.positions.len() as u32).collect();
        for t in &self.indices {
            for v in [t[1], t[2]] {
                let (a, b) = (root(&mut parent, t[0]), root(&mut parent, v));
                parent[a as usize] = b;
            }
        }
        let mut number: HashMap<u32, usize> = HashMap::new();
        let mut index = vec![u32::MAX; self.positions.len()];
        let mut shells: Vec<Self> = Vec::new();
        for t in &self.indices {
            let next = shells.len();
            let n = *number.entry(root(&mut parent, t[0])).or_insert(next);
            if n == next {
                shells.push(Self::default());
            }
            let shell = &mut shells[n];
            shell.indices.push(t.map(|v| {
                let v = v as usize;
                if index[v] == u32::MAX {
                    index[v] = shell.positions.len() as u32;
                    shell.positions.push(self.positions[v]);
                }
                index[v]
            }));
        }
        shells
    }

    /// 겹치지 않는 다른 메시를 이어 담는다.
    pub fn append(&mut self, other: &Self) {
        let first = self.positions.len() as u32;
        self.positions.extend(&other.positions);
        self.indices
            .extend(other.indices.iter().map(|t| t.map(|v| v + first)));
    }

    /// 눈에 보이지 않을 만큼 작은 덩어리와 빈 공간을 뺀 메시.
    pub fn without_specks(self) -> Self {
        const SPECK_MM3: f64 = 0.1;
        let shells = self.shells();
        let kept = |shell: &&Self| shell.volume().abs() >= SPECK_MM3;
        if shells.len() == 1 || shells.iter().all(|s| kept(&s)) {
            return self;
        }
        let mut out = Self::default();
        shells
            .iter()
            .filter(kept)
            .for_each(|shell| out.append(shell));
        out
    }

    /// 모든 정점을 바깥 방향으로 옮긴 메시. 음수면 얇아진다. 벽 두께보다 충분히 작은 거리에만 쓴다.
    pub fn offset(&self, distance: f64) -> Self {
        let mut normals = vec![[0.0; 3]; self.positions.len()];
        for t in &self.indices {
            let [a, b, c] = t.map(|i| self.positions[i as usize]);
            let n = cross(sub(b, a), sub(c, a));
            for &v in t {
                let sum = &mut normals[v as usize];
                *sum = [0, 1, 2].map(|k| sum[k] + n[k]);
            }
        }
        let mut out = self.clone();
        for (p, n) in out.positions.iter_mut().zip(normals) {
            let length = dot(n, n).sqrt();
            if length > 0.0 {
                *p = [0, 1, 2].map(|k| p[k] + n[k] / length * distance);
            }
        }
        out
    }

    /// 축에 나란한 경계의 최소점과 최대점. 빈 메시면 `None`.
    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        let first = *self.positions.first()?;
        Some(self.positions.iter().fold((first, first), |(lo, hi), p| {
            (
                [0, 1, 2].map(|i| lo[i].min(p[i])),
                [0, 1, 2].map(|i| hi[i].max(p[i])),
            )
        }))
    }

    /// 닫힌 다양체 솔리드인지 검사한다. 자기교차는 검사하지 않는다.
    pub fn validate(&self) -> Result<(), MeshDefect> {
        if self.indices.is_empty() {
            return Err(MeshDefect::Empty);
        }
        if let Some(i) = self
            .positions
            .iter()
            .position(|p| p.iter().any(|v| !v.is_finite()))
        {
            return Err(MeshDefect::NonFiniteVertex(i));
        }

        let mut edges: HashMap<(u32, u32), u32> = HashMap::with_capacity(self.indices.len() * 3);
        for (i, t) in self.indices.iter().enumerate() {
            if t.iter().any(|&v| v as usize >= self.positions.len()) {
                return Err(MeshDefect::IndexOutOfRange(i));
            }
            let [a, b, c] = t.map(|v| self.positions[v as usize]);
            let n = cross(sub(b, a), sub(c, a));
            if dot(n, n) == 0.0 {
                return Err(MeshDefect::DegenerateTriangle(i));
            }
            for (from, to) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((from, to)).or_default() += 1;
            }
        }
        for (&(from, to), &count) in &edges {
            if count != 1 || edges.get(&(to, from)) != Some(&1) {
                return Err(MeshDefect::OpenOrNonManifoldEdge(from, to));
            }
        }
        if self.volume() <= 0.0 {
            return Err(MeshDefect::InsideOut);
        }
        Ok(())
    }
}

pub(crate) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cylinder;

    #[test]
    fn detects_open_and_inverted_meshes() {
        let good = cylinder(10.0, 20.0, 16, 1).unwrap();
        assert_eq!(good.validate(), Ok(()));

        let mut open = good.clone();
        open.indices.pop();
        assert!(matches!(
            open.validate(),
            Err(MeshDefect::OpenOrNonManifoldEdge(..))
        ));

        let mut inverted = good.clone();
        inverted.indices.iter_mut().for_each(|t| t.swap(1, 2));
        assert_eq!(inverted.validate(), Err(MeshDefect::InsideOut));

        let mut nan = good;
        nan.positions[3][1] = f64::NAN;
        assert_eq!(nan.validate(), Err(MeshDefect::NonFiniteVertex(3)));
    }
}
