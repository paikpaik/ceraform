//! M1-4 완료 기준: 조각한 기물의 undo, 저장·재개, 검증된 STL 출력.

use ceramic_application::{
    check_shape, export_mesh, inspect, sculptor, AppError, Basis, Document, Edit,
};
use ceramic_domain::{BooleanOperation, Clay, Generator, SculptMesh, Transform};
use ceramic_geometry::{Brush, Ray, SculptTool};

const CUP: Generator = Generator::Cylinder {
    diameter_mm: 80.0,
    height_mm: 90.0,
    wall_mm: Some(4.0),
};

fn apply(doc: &mut Document, edit: Edit) -> Result<Option<String>, AppError> {
    let revision = doc.view().revision;
    doc.apply(revision, edit)
}

fn add(doc: &mut Document, x: f64, generator: Generator) -> String {
    let edit = Edit::AddObject {
        name: "파트".into(),
        transform: Transform {
            position: [x, 0.0, 0.0],
            ..Transform::IDENTITY
        },
        generator,
    };
    apply(doc, edit).unwrap().unwrap()
}

fn mesh_of(doc: &Document, id: &str) -> SculptMesh {
    match &doc.object(id).unwrap().generator {
        Generator::Sculpted { mesh, .. } => mesh.clone(),
        other => panic!("조각한 객체여야 한다: {other:?}"),
    }
}

fn stroke(doc: &mut Document, id: &str, invert: bool) -> Result<SculptMesh, AppError> {
    let before = mesh_of(doc, id);
    let mut tool = sculptor(&before);
    let brush = Brush {
        tool: SculptTool::Push,
        radius: 12.0,
        depth: 2.0,
        min_wall: 2.0,
        repeat: 1,
        invert,
    };
    let ray = |y: f64| Ray {
        origin: [100.0, y, 0.0],
        direction: [-1.0, 0.0, 0.0],
    };
    tool.begin(brush, ray(40.0)).unwrap();
    tool.extend(&[ray(60.0)]);
    let positions = tool.finish().unwrap();
    let revision = doc.view().revision;
    doc.commit_stroke(revision, id, &before, &positions)
}

fn sculpted_cup(doc: &mut Document) -> String {
    let id = add(doc, 0.0, CUP);
    let edit = Edit::PrepareSculpt {
        id: id.clone(),
        detail_mm: 3.0,
    };
    apply(doc, edit).unwrap();
    id
}

#[test]
fn strokes_can_be_undone_saved_and_exported() {
    let mut doc = Document::new();
    let id = sculpted_cup(&mut doc);
    let start = mesh_of(&doc, &id);
    let clay = Clay::example();
    // 세분화만으로는 치수가 달라지지 않는다.
    let volume = |doc: &Document| {
        let report = inspect(&doc.object(&id).unwrap().generator, &clay).unwrap();
        report.finished_volume_cm3
    };
    let plain = inspect(&CUP, &clay).unwrap().finished_volume_cm3;
    assert!((volume(&doc) / plain - 1.0).abs() < 1e-5);

    let first = stroke(&mut doc, &id, false).unwrap();
    let second = stroke(&mut doc, &id, false).unwrap();
    let revision = doc.view().revision;
    doc.undo(revision).unwrap();
    assert_eq!(mesh_of(&doc, &id), first);
    let revision = doc.view().revision;
    doc.redo(revision).unwrap();
    assert_eq!(mesh_of(&doc, &id), second);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("조각.ceramic");
    ceramic_io::save_project(&path, doc.project()).unwrap();
    let saved: Vec<_> = second.positions().collect();
    // 앱을 껐다 켠 것처럼 메모리의 메시를 모두 버린 뒤 다시 연다.
    drop((doc, start, first, second));
    let doc = Document::open(ceramic_io::load_project(&path).unwrap(), path).unwrap();
    assert!(mesh_of(&doc, &id).positions().eq(saved));

    let object = doc.object(&id).unwrap();
    for basis in [Basis::Finished, Basis::Forming] {
        export_mesh(object, basis, &clay).unwrap();
    }
    let check = check_shape(&object.generator).unwrap();
    assert!(!check.self_intersecting);
    // 벽을 비스듬히 밀면 비탈에서 수직으로 잰 두께는 조금 얇아진다.
    let thin = check.thinnest_mm.unwrap();
    assert!(thin > 3.4 && thin < 4.05, "{check:?}");
}

#[test]
fn original_shape_is_kept_and_refining_keeps_the_sculpt() {
    let mut doc = Document::new();
    let id = sculpted_cup(&mut doc);
    let before = stroke(&mut doc, &id, true).unwrap();
    let finer = Edit::PrepareSculpt {
        id: id.clone(),
        detail_mm: 1.5,
    };
    apply(&mut doc, finer).unwrap();
    assert!(mesh_of(&doc, &id).indices().len() > 2 * before.indices().len());
    let Generator::Sculpted { source, .. } = &doc.object(&id).unwrap().generator else {
        unreachable!()
    };
    assert_eq!(**source, CUP);

    let revision = doc.view().revision;
    let absurd = Edit::PrepareSculpt {
        id,
        detail_mm: 0.05,
    };
    assert!(apply(&mut doc, absurd).is_err());
    assert_eq!(doc.view().revision, revision);
}

#[test]
fn stale_strokes_are_refused() {
    let mut doc = Document::new();
    let id = sculpted_cup(&mut doc);
    let old = mesh_of(&doc, &id);
    stroke(&mut doc, &id, false).unwrap();
    let positions: Vec<_> = old.positions().collect();
    let revision = doc.view().revision;
    assert_eq!(
        doc.commit_stroke(revision, &id, &old, &positions)
            .unwrap_err(),
        AppError::RevisionConflict
    );
}

#[test]
fn sculpted_parts_join_and_joined_parts_sculpt() {
    let mut doc = Document::new();
    let cup = sculpted_cup(&mut doc);
    stroke(&mut doc, &cup, false).unwrap();
    let handle = Generator::Sweep {
        path: vec![[0.0, 70.0], [28.0, 67.0], [30.0, 35.0], [0.0, 20.0]],
        width_mm: 16.0,
        thickness_mm: 8.0,
        end: None,
        section: Default::default(),
        flare_mm: 0.0,
    };
    let handle = add(&mut doc, 38.0, handle);
    let join = Edit::JoinObjects {
        ids: vec![cup, handle],
        operation: BooleanOperation::Union,
    };
    let id = apply(&mut doc, join).unwrap().unwrap();
    let again = Edit::PrepareSculpt {
        id: id.clone(),
        detail_mm: 3.0,
    };
    apply(&mut doc, again).unwrap();
    // 안에 든 조각 메시까지 함께 저장된다.
    assert_eq!(doc.object(&id).unwrap().generator.sculpts().len(), 2);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.ceramic");
    ceramic_io::save_project(&path, doc.project()).unwrap();
    drop(doc);
    let doc = Document::open(ceramic_io::load_project(&path).unwrap(), path).unwrap();
    assert_eq!(doc.object(&id).unwrap().generator.sculpts().len(), 2);
}
