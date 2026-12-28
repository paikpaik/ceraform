//! M1-1 완료 기준: 원통 컵과 손잡이 배치 → 저장 → 재개 → 파트별 STL 출력.

use ceramic_application::{export_mesh, inspect, AppError, Basis, Document, Edit};
use ceramic_domain::{Clay, Generator, Transform};
use std::path::PathBuf;

fn at(position: [f64; 3]) -> Transform {
    Transform {
        position,
        rotation_quaternion: [0.0, 0.0, 0.0, 1.0],
    }
}

fn cup() -> Edit {
    Edit::AddObject {
        name: "원통".into(),
        transform: at([0.0; 3]),
        generator: Generator::Cylinder {
            diameter_mm: 80.0,
            height_mm: 90.0,
            wall_mm: Some(4.0),
        },
    }
}

fn handle() -> Edit {
    Edit::AddObject {
        name: "손잡이".into(),
        transform: at([38.0, 45.0, 0.0]),
        generator: Generator::Sweep {
            path: vec![[0.0, 25.0], [28.0, 22.0], [30.0, -10.0], [0.0, -25.0]],
            width_mm: 16.0,
            thickness_mm: 8.0,
        },
    }
}

fn apply(doc: &mut Document, edit: Edit) -> Result<Option<String>, AppError> {
    let revision = doc.view().revision;
    doc.apply(revision, edit)
}

#[test]
fn save_reopen_and_export_parts() {
    let mut doc = Document::new();
    apply(&mut doc, cup()).unwrap();
    apply(&mut doc, handle()).unwrap();
    assert!(doc.is_dirty());

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("머그컵.ceramic");
    let snapshot = doc.project().clone();
    ceramic_io::save_project(&path, &snapshot).unwrap();
    doc.mark_saved(snapshot, path.clone());
    assert!(!doc.is_dirty());

    let reopened = Document::open(ceramic_io::load_project(&path).unwrap(), path).unwrap();
    assert_eq!(reopened.project(), doc.project());

    for object in &reopened.project().objects {
        for basis in [Basis::Finished, Basis::Forming] {
            let mesh = export_mesh(object, basis, &reopened.project().clay).unwrap();
            let original = export_mesh(object, basis, &doc.project().clay).unwrap();
            assert_eq!(mesh, original);
            let file = dir.path().join("part.stl");
            ceramic_io::save_stl(&file, &mesh, "mm").unwrap();
            let expected = 84 + 50 * mesh.indices.len() as u64;
            assert_eq!(std::fs::metadata(&file).unwrap().len(), expected);
        }
    }
}

#[test]
fn undo_and_redo_restore_exact_state() {
    let mut doc = Document::new();
    let empty = doc.project().clone();
    let id = apply(&mut doc, cup()).unwrap().unwrap();
    let with_cup = doc.project().clone();
    apply(&mut doc, Edit::DeleteObject { id }).unwrap();

    let undo = |doc: &mut Document| {
        let revision = doc.view().revision;
        doc.undo(revision).unwrap();
    };
    undo(&mut doc);
    assert_eq!(doc.project(), &with_cup);
    undo(&mut doc);
    assert_eq!(doc.project(), &empty);
    assert!(!doc.is_dirty() && !doc.view().can_undo);

    let revision = doc.view().revision;
    doc.redo(revision).unwrap();
    assert_eq!(doc.project(), &with_cup);
    // 새 편집을 하면 다시 실행할 내용은 사라진다.
    apply(&mut doc, handle()).unwrap();
    assert!(!doc.view().can_redo);
}

#[test]
fn rejected_edits_leave_document_unchanged() {
    let mut doc = Document::new();
    let id = apply(&mut doc, cup()).unwrap().unwrap();
    let before = doc.view();
    let mut thick = doc.object(&id).unwrap().clone();
    thick.generator = Generator::Cylinder {
        diameter_mm: 80.0,
        height_mm: 90.0,
        wall_mm: Some(40.0),
    };
    assert!(apply(&mut doc, Edit::ReplaceObject { object: thick }).is_err());
    assert_eq!(
        doc.apply(before.revision - 1, handle()),
        Err(AppError::RevisionConflict)
    );
    assert_eq!(doc.project(), &before.project);
    assert_eq!(doc.view().revision, before.revision);
}

#[test]
fn duplicates_get_numbered_names() {
    let mut doc = Document::new();
    let id = apply(&mut doc, cup()).unwrap().unwrap();
    let copy = apply(&mut doc, Edit::DuplicateObject { id })
        .unwrap()
        .unwrap();
    apply(&mut doc, Edit::DuplicateObject { id: copy }).unwrap();
    let names: Vec<_> = doc.project().objects.iter().map(|o| &o.name).collect();
    assert_eq!(names, ["원통", "원통 2", "원통 3"]);
}

#[test]
fn shrinkage_is_applied_exactly_once() {
    let mut doc = Document::new();
    let id = apply(&mut doc, cup()).unwrap().unwrap();
    let clay = Clay {
        drying_rate: 0.0,
        firing_rate: 0.12,
        ..Clay::example()
    };
    apply(&mut doc, Edit::SetClay { clay: clay.clone() }).unwrap();
    let object = doc.object(&id).unwrap();

    let report = inspect(&object.generator, &clay).unwrap();
    assert!((report.finished.height - 90.0).abs() < 1e-9);
    assert!((report.forming.height - 90.0 / 0.88).abs() < 1e-9);
    let ratio = report.forming_volume_cm3 / report.finished_volume_cm3;
    assert!((ratio - 0.88_f64.powi(-3)).abs() < 1e-9);
    // 안지름 72mm, 안쪽 높이 86mm
    assert!((report.capacity_ml.unwrap() - 350.15).abs() < 0.01);

    // 몇 번을 출력해도 원본과 배율은 그대로다. 출력은 Z축이 위.
    for _ in 0..2 {
        let (lo, hi) = export_mesh(object, Basis::Forming, &clay)
            .unwrap()
            .bounds()
            .unwrap();
        assert!((hi[2] - lo[2] - 90.0 / 0.88).abs() < 1e-9);
    }
}

#[test]
fn opening_checks_file_contents() {
    let mut doc = Document::new();
    apply(&mut doc, cup()).unwrap();
    let mut project = doc.project().clone();
    project.objects.push(project.objects[0].clone());
    assert!(Document::open(project, PathBuf::from("x")).is_err());

    let mut project = doc.project().clone();
    project.objects[0].transform.rotation_quaternion = [0.0; 4];
    assert!(Document::open(project, PathBuf::from("x")).is_err());
}
