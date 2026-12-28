use crate::{GeometryError, TriangleMesh};
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{BooleanEngine, Error, MeshGL64, OpType};
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOp {
    Union,
    Difference,
}

/// 닫힌 두 솔리드를 합치거나 뺀다. 남는 부분이 없으면 빈 메시를 돌려준다.
pub fn boolean(
    a: &TriangleMesh,
    b: &TriangleMesh,
    op: BooleanOp,
) -> Result<TriangleMesh, GeometryError> {
    // 외부 라이브러리의 예외적인 중단이 편집 중인 문서까지 멈추지 않게 한다.
    catch_unwind(AssertUnwindSafe(|| {
        let op = match op {
            BooleanOp::Union => OpType::Add,
            BooleanOp::Difference => OpType::Subtract,
        };
        let out = to_manifold(a)?.boolean_with_engine(&to_manifold(b)?, op, BooleanEngine::Exact);
        checked(&out)?;
        Ok(from_manifold(&out))
    }))
    .unwrap_or(Err(GeometryError::BooleanFailed))
}

/// 연산 뒤에 남은 납작한 삼각형과 불필요한 점을 없앤다. 표면은 1백만분의 1mm 안에서만 움직인다.
///
/// 다음 연산에서 면이 정확히 맞닿아야 할 수 있으므로 모든 연산을 마친 뒤 한 번만 쓴다.
pub fn tidy(mesh: &TriangleMesh) -> Result<TriangleMesh, GeometryError> {
    const TOLERANCE_MM: f64 = 1e-6;
    catch_unwind(AssertUnwindSafe(|| {
        let out = to_manifold(mesh)?.simplify(TOLERANCE_MM);
        checked(&out)?;
        Ok(from_manifold(&out))
    }))
    .unwrap_or(Err(GeometryError::BooleanFailed))
}

fn checked(solid: &Manifold) -> Result<(), GeometryError> {
    match solid.status() {
        Error::NoError => Ok(()),
        _ => Err(GeometryError::BooleanFailed),
    }
}

fn to_manifold(mesh: &TriangleMesh) -> Result<Manifold, GeometryError> {
    let solid = Manifold::from_mesh_gl64(&MeshGL64 {
        num_prop: 3,
        vert_properties: mesh.positions.iter().flatten().copied().collect(),
        tri_verts: mesh.indices.iter().flatten().map(|&i| i as u64).collect(),
        ..Default::default()
    });
    checked(&solid)?;
    Ok(solid)
}

fn from_manifold(solid: &Manifold) -> TriangleMesh {
    let gl = solid.get_mesh_gl64(-1);
    let stride = gl.num_prop as usize;
    // 원본 면의 경계에서 나뉜 정점을 다시 하나로 잇는다.
    let mut target: Vec<u32> = (0..(gl.vert_properties.len() / stride) as u32).collect();
    for (&from, &to) in gl.merge_from_vert.iter().zip(&gl.merge_to_vert) {
        target[from as usize] = to as u32;
    }
    let mut mesh = TriangleMesh::default();
    let mut index = vec![u32::MAX; target.len()];
    for t in gl.tri_verts.as_chunks::<3>().0 {
        mesh.indices.push(t.map(|i| {
            let v = target[i as usize] as usize;
            if index[v] == u32::MAX {
                index[v] = mesh.positions.len() as u32;
                let p = &gl.vert_properties[v * stride..];
                mesh.positions.push([p[0], p[1], p[2]]);
            }
            index[v]
        }));
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cup, cylinder, tube};
    use std::f64::consts::PI;

    fn moved(mut mesh: TriangleMesh, offset: [f64; 3]) -> TriangleMesh {
        for p in &mut mesh.positions {
            *p = [0, 1, 2].map(|i| p[i] + offset[i]);
        }
        mesh
    }

    fn rod(y: f64) -> TriangleMesh {
        let rod = tube(&[[-60.0, 0.0], [60.0, 0.0]], 5.0, 48).unwrap();
        moved(rod, [0.0, y, 0.0])
    }

    /// 이름, A, B, 합쳤을 때의 덩어리 수
    fn cases() -> Vec<(&'static str, TriangleMesh, TriangleMesh, usize)> {
        let slab = || cylinder(50.0, 6.0, 128, 1).unwrap();
        let path: Vec<_> = (0..=48)
            .map(|i| {
                let a = PI * i as f64 / 48.0;
                [38.0 + 32.0 * a.sin(), 50.0 + 25.0 * a.cos()]
            })
            .collect();
        let handle = tube(&path, 6.0, 32).unwrap();
        let post = cylinder(30.0, 40.0, 128, 1).unwrap();
        vec![
            ("컵+손잡이", cup(40.0, 90.0, 4.0, 128).unwrap(), handle, 1),
            ("면 접촉", slab(), moved(post, [0.0, 6.0, 0.0]), 1),
            ("같은 크기 쌓기", slab(), moved(slab(), [0.0, 6.0, 0.0]), 1),
            ("겹친 막대", rod(0.0), rod(8.0), 1),
            ("선 접촉", rod(0.0), rod(10.0), 2),
            ("떨어진 막대", rod(0.0), rod(30.0), 2),
            ("같은 형상", slab(), slab(), 1),
        ]
    }

    #[test]
    fn results_are_closed_and_volumes_add_up() {
        for (name, a, b, bodies) in cases() {
            let union = boolean(&a, &b, BooleanOp::Union).unwrap();
            assert_eq!(union.validate(), Ok(()), "{name}");
            assert_eq!(union.shell_volumes().len(), bodies, "{name}");
            let rest = boolean(&a, &b, BooleanOp::Difference).unwrap();
            if !rest.indices.is_empty() {
                assert_eq!(rest.validate(), Ok(()), "{name}");
            }
            // V(A∪B) = V(B) + V(A−B)
            let error = union.volume() - b.volume() - rest.volume();
            assert!(error.abs() < 1e-9 * union.volume(), "{name}: {error}");
        }
    }

    #[test]
    fn enclosed_space_is_a_negative_shell() {
        let hole = moved(cylinder(5.0, 5.0, 16, 1).unwrap(), [0.0, 5.0, 0.0]);
        let block = cylinder(20.0, 20.0, 32, 1).unwrap();
        let hollow = boolean(&block, &hole, BooleanOp::Difference).unwrap();
        let mut shells = hollow.shell_volumes();
        shells.sort_by(f64::total_cmp);
        assert_eq!(shells.len(), 2);
        assert!((shells[0] + hole.volume()).abs() < 1e-9);
    }
}
