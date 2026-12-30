//! 표면을 겉, 안, 밑으로 나눈다. 유약을 어디에 입힐지 정하는 데 쓴다.

use crate::bvh::Bvh;
use crate::mesh::{cross, dot, sub};
use crate::TriangleMesh;
use std::f64::consts::TAU;
use std::num::NonZero;

type V = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Area {
    Outside = 0,
    /// 담는 쪽
    Inside = 1,
    /// 굽 안쪽이나 뚜껑의 턱 안쪽처럼 아래로 열린 곳
    Under = 2,
    /// 놓았을 때 바닥에 닿는 면
    Contact = 3,
}

const RAYS: usize = 24;
/// 고르지 않은 입구를 스치거나 틈으로 빠져나가도 되는 광선 수
const STRAY: usize = 3;
/// 굽의 따낸 자리로 빠져나가도 되는 광선 수. 굽 바깥에서는 절반이 빠져나간다.
const NOTCHED: usize = 9;
const LIFT_MM: f64 = 0.1;
const CONTACT_MM: f64 = 0.25;

/// 삼각형마다 어느 쪽인지. `body`는 손잡이와 구멍이 없는 몸통이며 `mesh`와 같은 자리에 놓여 있다.
///
/// 옆으로 둘러본 벽이 끊기지 않으면 안쪽이다. 몸통만 보고 재므로 손잡이나 투각에 흔들리지 않는다.
pub fn areas(mesh: &TriangleMesh, body: &TriangleMesh) -> Vec<Area> {
    let Some((lo, _)) = mesh.bounds() else {
        return Vec::new();
    };
    let floor = body.bounds().map_or(lo[1], |(lo, _)| lo[1]);
    // 굽이나 다리로 바닥이 땅에서 떠 있는지
    let raised = floor > lo[1] + CONTACT_MM;
    let around: Vec<V> = (0..RAYS)
        .map(|i| {
            let (s, c) = (TAU * (i as f64 + 0.37) / RAYS as f64).sin_cos();
            [c, 0.0, s]
        })
        .collect();
    let [whole, pot] = [mesh, body].map(|m| (m, Bvh::new(&m.positions, &m.indices)));
    let hits = |(m, bvh): &(&TriangleMesh, Bvh), from: V, to: V| {
        // 좁은 틈에서는 시작점이 흙 속일 수 있다. 흙에서 나가며 만난 면은 벽으로 세지 않는다.
        bvh.first_hit(&m.positions, &m.indices, from, to)
            .is_some_and(|(_, t)| {
                let [a, b, c] = m.indices[t as usize].map(|v| m.positions[v as usize]);
                dot(cross(sub(b, a), sub(c, a)), to) < 0.0
            })
    };
    let surrounded = |target: &(&TriangleMesh, Bvh), from: V, stray: usize| {
        let missed = around.iter().filter(|&&to| !hits(target, from, to));
        missed.take(stray + 1).count() <= stray
    };
    let classify = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|v| mesh.positions[v as usize]);
        let n = cross(sub(b, a), sub(c, a));
        let length = dot(n, n).sqrt();
        if length == 0.0 {
            return Area::Outside;
        }
        let n = n.map(|v| v / length);
        if n[1] < -0.7 && [a, b, c].iter().all(|p| p[1] < lo[1] + CONTACT_MM) {
            return Area::Contact;
        }
        let from = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0 + n[k] * LIFT_MM);
        if surrounded(&pot, from, STRAY) {
            if hits(&pot, from, [0.0, -1.0, 0.0]) {
                Area::Inside
            } else {
                Area::Under
            }
        } else if raised && n[1] < -0.7 && from[1] < floor + CONTACT_MM && from[1] > floor - 1.0 {
            // 다리 사이로 보이는 바닥
            Area::Under
        } else if surrounded(
            &whole,
            from,
            if raised && from[1] < floor {
                NOTCHED
            } else {
                0
            },
        ) {
            // 물대 속이거나 붙인 굽의 안쪽
            if hits(&whole, from, [0.0, -1.0, 0.0]) {
                Area::Inside
            } else {
                Area::Under
            }
        } else {
            Area::Outside
        }
    };
    let workers = std::thread::available_parallelism().map_or(1, NonZero::get);
    let share = mesh.indices.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let parts: Vec<_> = mesh
            .indices
            .chunks(share)
            .map(|part| scope.spawn(|| part.iter().map(classify).collect::<Vec<_>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().expect("판정은 실패하지 않는다"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cup, cylinder};

    fn at(mesh: &TriangleMesh, areas: &[Area], pick: impl Fn(V, V) -> bool) -> Vec<Area> {
        let mut found: Vec<Area> = Vec::new();
        for (t, &area) in mesh.indices.iter().zip(areas) {
            let [a, b, c] = t.map(|v| mesh.positions[v as usize]);
            let n = cross(sub(b, a), sub(c, a));
            let center = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            if pick(center, n) && !found.contains(&area) {
                found.push(area);
            }
        }
        found
    }

    #[test]
    fn tells_the_sides_of_a_cup_apart() {
        let mesh = cup(40.0, 90.0, 4.0, 64).unwrap();
        let areas = areas(&mesh, &mesh);
        let out = |c: V, n: V| c[0] * n[0] + c[2] * n[2];
        let side = |n: V| n[1].abs() < 1e-6;
        assert_eq!(
            at(&mesh, &areas, |c, n| side(n) && out(c, n) > 0.0),
            [Area::Outside]
        );
        assert_eq!(
            at(&mesh, &areas, |c, n| side(n) && out(c, n) < 0.0),
            [Area::Inside]
        );
        // 입술 윗면은 겉, 안쪽 바닥은 안
        assert_eq!(
            at(&mesh, &areas, |c, n| n[1] > 1e-6 && c[1] > 80.0),
            [Area::Outside]
        );
        assert_eq!(
            at(&mesh, &areas, |c, n| n[1] > 1e-6 && c[1] < 10.0),
            [Area::Inside]
        );
        assert_eq!(at(&mesh, &areas, |_, n| n[1] < -1e-6), [Area::Contact]);
    }

    #[test]
    fn an_upturned_cup_is_open_below() {
        let mut mesh = cup(40.0, 90.0, 4.0, 64).unwrap();
        for p in &mut mesh.positions {
            (p[1], p[2]) = (-p[1], -p[2]);
        }
        let areas = areas(&mesh, &mesh);
        assert!(areas.contains(&Area::Under) && !areas.contains(&Area::Inside));
    }

    #[test]
    fn a_solid_block_has_no_inside() {
        let mesh = cylinder(20.0, 30.0, 32, 1).unwrap();
        let areas = areas(&mesh, &mesh);
        assert!(!areas.contains(&Area::Inside) && !areas.contains(&Area::Under));
    }
}
