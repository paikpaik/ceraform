//! M1-3 완료 기준: 컵과 손잡이를 닫힌 단일 솔리드로 출력.

use ceramic_application::{build_mesh, export_mesh, inspect, AppError, Basis, Document, Edit};
use ceramic_domain::{BooleanOperation, Clay, Generator, Smoothing, Transform};
use std::f64::consts::FRAC_1_SQRT_2;

const CUP: Generator = Generator::Cylinder {
    diameter_mm: 80.0,
    height_mm: 90.0,
    wall_mm: Some(4.0),
};

fn at(position: [f64; 3]) -> Transform {
    Transform {
        position,
        ..Transform::IDENTITY
    }
}

fn handle() -> Generator {
    Generator::Sweep {
        path: vec![[0.0, 25.0], [28.0, 22.0], [30.0, -10.0], [0.0, -25.0]],
        width_mm: 16.0,
        thickness_mm: 8.0,
        end: None,
        section: Default::default(),
        flare_mm: 0.0,
    }
}

fn coil() -> Generator {
    Generator::Coil {
        plan: None,
        tip_mm: None,
        rows: Vec::new(),
        path: vec![[38.0, 0.0], [50.0, 35.0], [46.0, 75.0], [32.0, 100.0]],
        coil_mm: 9.0,
        base_mm: 7.0,
        smoothed: Smoothing::None,
    }
}

fn apply(doc: &mut Document, edit: Edit) -> Result<Option<String>, AppError> {
    let revision = doc.view().revision;
    doc.apply(revision, edit)
}

fn add(doc: &mut Document, name: &str, transform: Transform, generator: Generator) -> String {
    let edit = Edit::AddObject {
        name: name.into(),
        transform,
        generator,
    };
    apply(doc, edit).unwrap().unwrap()
}

fn join(doc: &mut Document, ids: &[&str], operation: BooleanOperation) -> Result<String, AppError> {
    let ids = ids.iter().map(|id| id.to_string()).collect();
    apply(doc, Edit::JoinObjects { ids, operation }).map(Option::unwrap)
}

fn shells(doc: &Document, id: &str) -> usize {
    let mesh = export_mesh(doc.object(id).unwrap(), Basis::Forming, &Clay::example()).unwrap();
    mesh.shell_volumes().len()
}

#[test]
fn handle_joins_the_cup_and_leaves_the_inside_clean() {
    for (body, x) in [(CUP, 30.0), (coil(), 40.0)] {
        let mut doc = Document::new();
        let cup = add(&mut doc, "몸체", at([5.0, 0.0, 0.0]), body.clone());
        // 손잡이 끝이 벽을 뚫고 안쪽까지 들어온 상태
        let grip = add(&mut doc, "손잡이", at([5.0 + x, 45.0, 0.0]), handle());
        let id = join(&mut doc, &[&cup, &grip], BooleanOperation::Union).unwrap();
        assert_eq!(doc.project().objects.len(), 1);
        assert_eq!(shells(&doc, &id), 1);

        let joined = &doc.object(&id).unwrap().generator;
        let report = inspect(joined, &Clay::example()).unwrap();
        let alone = inspect(&body, &Clay::example()).unwrap();
        let ratio = report.capacity_ml.unwrap() / alone.capacity_ml.unwrap();
        assert!((ratio - 1.0).abs() < 0.01, "{ratio}");
        assert_eq!(report.coils, alone.coils);
        assert_eq!(report.trapped_voids, 0);
        let grown = report.finished_volume_cm3 - alone.finished_volume_cm3;
        assert!(grown > 5.0 && grown < 15.0, "{grown}");
        let clay = report.clay_volume_cm3 - alone.clay_volume_cm3;
        let formed = report.forming_volume_cm3 - alone.forming_volume_cm3;
        assert!((clay - formed).abs() < 1e-6);

        if body == CUP {
            // 안쪽 면보다 안으로 들어온 정점이 없다. 바닥(y=4) 위만 본다.
            let mesh = build_mesh(joined).unwrap();
            let inside = |p: &&[f64; 3]| p[1] > 4.1 && p[0].hypot(p[2]) < 35.9;
            assert_eq!(mesh.positions.iter().filter(inside).count(), 0);
        }
    }
}

#[test]
fn cup_joins_at_many_positions_and_angles() {
    joins_at_many_positions(CUP, 38.0);
}

#[test]
fn coil_vessel_joins_at_many_positions_and_angles() {
    joins_at_many_positions(coil(), 48.0);
}

// 조각한 기물도 손잡이 끝이 안쪽에 남지 않아야 한다. 느려서 나란히 돌도록 나눴다.
#[test]
fn sculpted_cup_joins_as_cleanly_as_the_original() {
    joins_at_many_positions(sculpted(CUP, false), 38.0);
}

#[test]
fn sculpted_coil_vessel_joins_as_cleanly_as_the_original() {
    joins_at_many_positions(sculpted(coil(), false), 48.0);
}

/// 바닥에 구멍이 있어 물이 새는 기물도 안쪽은 안쪽이다.
#[test]
fn sculpted_cup_with_a_drain_joins_cleanly() {
    joins_at_many_positions(sculpted(CUP, true), 38.0);
}

#[test]
fn sculpted_coil_vessel_with_a_drain_joins_cleanly() {
    joins_at_many_positions(sculpted(coil(), true), 48.0);
}

fn sculpted(body: Generator, drained: bool) -> Generator {
    let mut doc = Document::new();
    let mut id = add(&mut doc, "몸체", at([0.0; 3]), body);
    if drained {
        let hole = Generator::Cylinder {
            diameter_mm: 12.0,
            height_mm: 30.0,
            wall_mm: None,
        };
        let hole = add(&mut doc, "구멍", at([0.0, -5.0, 0.0]), hole);
        id = join(&mut doc, &[&id, &hole], BooleanOperation::Difference).unwrap();
    }
    let detail_mm = 3.0;
    apply(&mut doc, Edit::PrepareSculpt { id, detail_mm }).unwrap();
    doc.project().objects[0].generator.clone()
}

fn joins_at_many_positions(body: Generator, wall: f64) {
    let alone = &inspect(&body, &Clay::example()).unwrap();
    let body = &body;
    std::thread::scope(|scope| {
        for step in 0..12 {
            scope.spawn(move || {
                let t = step as f64;
                // 손잡이를 기물 둘레로 돌리면서 높이와 기울기를 함께 바꾼다.
                let turn = |axis: usize, degrees: f64| {
                    let half = degrees.to_radians() / 2.0;
                    let mut q = [0.0, 0.0, 0.0, half.cos()];
                    q[axis] = half.sin();
                    Transform {
                        rotation_quaternion: q,
                        ..Transform::IDENTITY
                    }
                };
                let place = turn(1, t * 30.0)
                    .compose(&at([wall - t * 0.7, 35.0 + t * 1.3, 0.0]))
                    .compose(&turn(0, t * 4.0));
                let mut doc = Document::new();
                let a = add(&mut doc, "몸체", at([0.0; 3]), body.clone());
                let b = add(&mut doc, "손잡이", place, handle());
                let id = join(&mut doc, &[&a, &b], BooleanOperation::Union)
                    .unwrap_or_else(|e| panic!("{step}: {e}"));
                assert_eq!(shells(&doc, &id), 1, "{step}");
                let report =
                    inspect(&doc.object(&id).unwrap().generator, &Clay::example()).unwrap();
                assert_eq!(report.trapped_voids, 0, "{step}");
                match (report.capacity_ml, alone.capacity_ml) {
                    (Some(joined), Some(alone)) => {
                        assert!(
                            (joined / alone - 1.0).abs() < 0.012,
                            "{step}: {joined} {alone}"
                        )
                    }
                    (joined, alone) => assert_eq!(joined, alone, "{step}"),
                }
                // 바깥에서 붙인 만큼만 늘어난다. 끝이 안쪽에 남으면 이보다 커진다.
                let mesh = build_mesh(&doc.object(&id).unwrap().generator).unwrap();
                let floor = 12.0;
                let inside =
                    |p: &&[f64; 3]| p[1] > floor && p[1] < 80.0 && p[0].hypot(p[2]) < wall * 0.7;
                assert_eq!(mesh.positions.iter().filter(inside).count(), 0, "{step}");
            });
        }
    });
}

#[test]
fn separating_restores_parts_where_they_were() {
    let turned = Transform {
        position: [12.0, 3.0, -7.0],
        rotation_quaternion: [0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2],
    };
    let mut doc = Document::new();
    let cup = add(&mut doc, "컵", turned.clone(), CUP);
    let grip_at = turned.compose(&at([38.0, 45.0, 0.0]));
    let grip = add(&mut doc, "손잡이", grip_at.clone(), handle());
    let before = doc.project().clone();

    let id = join(&mut doc, &[&cup, &grip], BooleanOperation::Union).unwrap();
    // 이미 합친 객체에 붙이면 같은 단계에 파트가 늘어난다.
    let second = turned.compose(&Transform {
        position: [-38.0, 45.0, 0.0],
        rotation_quaternion: [0.0, 1.0, 0.0, 0.0],
    });
    let other = add(&mut doc, "손잡이", second, handle());
    let id = join(&mut doc, &[&id, &other], BooleanOperation::Union).unwrap();
    let Generator::Boolean { parts, .. } = &doc.object(&id).unwrap().generator else {
        panic!("합친 객체여야 한다");
    };
    assert_eq!(parts.len(), 3);
    assert_eq!(shells(&doc, &id), 1);

    apply(&mut doc, Edit::SeparateObject { id }).unwrap();
    let after = &doc.project().objects;
    let names: Vec<_> = after.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["컵", "손잡이", "손잡이 2"]);
    for (old, new) in before.objects.iter().zip(after) {
        assert_eq!(old.generator, new.generator);
        for p in [[0.0; 3], [10.0, 20.0, 30.0]] {
            let (a, b) = (old.transform.apply(p), new.transform.apply(p));
            assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9));
        }
    }
    for _ in 0..4 {
        let revision = doc.view().revision;
        doc.undo(revision).unwrap();
    }
    assert_eq!(*doc.project(), before);
}

#[test]
fn joined_object_survives_saving() {
    let mut doc = Document::new();
    let cup = add(&mut doc, "컵", at([0.0; 3]), CUP);
    let grip = add(&mut doc, "손잡이", at([38.0, 45.0, 0.0]), handle());
    join(&mut doc, &[&cup, &grip], BooleanOperation::Union).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("컵.ceramic");
    ceramic_io::save_project(&path, doc.project()).unwrap();
    let project = ceramic_io::load_project(&path).unwrap();
    let reopened = Document::open(project, path).unwrap();
    assert_eq!(reopened.project(), doc.project());
}

#[test]
fn unusable_results_are_refused_and_change_nothing() {
    let mut doc = Document::new();
    let cup = add(&mut doc, "컵", at([0.0; 3]), CUP);
    let far = add(&mut doc, "손잡이", at([60.0, 45.0, 0.0]), handle());
    let slab = |w: f64, h: f64| Generator::Box {
        width_mm: w,
        depth_mm: w,
        height_mm: h,
        wall_mm: None,
    };
    let inner = add(&mut doc, "안쪽", at([0.0, 10.0, 0.0]), slab(20.0, 20.0));
    // 컵을 위아래로 갈라 놓는 판
    let blade = add(&mut doc, "칼", at([0.0, 40.0, 0.0]), slab(100.0, 5.0));
    let whole = add(&mut doc, "덩어리", at([0.0, -5.0, 0.0]), slab(200.0, 200.0));
    let before = doc.view().revision;
    use BooleanOperation::{Difference, Union};
    for (ids, operation, reason) in [
        (vec![&cup, &far], Union, "떨어진"),
        (vec![&cup, &inner], Union, "안쪽"),
        (vec![&cup, &far], Difference, "겹치지 않아"),
        (vec![&cup, &blade], Difference, "2조각"),
        (vec![&cup, &whole], Difference, "남는 부분"),
        (vec![&cup, &cup], Union, "서로 다른"),
        (vec![&cup], Union, "2개 이상"),
    ] {
        let ids: Vec<_> = ids.into_iter().map(String::as_str).collect();
        let error = join(&mut doc, &ids, operation).unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
        assert_eq!(doc.view().revision, before);
    }
}

#[test]
fn cutting_needs_the_clay_before_cutting() {
    let mut doc = Document::new();
    let cup = add(&mut doc, "컵", at([0.0; 3]), CUP);
    let drill = Generator::Cylinder {
        diameter_mm: 10.0,
        height_mm: 20.0,
        wall_mm: None,
    };
    let drill = add(&mut doc, "구멍", at([0.0, -5.0, 0.0]), drill);
    let id = join(&mut doc, &[&cup, &drill], BooleanOperation::Difference).unwrap();
    let clay = Clay::example();
    let report = inspect(&doc.object(&id).unwrap().generator, &clay).unwrap();
    let alone = inspect(&CUP, &clay).unwrap();
    // 바닥에 지름 10mm 구멍 하나 (128각형 근사)
    let removed = alone.finished_volume_cm3 - report.finished_volume_cm3;
    assert!((removed - 0.314).abs() < 0.001, "{removed}");
    assert_eq!(report.clay_volume_cm3, alone.clay_volume_cm3);
    assert_eq!(report.capacity_ml, None);
}

#[test]
fn sealed_space_is_reported() {
    let mut doc = Document::new();
    let cup = add(&mut doc, "컵", at([0.0; 3]), CUP);
    let lid = Generator::Cylinder {
        diameter_mm: 80.0,
        height_mm: 5.0,
        wall_mm: None,
    };
    let lid = add(&mut doc, "뚜껑", at([0.0, 90.0, 0.0]), lid);
    let id = join(&mut doc, &[&cup, &lid], BooleanOperation::Union).unwrap();
    let report = inspect(&doc.object(&id).unwrap().generator, &Clay::example()).unwrap();
    assert_eq!(report.trapped_voids, 1);
    assert_eq!(report.capacity_ml, None);
}

/// 시간은 `cargo test --release -- --ignored --nocapture`로 잰다.
#[test]
#[ignore]
fn joining_time() {
    for (name, body, x) in [
        ("원통", CUP, 38.0),
        ("코일", coil(), 45.0),
        ("조각한 원통", sculpted(CUP, false), 38.0),
        ("조각한 코일", sculpted(coil(), false), 45.0),
    ] {
        let mut doc = Document::new();
        let a = add(&mut doc, "몸체", at([0.0; 3]), body);
        let b = add(&mut doc, "손잡이", at([x, 45.0, 0.0]), handle());
        let start = std::time::Instant::now();
        let id = join(&mut doc, &[&a, &b], BooleanOperation::Union).unwrap();
        let first = start.elapsed();
        let mesh = build_mesh(&doc.object(&id).unwrap().generator).unwrap();
        println!(
            "{name}: {first:?}, 삼각형 {}, 다시 {:?}",
            mesh.indices.len(),
            start.elapsed() - first
        );
        let start = std::time::Instant::now();
        inspect(&doc.object(&id).unwrap().generator, &Clay::example()).unwrap();
        println!("  치수 확인 {:?}", start.elapsed());
    }
}
