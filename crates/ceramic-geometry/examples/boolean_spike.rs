//! M0 기술 검증: Boolean 커널 후보와 메시 조각 비용 비교.
//! 실행: cargo run --release -p ceramic-geometry --example boolean_spike

use boolmesh::prelude as bm;
use ceramic_geometry::{cup, cylinder, tube, TriangleMesh};
use manifold_rust::manifold::Manifold as Mr;
use manifold_rust::types::{BooleanEngine, Error, MeshGL64, OpType};
use std::f64::consts::PI;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Union,
    Subtract,
    Intersect,
}

fn moved(mut mesh: TriangleMesh, offset: [f64; 3]) -> TriangleMesh {
    for p in &mut mesh.positions {
        for (v, o) in p.iter_mut().zip(offset) {
            *v += o;
        }
    }
    mesh
}

fn handle(sections: u32, radial: u32) -> TriangleMesh {
    // 끝이 컵 벽(반지름 36~40) 안에서 멈추는 C자 손잡이
    let path: Vec<_> = (0..=sections)
        .map(|i| {
            let a = PI * i as f64 / sections as f64;
            [38.0 + 32.0 * a.sin(), 50.0 + 25.0 * a.cos()]
        })
        .collect();
    tube(&path, 6.0, radial).unwrap()
}

/// 완만한 요철로 조각된 표면을 흉내 낸다.
fn bumpy(mut mesh: TriangleMesh) -> TriangleMesh {
    for p in &mut mesh.positions {
        let k = 1.0 + 0.012 * (p[1] * 0.31).sin() * (p[0] * 0.23 + p[2] * 0.17).cos();
        p[0] *= k;
        p[2] *= k;
    }
    mesh
}

fn to_mr(m: &TriangleMesh) -> Result<Mr, String> {
    let gl = MeshGL64 {
        num_prop: 3,
        vert_properties: m.positions.iter().flatten().copied().collect(),
        tri_verts: m.indices.iter().flatten().map(|&i| i as u64).collect(),
        ..Default::default()
    };
    let out = Mr::from_mesh_gl64(&gl);
    match out.status() {
        Error::NoError => Ok(out),
        e => Err(format!("{e:?}")),
    }
}

fn run_mr(
    a: &TriangleMesh,
    b: &TriangleMesh,
    op: Op,
    engine: BooleanEngine,
) -> Result<TriangleMesh, String> {
    let op = match op {
        Op::Union => OpType::Add,
        Op::Subtract => OpType::Subtract,
        Op::Intersect => OpType::Intersect,
    };
    let out = to_mr(a)?.boolean_with_engine(&to_mr(b)?, op, engine);
    if out.status() != Error::NoError {
        return Err(format!("{:?}", out.status()));
    }
    let gl = out.get_mesh_gl64(-1);
    let stride = gl.num_prop as usize;
    let mut remap: Vec<u32> = (0..(gl.vert_properties.len() / stride) as u32).collect();
    for (&from, &to) in gl.merge_from_vert.iter().zip(&gl.merge_to_vert) {
        remap[from as usize] = to as u32;
    }
    Ok(TriangleMesh {
        positions: gl
            .vert_properties
            .chunks(stride)
            .map(|p| [p[0], p[1], p[2]])
            .collect(),
        indices: gl
            .tri_verts
            .chunks(3)
            .map(|t| [0, 1, 2].map(|i| remap[t[i] as usize]))
            .collect(),
    })
}

fn run_bm(a: &TriangleMesh, b: &TriangleMesh, op: Op) -> Result<TriangleMesh, String> {
    let convert = |m: &TriangleMesh| -> Result<bm::Manifold, String> {
        bm::Manifold::new(
            &m.positions.iter().flatten().copied().collect::<Vec<_>>(),
            &m.indices
                .iter()
                .flatten()
                .map(|&i| i as usize)
                .collect::<Vec<_>>(),
        )
    };
    let op = match op {
        Op::Union => bm::OpType::Add,
        Op::Subtract => bm::OpType::Subtract,
        Op::Intersect => bm::OpType::Intersect,
    };
    let out = bm::compute_boolean(&convert(a)?, &convert(b)?, op)?;
    Ok(TriangleMesh {
        positions: out.ps.iter().map(|p| [p.x, p.y, p.z]).collect(),
        indices: out
            .hs
            .chunks(3)
            .map(|t| [0, 1, 2].map(|i| t[i].tail as u32))
            .collect(),
    })
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));

    let slab = || cylinder(50.0, 6.0, 128, 1).unwrap();
    let coil = |y: f64| {
        // 닫힌 고리 대신 긴 띠 두 줄로 코일 접합을 시험
        moved(
            tube(&[[-60.0, 0.0], [60.0, 0.0]], 5.0, 48).unwrap(),
            [0.0, y, 0.0],
        )
    };
    let cases: Vec<(&str, TriangleMesh, TriangleMesh)> = vec![
        (
            "컵+손잡이",
            cup(40.0, 90.0, 4.0, 128).unwrap(),
            handle(48, 32),
        ),
        (
            "컵+손잡이(고해상도)",
            cup(40.0, 90.0, 4.0, 1024).unwrap(),
            handle(256, 128),
        ),
        (
            "판 위의 원통(면 접촉)",
            slab(),
            moved(cylinder(30.0, 40.0, 128, 1).unwrap(), [0.0, 6.0, 0.0]),
        ),
        (
            "같은 크기 원통 쌓기",
            slab(),
            moved(slab(), [0.0, 6.0, 0.0]),
        ),
        ("코일 겹침", coil(0.0), coil(8.0)),
        ("코일 선 접촉", coil(0.0), coil(10.0)),
        ("떨어진 파트", coil(0.0), coil(30.0)),
        ("완전히 같은 형상", slab(), slab()),
        (
            "요철 원통+손잡이",
            bumpy(cylinder(40.0, 90.0, 256, 90).unwrap()),
            handle(96, 64),
        ),
    ];

    type Engine = (
        &'static str,
        fn(&TriangleMesh, &TriangleMesh, Op) -> Result<TriangleMesh, String>,
    );
    let engines: [Engine; 3] = [
        ("manifold-rust exact", |a, b, o| {
            run_mr(a, b, o, BooleanEngine::Exact)
        }),
        ("manifold-rust auto", |a, b, o| {
            run_mr(a, b, o, BooleanEngine::Auto)
        }),
        ("boolmesh", run_bm),
    ];

    println!("| 사례 | 엔진 | 합집합 | 닫힘 | 체적 항등식 오차 | A-B 닫힘 |");
    println!("|---|---|---:|---|---:|---|");
    for (name, a, b) in &cases {
        a.validate().unwrap();
        b.validate().unwrap();
        for (engine, run) in &engines {
            let call = |op| {
                let start = Instant::now();
                let out = catch_unwind(AssertUnwindSafe(|| run(a, b, op)))
                    .unwrap_or_else(|_| Err("panic".into()));
                (out, start.elapsed().as_secs_f64() * 1e3)
            };
            let (union, ms) = call(Op::Union);
            let (subtract, _) = call(Op::Subtract);
            let (intersect, _) = call(Op::Intersect);
            let volume =
                |r: &Result<TriangleMesh, String>| r.as_ref().map_or(f64::NAN, |m| m.volume());
            let state = |r: &Result<TriangleMesh, String>| match r {
                Err(e) => format!("실패 {e}"),
                Ok(m) if m.indices.is_empty() => "빈 결과".into(),
                Ok(m) => m
                    .validate()
                    .map_or_else(|d| format!("{d:?}"), |_| "OK".into()),
            };
            // V(A∪B) + V(A∩B) = V(A) + V(B)
            let total = a.volume() + b.volume();
            let error = (volume(&union) + volume(&intersect) - total).abs() / total;
            println!(
                "| {name} | {engine} | {ms:.1}ms | {} | {error:.1e} | {} |",
                state(&union),
                state(&subtract)
            );
        }
    }

    sculpt_cost();
}

/// 브러시 한 번에 드는 비용: 영향 범위의 정점 이동 + 전체 자기교차 검사.
fn sculpt_cost() {
    println!("\n| 조각 메시 | 브러시 1회 | 변경 정점 | undo 크기 | 자기교차 검사 |");
    println!("|---|---:|---:|---:|---:|");
    for (radial, vertical) in [(256, 98), (512, 200), (1024, 244)] {
        let mut mesh = cylinder(40.0, 90.0, radial, vertical).unwrap();
        let center = [40.0, 45.0, 0.0];
        let (radius, strength) = (15.0_f64, 2.0);
        let start = Instant::now();
        let mut undo: Vec<(u32, [f64; 3])> = Vec::new();
        for (i, p) in mesh.positions.iter_mut().enumerate() {
            let d2: f64 = p.iter().zip(center).map(|(a, b)| (a - b).powi(2)).sum();
            if d2 < radius * radius {
                undo.push((i as u32, *p));
                p[0] -= strength * (1.0 - d2 / (radius * radius)).powi(2);
            }
        }
        let brush = start.elapsed().as_secs_f64() * 1e3;
        mesh.validate().unwrap();
        let start = Instant::now();
        let crossing = to_mr(&mesh).unwrap().has_self_intersections();
        println!(
            "| {}개 삼각형 | {brush:.2}ms | {} | {}KB | {:.0}ms ({}) |",
            mesh.indices.len(),
            undo.len(),
            undo.len() * std::mem::size_of::<(u32, [f64; 3])>() / 1024,
            start.elapsed().as_secs_f64() * 1e3,
            if crossing { "교차" } else { "정상" }
        );
    }
}
