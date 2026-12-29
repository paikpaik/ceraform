use crate::TriangleMesh;

/// 점 개수가 같은 고리들을 차례로 이어 양 끝이 막힌 솔리드를 만든다.
///
/// 고리는 진행 방향에서 반시계로 돌아야 하고, `cap`은 고리 안의 인덱스로 같은 방향을 따른다.
pub(crate) fn loft(rings: &[Vec<[f64; 3]>], cap: &[[u32; 3]]) -> TriangleMesh {
    loft_between(rings, [cap, cap])
}

/// 양 끝의 모양이 달라 막는 삼각형도 다른 `loft`. 뒤집어 읽는 것은 여기서 한다.
pub(crate) fn loft_between(rings: &[Vec<[f64; 3]>], caps: [&[[u32; 3]]; 2]) -> TriangleMesh {
    let n = rings[0].len() as u32;
    let last = (rings.len() as u32 - 1) * n;
    let mut mesh = TriangleMesh {
        positions: rings.concat(),
        indices: Vec::with_capacity(2 * (last as usize + caps[0].len())),
    };
    for a in (0..last).step_by(n as usize) {
        let b = a + n;
        for j in 0..n {
            let k = (j + 1) % n;
            mesh.indices.push([a + j, a + k, b + j]);
            mesh.indices.push([a + k, b + k, b + j]);
        }
    }
    let first = caps[0].iter().map(|&[i, j, k]| [i, k, j]);
    mesh.indices.extend(first);
    mesh.indices
        .extend(caps[1].iter().map(|t| t.map(|i| last + i)));
    mesh
}

/// 고리들을 차례로 잇고 마지막을 처음과 이어, 가운데가 뚫린 솔리드를 만든다.
pub(crate) fn loft_ring(rings: &[Vec<[f64; 3]>]) -> TriangleMesh {
    let n = rings[0].len() as u32;
    let count = rings.len() as u32;
    let mut mesh = TriangleMesh {
        positions: rings.concat(),
        indices: Vec::with_capacity(2 * (n * count) as usize),
    };
    for i in 0..count {
        let (a, b) = (i * n, (i + 1) % count * n);
        for j in 0..n {
            let k = (j + 1) % n;
            mesh.indices.push([a + j, a + k, b + j]);
            mesh.indices.push([a + k, b + k, b + j]);
        }
    }
    mesh
}

/// 볼록한 고리를 막는 부채꼴 삼각형.
pub(crate) fn fan(n: u32) -> Vec<[u32; 3]> {
    (1..n - 1).map(|j| [0, j, j + 1]).collect()
}
