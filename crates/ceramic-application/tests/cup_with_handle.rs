//! M1-1 완료 기준: 원통 컵과 손잡이 배치 → 저장 → 재개 → 파트별 STL 출력.

use ceramic_application::{
    export_mesh, inspect, unfold, AppError, Basis, Document, Edit, Place, SeamChoice,
};
use ceramic_domain::{Clay, Generator, Smoothing, Transform};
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
            end: None,
            section: Default::default(),
            flare_mm: 0.0,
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
fn several_objects_move_together_as_one_edit() {
    let mut doc = Document::new();
    let first = apply(&mut doc, cup()).unwrap().unwrap();
    let second = apply(&mut doc, handle()).unwrap().unwrap();
    let before = doc.view();
    let to = |id: &String, x: f64| Place {
        id: id.clone(),
        transform: at([x, 5.0, 7.0]),
    };
    let move_to = |x| Edit::PlaceObjects {
        places: vec![to(&first, 30.0), to(&second, x)],
    };

    // 하나라도 작업 범위를 벗어나면 다른 것도 옮기지 않는다.
    assert!(apply(&mut doc, move_to(1e6)).is_err());
    assert_eq!(doc.project(), &before.project);

    apply(&mut doc, move_to(68.0)).unwrap();
    assert_eq!(doc.object(&first).unwrap().transform, at([30.0, 5.0, 7.0]));
    assert_eq!(doc.object(&second).unwrap().transform, at([68.0, 5.0, 7.0]));
    let revision = doc.view().revision;
    doc.undo(revision).unwrap();
    assert_eq!(doc.project(), &before.project);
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

#[test]
fn templates_are_scaled_to_forming_size_once() {
    let mut doc = Document::new();
    let id = apply(&mut doc, cup()).unwrap().unwrap();
    let clay = Clay {
        drying_rate: 0.0,
        firing_rate: 0.12,
        ..Clay::example()
    };
    let generator = &doc.object(&id).unwrap().generator;
    let size = |basis, seam| {
        unfold(generator, basis, &clay, seam).unwrap()[0]
            .outline
            .bounds()
            .1
    };
    let (finished, forming) = (
        size(Basis::Finished, SeamChoice::Butt),
        size(Basis::Forming, SeamChoice::Butt),
    );
    assert!((finished[0] - 238.761).abs() < 1e-3);
    assert!((forming[0] - 238.761 / 0.88).abs() < 1e-3);
    assert!((forming[1] - 86.0 / 0.88).abs() < 1e-9);
    // 겹침 폭은 판에서 재는 값 그대로, 사선 여유는 성형 두께만큼 더한다.
    let overlap = size(Basis::Forming, SeamChoice::Overlap { width_mm: 10.0 });
    assert!((overlap[0] - forming[0] - 10.0).abs() < 1e-9);
    let miter = size(Basis::Forming, SeamChoice::Miter);
    assert!((miter[0] - forming[0] - 4.0 / 0.88).abs() < 1e-9);
    for width_mm in [f64::NAN, 0.0, 101.0] {
        let seam = SeamChoice::Overlap { width_mm };
        assert!(unfold(generator, Basis::Forming, &clay, seam).is_err());
    }
    // 둘레보다 넓게 겹칠 수는 없다.
    let thin = Generator::Cylinder {
        diameter_mm: 20.0,
        height_mm: 50.0,
        wall_mm: Some(3.0),
    };
    let seam = SeamChoice::Overlap { width_mm: 90.0 };
    assert!(unfold(&thin, Basis::Forming, &clay, seam).is_err());
    // 겹침을 쓰지 않는 상자는 원통에서 고른 값에 영향을 받지 않는다.
    let tray = Generator::Box {
        width_mm: 90.0,
        depth_mm: 70.0,
        height_mm: 60.0,
        wall_mm: Some(5.0),
    };
    let seam = SeamChoice::Overlap { width_mm: 500.0 };
    let pieces = unfold(&tray, Basis::Finished, &clay, seam).unwrap();
    assert_eq!(pieces[2].outline.bounds().1, [60.0, 55.0]);
}

#[test]
fn coil_vessel_reports_coils_in_forming_size() {
    let generator = Generator::Coil {
        plan: None,
        tip_mm: None,
        rows: Vec::new(),
        path: vec![[40.0, 0.0], [40.0, 80.0]],
        coil_mm: 10.0,
        base_mm: 8.0,
        smoothed: Smoothing::None,
    };
    let clay = Clay::example();
    let report = inspect(&generator, &clay).unwrap();
    let coils = report.coils.unwrap();
    let k = clay.forming_scale();
    assert_eq!(coils.lengths_mm.len(), 11);
    assert!((coils.diameters_mm[0] - 10.0 * k).abs() < 1e-9);
    assert!((coils.lengths_mm[0] - std::f64::consts::TAU * 40.0 * k).abs() < 1e-6);
    assert!(report.capacity_ml.unwrap() > 300.0);
    // 준비할 점토는 눌러 붙인 뒤의 부피보다 많다.
    assert!(report.clay_volume_cm3 > report.forming_volume_cm3 * 1.02);
    // 휘어진 형상은 펼치지 않고 이유를 알려 준다.
    assert!(unfold(&generator, Basis::Forming, &clay, SeamChoice::Miter).is_err());
}
