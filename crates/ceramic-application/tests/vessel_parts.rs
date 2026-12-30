//! M1-5 완료 기준: 물대, 구멍, 뚜껑이 있는 주전자를 만들고 다시 열어 같은 모양으로 출력.

use ceramic_application::{
    build_mesh, export_mesh, inspect, AppError, Basis, Document, Edit, Inspection,
};
use ceramic_domain::{BooleanOperation, Clay, Generator, Opening, Smoothing, Transform};
use ceramic_geometry::{boolean, BooleanOp, TriangleMesh};

const POT: Generator = Generator::Cylinder {
    diameter_mm: 110.0,
    height_mm: 90.0,
    wall_mm: Some(5.0),
};
const BOWL: Generator = Generator::Bowl {
    diameter_mm: 120.0,
    height_mm: 65.0,
    foot_mm: 45.0,
    wall_mm: 6.0,
};

fn coil() -> Generator {
    Generator::Coil {
        plan: None,
        tip_mm: None,
        rows: Vec::new(),
        path: vec![[38.0, 0.0], [50.0, 35.0], [46.0, 75.0], [38.0, 95.0]],
        coil_mm: 9.0,
        base_mm: 7.0,
        smoothed: Smoothing::None,
    }
}

fn spout(tip_y: f64, strainer_mm: Option<f64>) -> Generator {
    Generator::Spout {
        path: vec![[0.0, 0.0], [22.0, 10.0], [36.0, tip_y * 0.7], [50.0, tip_y]],
        base_mm: 30.0,
        tip_mm: 14.0,
        wall_mm: 3.0,
        strainer_mm,
    }
}

fn at(position: [f64; 3]) -> Transform {
    Transform {
        position,
        ..Transform::IDENTITY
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

fn join(doc: &mut Document, a: &str, b: &str) -> String {
    let edit = Edit::JoinObjects {
        ids: vec![a.into(), b.into()],
        operation: BooleanOperation::Union,
    };
    apply(doc, edit).unwrap().unwrap()
}

fn sculpt(doc: &mut Document, id: &str) {
    let edit = Edit::PrepareSculpt {
        id: id.into(),
        detail_mm: 3.0,
    };
    apply(doc, edit).unwrap();
}

fn pierce(
    doc: &mut Document,
    id: &str,
    point: [f64; 3],
    normal: [f64; 3],
    diameter_mm: f64,
    repeat: u32,
) -> Result<(), AppError> {
    let edit = Edit::PierceObject {
        id: id.into(),
        point,
        normal,
        diameter_mm,
        repeat,
    };
    apply(doc, edit).map(|_| ())
}

fn report(doc: &Document, id: &str) -> Inspection {
    inspect(&doc.object(id).unwrap().generator, &Clay::example()).unwrap()
}

fn mesh(doc: &Document, id: &str) -> TriangleMesh {
    let object = doc.object(id).unwrap();
    let mut mesh = build_mesh(&object.generator).unwrap();
    for p in &mut mesh.positions {
        *p = object.transform.apply(*p);
    }
    mesh
}

/// 닫힌 표면에 난 손잡이 구멍의 수(genus). 관통 구멍 하나마다 1씩 는다.
fn tunnels(mesh: &TriangleMesh) -> i64 {
    assert_eq!(mesh.validate(), Ok(()));
    assert_eq!(mesh.shells().len(), 1);
    let (v, f) = (mesh.positions.len() as i64, mesh.indices.len() as i64);
    1 - (v - f / 2) / 2
}

#[test]
fn spouts_open_through_the_wall() {
    for (body, wall) in [(POT, 52.5), (coil(), 48.0), (BOWL, 52.0)] {
        for sculpted in [false, true] {
            for strainer in [None, Some(4.0)] {
                let mut doc = Document::new();
                let pot = add(&mut doc, "몸통", at([0.0; 3]), body.clone());
                if sculpted {
                    sculpt(&mut doc, &pot);
                }
                let before = report(&doc, &pot);
                let part = add(
                    &mut doc,
                    "물대",
                    at([wall, 40.0, 0.0]),
                    spout(65.0, strainer),
                );
                let id = join(&mut doc, &pot, &part);
                let holes = tunnels(&mesh(&doc, &id));
                match strainer {
                    None => assert_eq!(holes, 1),
                    // 구멍마다 물길이 하나씩 생긴다.
                    Some(_) => assert!(holes >= 7, "{holes}"),
                }
                // 끝이 입구보다 높은 물대는 용량을 줄이지 않는다.
                let after = report(&doc, &id);
                let ratio = after.capacity_ml.unwrap() / before.capacity_ml.unwrap();
                assert!(ratio > 0.99 && ratio < 1.12, "{wall} {sculpted} {ratio}");
                assert_eq!(after.spills_at_mm, None);
            }
        }
    }
}

#[test]
fn low_spouts_report_where_water_spills() {
    let mut doc = Document::new();
    let pot = add(&mut doc, "몸통", at([0.0; 3]), POT);
    let part = add(&mut doc, "물대", at([52.5, 30.0, 0.0]), spout(35.0, None));
    let id = join(&mut doc, &pot, &part);
    let spill = report(&doc, &id).spills_at_mm.unwrap();
    assert!(spill > 55.0 && spill < 67.0, "{spill}");
}

#[test]
fn holes_go_through_one_wall_only() {
    for (body, r, y) in [(POT, 55.0, 60.0), (coil(), 54.0, 38.0), (BOWL, 58.0, 45.0)] {
        for sculpted in [false, true] {
            let mut doc = Document::new();
            let id = add(&mut doc, "몸통", at([7.0, 0.0, 3.0]), body.clone());
            if sculpted {
                sculpt(&mut doc, &id);
            }
            let clay = report(&doc, &id).clay_volume_cm3;
            pierce(&mut doc, &id, [r, y, 0.0], [1.0, 0.0, 0.0], 8.0, 1).unwrap();
            assert_eq!(tunnels(&mesh(&doc, &id)), 1);
            pierce(&mut doc, &id, [0.0, y, r], [0.0, 0.0, 1.0], 5.0, 5).unwrap();
            assert_eq!(tunnels(&mesh(&doc, &id)), 6);
            // 안쪽 바닥을 눌러도 뚫린다.
            pierce(&mut doc, &id, [0.0, 6.0, 0.0], [0.0, 1.0, 0.0], 10.0, 1).unwrap();
            assert_eq!(tunnels(&mesh(&doc, &id)), 7);
            let after = report(&doc, &id);
            assert_eq!(after.capacity_ml, None);
            assert!((after.clay_volume_cm3 - clay).abs() < 1e-6 * clay);
        }
    }
}

#[test]
fn unusable_holes_are_refused() {
    let mut doc = Document::new();
    let id = add(&mut doc, "몸통", at([0.0; 3]), POT);
    let before = doc.view().revision;
    let side = [55.0, 60.0, 0.0];
    let out = [1.0, 0.0, 0.0];
    assert!(pierce(&mut doc, &id, side, out, 0.0, 1).is_err());
    assert!(pierce(&mut doc, &id, side, [0.0; 3], 5.0, 1).is_err());
    assert!(pierce(&mut doc, &id, side, [f64::NAN, 0.0, 0.0], 5.0, 1).is_err());
    assert!(pierce(&mut doc, &id, side, out, 5.0, 0).is_err());
    assert!(pierce(&mut doc, &id, side, out, 5.0, 37).is_err());
    assert!(pierce(&mut doc, &id, [300.0, 0.0, 0.0], out, 5.0, 1).is_err());
    assert_eq!(doc.view().revision, before);
}

#[test]
fn lids_fit_without_touching_the_vessel() {
    let boxy = Generator::Box {
        width_mm: 110.0,
        depth_mm: 80.0,
        height_mm: 60.0,
        wall_mm: Some(5.0),
    };
    for (body, sculpted) in [
        (POT, false),
        (POT, true),
        (coil(), false),
        (coil(), true),
        (BOWL, false),
        (boxy.clone(), false),
        (boxy, true),
    ] {
        let mut doc = Document::new();
        let id = add(&mut doc, "몸통", at([12.0, 5.0, -8.0]), body.clone());
        if sculpted {
            sculpt(&mut doc, &id);
        }
        let edit = Edit::FitLid {
            vessel: id.clone(),
            lid: None,
        };
        let lid = apply(&mut doc, edit).unwrap().unwrap();
        let (a, b) = (mesh(&doc, &id), mesh(&doc, &lid));
        let both = boolean(&a, &b, BooleanOp::Union, false).unwrap();
        let shared = a.volume() + b.volume() - both.volume();
        assert!(shared < 1e-6 * a.volume(), "{body:?} {sculpted}: {shared}");
        let is_square = matches!(body, Generator::Box { .. });
        let Generator::Lid {
            opening,
            overhang_mm,
            ..
        } = &doc.object(&lid).unwrap().generator
        else {
            panic!("뚜껑이어야 한다");
        };
        assert_eq!(matches!(opening, Opening::Rectangle { .. }), is_square);
        assert!(*overhang_mm >= 4.5, "{overhang_mm}");
        if let (Generator::Bowl { diameter_mm, .. }, Opening::Round { diameter_mm: open }) =
            (&body, opening)
        {
            // 둥근 입술을 바깥 가장자리까지 덮는다.
            assert!((open + 2.0 * overhang_mm - diameter_mm).abs() < 2.0);
        }
        // 입구 가장 높은 곳에 얹힌다.
        let top = a.bounds().unwrap().1[1];
        let seat = doc.object(&lid).unwrap().transform.position[1];
        assert!((seat - top).abs() < 0.3, "{seat} {top}");
    }
}

#[test]
fn lids_follow_a_changed_vessel_and_keep_their_own_choices() {
    let mut doc = Document::new();
    let pot = add(&mut doc, "몸통", at([0.0; 3]), POT);
    let edit = Edit::FitLid {
        vessel: pot.clone(),
        lid: None,
    };
    let lid = apply(&mut doc, edit).unwrap().unwrap();
    let mut object = doc.object(&lid).unwrap().clone();
    if let Generator::Lid { clearance_mm, .. } = &mut object.generator {
        *clearance_mm = 1.7;
    }
    apply(&mut doc, Edit::ReplaceObject { object }).unwrap();
    let mut object = doc.object(&pot).unwrap().clone();
    if let Generator::Cylinder { diameter_mm, .. } = &mut object.generator {
        *diameter_mm = 140.0;
    }
    apply(&mut doc, Edit::ReplaceObject { object }).unwrap();
    let edit = Edit::FitLid {
        vessel: pot.clone(),
        lid: Some(lid.clone()),
    };
    apply(&mut doc, edit).unwrap();
    let Generator::Lid {
        opening: Opening::Round { diameter_mm },
        clearance_mm,
        ..
    } = doc.object(&lid).unwrap().generator
    else {
        panic!("둥근 뚜껑이어야 한다");
    };
    assert!((diameter_mm - 130.0).abs() < 0.3 && clearance_mm == 1.7);

    // 김구멍을 낸 뚜껑도 다시 맞춘다.
    pierce(&mut doc, &lid, [30.0, 4.0, 0.0], [0.0, 1.0, 0.0], 4.0, 1).unwrap();
    let edit = Edit::FitLid {
        vessel: pot.clone(),
        lid: Some(lid.clone()),
    };
    apply(&mut doc, edit).unwrap();
    assert_eq!(tunnels(&mesh(&doc, &lid)), 1);

    let solid = Generator::Cylinder {
        diameter_mm: 50.0,
        height_mm: 20.0,
        wall_mm: None,
    };
    let solid = add(&mut doc, "덩어리", at([200.0, 0.0, 0.0]), solid);
    for (vessel, lid) in [(solid, None), (lid, Some(pot))] {
        assert!(apply(&mut doc, Edit::FitLid { vessel, lid }).is_err());
    }
}

#[test]
fn teapot_survives_saving_and_exports_one_solid() {
    let mut doc = Document::new();
    let pot = add(&mut doc, "주전자", at([0.0; 3]), BOWL);
    sculpt(&mut doc, &pot);
    let part = add(
        &mut doc,
        "물대",
        at([52.0, 32.0, 0.0]),
        spout(45.0, Some(4.0)),
    );
    let handle = Generator::Sweep {
        path: vec![[0.0, 16.0], [26.0, 14.0], [26.0, -12.0], [-6.0, -16.0]],
        width_mm: 14.0,
        thickness_mm: 7.0,
        end: None,
        section: Default::default(),
        flare_mm: 0.0,
    };
    let back = Transform {
        position: [-55.0, 38.0, 0.0],
        rotation_quaternion: [0.0, 1.0, 0.0, 0.0],
    };
    let grip = add(&mut doc, "손잡이", back, handle);
    let edit = Edit::FitLid {
        vessel: pot.clone(),
        lid: None,
    };
    let lid = apply(&mut doc, edit).unwrap().unwrap();
    pierce(&mut doc, &lid, [12.0, 4.0, 0.0], [0.0, 1.0, 0.0], 4.0, 1).unwrap();
    let id = join(&mut doc, &pot, &part);
    let id = join(&mut doc, &id, &grip);
    assert!(tunnels(&mesh(&doc, &id)) >= 8);
    assert_eq!(tunnels(&mesh(&doc, &lid)), 1);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("주전자.ceramic");
    ceramic_io::save_project(&path, doc.project()).unwrap();
    let reopened = Document::open(ceramic_io::load_project(&path).unwrap(), path).unwrap();
    assert_eq!(reopened.project(), doc.project());
    let export = |doc: &Document| {
        export_mesh(doc.object(&id).unwrap(), Basis::Forming, &Clay::example()).unwrap()
    };
    assert_eq!(export(&doc), export(&reopened));
}

/// 시간은 `cargo test --release -- --ignored --nocapture`로 잰다.
#[test]
#[ignore]
fn editing_time() {
    for sculpted in [false, true] {
        let mut doc = Document::new();
        let pot = add(&mut doc, "몸통", at([0.0; 3]), POT);
        if sculpted {
            sculpt(&mut doc, &pot);
        }
        let clock = std::time::Instant::now();
        apply(
            &mut doc,
            Edit::FitLid {
                vessel: pot.clone(),
                lid: None,
            },
        )
        .unwrap();
        println!("조각 {sculpted}: 뚜껑 {:?}", clock.elapsed());
        let part = add(
            &mut doc,
            "물대",
            at([52.5, 40.0, 0.0]),
            spout(65.0, Some(3.0)),
        );
        let clock = std::time::Instant::now();
        let id = join(&mut doc, &pot, &part);
        println!("  거름망 물대 {:?}", clock.elapsed());
        let clock = std::time::Instant::now();
        pierce(&mut doc, &id, [-55.0, 60.0, 0.0], [-1.0, 0.0, 0.0], 5.0, 1).unwrap();
        println!("  구멍 {:?}", clock.elapsed());
    }
}
