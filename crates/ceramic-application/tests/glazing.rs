//! 시유 범위는 합치고 구멍 낸 기물에서도 맞고, 편집과 저장을 거쳐도 남아야 한다.

use ceramic_application::{build_glazed, Document, Edit};
use ceramic_domain::{
    Coat, CoatArea, Firing, Generator, Glaze, Layer, Look, Makeup, SceneObject, Transform,
};
use ceramic_geometry::Area;

fn cup() -> Generator {
    serde_json::from_str(
        r#"{"type":"wheel","outer":[[28,0],[38,13.7],[41,47],[42,90]],"inner":null,"wallMm":4,
        "floorMm":5,"cornerMm":10,"foot":{"diameterMm":50,"widthMm":5,"heightMm":5},
        "lip":{"roundness":1,"tiltDeg":0}}"#,
    )
    .unwrap()
}

fn handle() -> Generator {
    serde_json::from_str(
        r#"{"type":"sweep","path":[[1,25],[28,21],[29,-10],[-1,-25]],"widthMm":14,"thicknessMm":7}"#,
    )
    .unwrap()
}

fn edit(doc: &mut Document, edit: Edit) -> Option<String> {
    doc.apply(doc.view().revision, edit).unwrap()
}

fn add(doc: &mut Document, name: &str, x: f64, y: f64, generator: Generator) -> String {
    let transform = Transform {
        position: [x, y, 0.0],
        ..Transform::IDENTITY
    };
    edit(
        doc,
        Edit::AddObject {
            name: name.into(),
            transform,
            generator,
        },
    )
    .unwrap()
}

fn kiln(peak_c: f64) -> Firing {
    Firing {
        name: "내 가마".into(),
        peak_c,
        ..Firing::example()
    }
}

fn celadon() -> Coat {
    Coat {
        glaze: Glaze {
            name: "청자".into(),
            makeup: Makeup::Plain(Look {
                color: "#8fb5a3".into(),
                gloss: 0.9,
                opacity: 0.2,
                breaking: 0.3,
                speckle: 0.0,
                crackle: 0.5,
            }),
        },
        area: CoatArea::All,
        from_mm: 3.0,
        to_mm: None,
        drip_mm: 0.0,
        underside: false,
        level_inside: false,
        layer: Layer::default(),
    }
}

#[test]
fn sides_stay_right_after_joining_and_piercing() {
    let mut doc = Document::new();
    let pot = add(&mut doc, "컵", 0.0, 0.0, cup());
    let grip = add(&mut doc, "손잡이", 39.0, 45.0, handle());
    let joined = Edit::JoinObjects {
        ids: vec![pot, grip],
        operation: ceramic_domain::BooleanOperation::Union,
    };
    let id = edit(&mut doc, joined).unwrap();
    // 벽을 넓게 뚫어도 안팎이 뒤섞이지 않는다.
    let pierce = Edit::PierceObject {
        id: id.clone(),
        point: [0.0, 60.0, 41.0],
        normal: [0.0, 0.0, 1.0],
        diameter_mm: 16.0,
        repeat: 5,
    };
    edit(&mut doc, pierce);
    let (mesh, areas) = build_glazed(&doc.object(&id).unwrap().generator, &[], None).unwrap();
    assert_eq!(areas.len(), mesh.indices.len());
    let mut seen = [0; 4];
    for (t, &area) in mesh.indices.iter().zip(&areas) {
        let [a, b, c] = t.map(|v| mesh.positions[v as usize]);
        let center = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
        let radius = center[0].hypot(center[2]);
        seen[area as usize] += 1;
        // 입술과 바닥, 구멍 언저리는 빼고 벽만 본다.
        if (20.0..45.0).contains(&center[1]) {
            let expected = if radius < 38.5 {
                Area::Inside
            } else {
                Area::Outside
            };
            assert_eq!(area, expected, "{center:?}");
        }
        if area == Area::Under {
            assert!(center[1] < 5.1 && radius < 25.1, "{center:?}");
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}

#[test]
fn coats_follow_edits_and_files() {
    let mut doc = Document::new();
    let pot = add(&mut doc, "컵", 0.0, 0.0, cup());
    let grip = add(&mut doc, "손잡이", 39.0, 45.0, handle());
    let glazed = SceneObject {
        coats: vec![celadon()],
        firing: Some(kiln(1230.0)),
        ..doc.object(&pot).unwrap().clone()
    };
    edit(&mut doc, Edit::ReplaceObject { object: glazed });
    let joined = Edit::JoinObjects {
        ids: vec![pot, grip],
        operation: ceramic_domain::BooleanOperation::Union,
    };
    let id = edit(&mut doc, joined).unwrap();
    assert_eq!(doc.object(&id).unwrap().coats, [celadon()]);
    assert_eq!(doc.object(&id).unwrap().firing, Some(kiln(1230.0)));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.ceramic");
    ceramic_io::save_project(&path, doc.project()).unwrap();
    assert_eq!(&ceramic_io::load_project(&path).unwrap(), doc.project());

    // 유약과 소성이 없던 버전 5 파일
    let mut old: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    old["schemaVersion"] = 5.into();
    old.as_object_mut().unwrap().remove("firing");
    for key in ["firedColor", "expansion"] {
        old["clay"].as_object_mut().unwrap().remove(key);
    }
    for key in ["coats", "firing"] {
        old["objects"][0].as_object_mut().unwrap().remove(key);
    }
    std::fs::write(&path, old.to_string()).unwrap();
    let opened = Document::open(ceramic_io::load_project(&path).unwrap(), path).unwrap();
    assert!(opened.project().objects[0].coats.is_empty());
    assert_eq!(opened.project().clay.fired_color, "#c79a78");
    assert_eq!(opened.project().firing, Firing::example());

    edit(&mut doc, Edit::SeparateObject { id });
    assert!(doc.project().objects.iter().all(|o| o.coats == [celadon()]));
}

#[test]
fn firing_is_an_undoable_edit() {
    let mut doc = Document::new();
    let firing = kiln(1210.0);
    edit(
        &mut doc,
        Edit::SetFiring {
            firing: firing.clone(),
        },
    );
    assert_eq!(doc.project().firing, firing);
    let too_hot = Edit::SetFiring {
        firing: kiln(1400.0),
    };
    assert!(doc.apply(doc.view().revision, too_hot).is_err());
    doc.undo(doc.view().revision).unwrap();
    assert_eq!(doc.project().firing, Firing::example());
}
