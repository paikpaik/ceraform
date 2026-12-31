//! 표면 문양: 여러 기물에 새기고, 붙인 것과 조각한 것을 지키고, 저장하고 되돌린다.

use ceramic_application::{
    build_glazed, build_mesh, build_surface, export_mesh, inspect, inspect_object, sculptor,
    AppError, Basis, Document, Edit,
};
use ceramic_domain::{
    BooleanOperation, Clay, Generator, HandleSection, Motif, Part, Pattern, Texture, TextureLay,
    TextureSide, Transform,
};
use ceramic_geometry::{Area, Brush, Ray, SculptTool, TriangleMesh};

const CUP: Generator = Generator::Cylinder {
    diameter_mm: 80.0,
    height_mm: 90.0,
    wall_mm: Some(5.0),
};

fn stamp(raised: bool) -> Texture {
    Texture {
        pattern: Pattern::Stamp {
            motif: Motif::Dot,
            size_mm: 14.0,
            columns: 10,
            rows: 2,
            stagger: true,
            turn_deg: 0.0,
            raised,
        },
        depth_mm: 1.0,
        side: TextureSide::Outside,
        lay: TextureLay::Around,
        low_mm: 8.0,
        high_mm: 8.0,
    }
}

fn comb() -> Texture {
    Texture {
        pattern: Pattern::Comb {
            angle_deg: 0.0,
            spacing_mm: 5.0,
            wave_mm: 0.0,
            wavelength_mm: 40.0,
            loose: 0.0,
        },
        ..stamp(false)
    }
}

fn cloth(side: TextureSide, lay: TextureLay) -> Texture {
    Texture {
        pattern: Pattern::Cloth {
            angle_deg: 0.0,
            spacing_mm: 4.0,
            loose: 0.4,
        },
        depth_mm: 0.5,
        side,
        lay,
        ..stamp(false)
    }
}

fn at(x: f64, y: f64) -> Transform {
    Transform {
        position: [x, y, 0.0],
        ..Transform::IDENTITY
    }
}

fn handle() -> Generator {
    Generator::Sweep {
        path: vec![[0., 25.], [28., 22.], [30., -10.], [0., -25.]],
        width_mm: 16.0,
        thickness_mm: 8.0,
        end: None,
        section: HandleSection::Oval,
        flare_mm: 4.0,
    }
}

fn mug() -> Generator {
    let part = |name: &str, generator, transform| Part {
        name: name.into(),
        transform,
        generator,
    };
    Generator::Boolean {
        operation: BooleanOperation::Union,
        trim_inside: true,
        parts: vec![
            part("컵", CUP, Transform::IDENTITY),
            part("손잡이", handle(), at(38.0, 45.0)),
        ],
    }
}

fn apply(doc: &mut Document, edit: Edit) -> Result<Option<String>, AppError> {
    let revision = doc.view().revision;
    doc.apply(revision, edit)
}

fn add(doc: &mut Document, generator: Generator, transform: Transform) -> String {
    let edit = Edit::AddObject {
        name: "기물".into(),
        transform,
        generator,
    };
    apply(doc, edit).unwrap().unwrap()
}

fn mark(doc: &mut Document, id: &str, textures: Vec<Texture>) -> Result<(), AppError> {
    let mut object = doc.object(id).unwrap().clone();
    object.textures = textures;
    apply(doc, Edit::ReplaceObject { object }).map(|_| ())
}

fn surface(doc: &Document, id: &str) -> TriangleMesh {
    let object = doc.object(id).unwrap();
    build_surface(&object.generator, &object.textures, object.touch.as_ref()).unwrap()
}

/// 처음부터 있던 정점이 가장 많이 옮겨진 거리. 새로 나눈 점은 뒤에 붙으므로 번호가 같다.
fn moved(mesh: &TriangleMesh, plain: &TriangleMesh, among: impl Fn([f64; 3]) -> bool) -> f64 {
    let pairs: Vec<_> = plain
        .positions
        .iter()
        .zip(&mesh.positions)
        .filter(|(p, _)| among(**p))
        .collect();
    assert!(pairs.len() > 20, "견줄 정점이 없다");
    let gap = |p: &[f64; 3], q: &[f64; 3]| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>();
    pairs
        .iter()
        .map(|(p, q)| gap(p, q).sqrt())
        .fold(0.0, f64::max)
}

#[test]
fn marks_change_the_clay_but_not_what_the_pot_holds() {
    let clay = Clay::example();
    let mut doc = Document::new();
    let id = add(&mut doc, CUP, Transform::IDENTITY);
    let plain = inspect(&CUP, &clay).unwrap();
    for (textures, wider) in [(vec![stamp(false)], 0.0), (vec![stamp(true)], 2.0)] {
        mark(&mut doc, &id, textures).unwrap();
        let object = doc.object(&id).unwrap();
        let marked = inspect_object(object, &clay).unwrap();
        assert!((marked.finished.width - plain.finished.width - wider).abs() < 0.1);
        assert_eq!(marked.capacity_ml, plain.capacity_ml);
        let more = marked.finished_volume_cm3 - plain.finished_volume_cm3;
        assert!(more.abs() > 1.0 && (more > 0.0) == (wider > 0.0), "{more}");
        for basis in [Basis::Finished, Basis::Forming] {
            let mesh = export_mesh(object, basis, &clay).unwrap();
            assert_eq!(mesh.validate(), Ok(()));
            assert!(mesh.indices.len() > 10_000, "문양이 빠진 채 나갔다");
        }
    }
}

#[test]
fn handles_stay_smooth() {
    let plain = build_mesh(&mug()).unwrap();
    let marked = build_surface(&mug(), &[comb()], None).unwrap();
    assert_eq!(marked.validate(), Ok(()));
    let handle = |p: [f64; 3]| p[0].hypot(p[2]) > 41.5;
    assert!(moved(&marked, &plain, handle) < 1e-9);
    // 겉은 반지름 40mm에서 1mm까지 눌린다.
    let deepest = marked
        .positions
        .iter()
        .filter(|p| p[0] < 0.0 && (20.0..70.0).contains(&p[1]))
        .map(|p| p[0].hypot(p[2]))
        .filter(|r| *r > 36.0)
        .fold(f64::MAX, f64::min);
    assert!((deepest - 39.0).abs() < 0.1, "{deepest}");
}

#[test]
fn sculpted_mugs_take_marks_everywhere_but_the_handle() {
    let mut doc = Document::new();
    let id = add(&mut doc, mug(), Transform::IDENTITY);
    let edit = Edit::PrepareSculpt {
        id: id.clone(),
        detail_mm: 3.0,
    };
    apply(&mut doc, edit).unwrap();
    let Generator::Sculpted { mesh: before, .. } = doc.object(&id).unwrap().generator.clone()
    else {
        panic!("조각할 준비가 되지 않았다");
    };
    let mut tool = sculptor(&before);
    let brush = Brush {
        tool: SculptTool::Push,
        radius: 15.0,
        depth: 3.0,
        min_wall: 2.0,
        repeat: 1,
        invert: false,
    };
    let ray = |y: f64| Ray {
        origin: [-100.0, y, 0.0],
        direction: [1.0, 0.0, 0.0],
    };
    tool.begin(brush, ray(40.0)).unwrap();
    tool.extend(&[ray(55.0)]);
    let positions = tool.finish().unwrap();
    let revision = doc.view().revision;
    doc.commit_stroke(revision, &id, &before, &positions)
        .unwrap();

    let plain = surface(&doc, &id);
    mark(&mut doc, &id, vec![comb()]).unwrap();
    let marked = surface(&doc, &id);
    assert_eq!(marked.validate(), Ok(()));
    assert!(moved(&marked, &plain, |p| p[0].hypot(p[2]) > 44.0) < 1e-9);
    let pushed = |p: [f64; 3]| p[0] < -20.0 && p[2].abs() < 8.0 && (p[1] - 47.0).abs() < 8.0;
    assert!(moved(&marked, &plain, pushed) > 0.6);
}

#[test]
fn glaze_regions_follow_the_smooth_pot() {
    let share = |textures: &[Texture]| {
        let (mesh, areas) = build_glazed(&CUP, textures, None).unwrap();
        let mut inside = 0.0;
        for (t, area) in mesh.indices.iter().zip(&areas) {
            let [a, b, c] = t.map(|v| mesh.positions[v as usize]);
            let turn = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
            // 위에서 본 넓이는 문양을 새겨도 그대로다.
            if *area == Area::Inside {
                inside += turn / 2.0;
            }
        }
        inside
    };
    let inner = cloth(TextureSide::Inside, TextureLay::Over);
    let (plain, marked) = (share(&[]), share(&[stamp(false), inner]));
    assert!((marked / plain - 1.0).abs() < 1e-3, "{plain} {marked}");
}

#[test]
fn marks_survive_joining_parting_undo_and_saving() {
    let mut doc = Document::new();
    let cup = add(&mut doc, CUP, Transform::IDENTITY);
    let grip = add(&mut doc, handle(), at(38.0, 45.0));
    mark(&mut doc, &cup, vec![stamp(false), comb()]).unwrap();
    let edit = Edit::JoinObjects {
        ids: vec![cup.clone(), grip],
        operation: BooleanOperation::Union,
    };
    let id = apply(&mut doc, edit).unwrap().unwrap();
    assert_eq!(doc.object(&id).unwrap().textures.len(), 2);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("문양.ceramic");
    ceramic_io::save_project(&path, doc.project()).unwrap();
    let opened = Document::open(ceramic_io::load_project(&path).unwrap(), path).unwrap();
    assert_eq!(opened.project(), doc.project());

    mark(&mut doc, &id, Vec::new()).unwrap();
    let revision = doc.view().revision;
    doc.undo(revision).unwrap();
    assert_eq!(doc.object(&id).unwrap().textures.len(), 2);

    apply(&mut doc, Edit::SeparateObject { id }).unwrap();
    let marks: Vec<_> = doc
        .project()
        .objects
        .iter()
        .map(|o| o.textures.len())
        .collect();
    assert_eq!(marks, [2, 0]);
}

#[test]
fn projects_from_before_textures_still_open() {
    let mut doc = Document::new();
    add(&mut doc, CUP, Transform::IDENTITY);
    let mut old = serde_json::to_value(doc.project()).unwrap();
    old["schemaVersion"] = 10.into();
    let object = old["objects"][0].as_object_mut().unwrap();
    assert!(object.remove("textures").is_some());
    let old = serde_json::from_value(old).unwrap();
    let doc = Document::open(old, "a.ceramic".into()).unwrap();
    assert!(doc.project().objects[0].textures.is_empty());
}

#[test]
fn marks_that_cannot_be_made_are_refused_and_change_nothing() {
    let mut doc = Document::new();
    let cup = add(&mut doc, CUP, Transform::IDENTITY);
    let grip = add(&mut doc, handle(), at(90.0, 0.0));
    let revision = doc.view().revision;
    let deep = Texture {
        depth_mm: f64::NAN,
        ..comb()
    };
    let nowhere = Texture {
        low_mm: 200.0,
        ..comb()
    };
    for textures in [vec![deep], vec![nowhere], vec![comb(); 5]] {
        assert!(mark(&mut doc, &cup, textures).is_err());
    }
    assert!(mark(&mut doc, &grip, vec![comb()]).is_err());
    assert_eq!(doc.view().revision, revision);
}
