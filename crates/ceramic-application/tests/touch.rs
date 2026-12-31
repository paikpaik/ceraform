//! 손맛: 크기와 두께를 지키며 휘고, 붙이고 뚫고 얹는 것이 휜 자리에 맞는다.

use ceramic_application::{
    build_glazed, build_mesh, build_surface, check_object, inspect_object, touched_points,
    AppError, Document, Edit,
};
use ceramic_domain::{
    BooleanOperation, Clay, Generator, HandleSection, Pattern, SceneObject, Texture, TextureLay,
    TextureSide, Touch, Transform,
};
use ceramic_geometry::{self_intersects, thinnest, Probe};

const TOUCH: Touch = Touch {
    sway_mm: 3.0,
    rim_mm: 4.0,
    coil: 0.7,
    seed: 5,
};

/// 이름과 형상, 벽 두께
fn pots() -> Vec<(&'static str, Generator, f64)> {
    let read = |json: &str| serde_json::from_str(json).unwrap();
    vec![
        (
            "원통",
            read(r#"{"type":"cylinder","diameterMm":80,"heightMm":90,"wallMm":5}"#),
            5.0,
        ),
        (
            "박스",
            read(r#"{"type":"box","widthMm":120,"depthMm":80,"heightMm":60,"wallMm":5}"#),
            5.0,
        ),
        (
            "볼",
            read(r#"{"type":"bowl","diameterMm":140,"heightMm":60,"footMm":50,"wallMm":5}"#),
            5.0,
        ),
        (
            "코일",
            read(
                r#"{"type":"coil","path":[[40,0],[55,60],[42,120]],"plan":null,"coilMm":8,"baseMm":7,"smoothed":"none"}"#,
            ),
            0.0,
        ),
        (
            "판 기물",
            read(
                r#"{"type":"tray","plan":{"type":"rectangle","widthMm":200,"depthMm":140,"cornerMm":20},"heightMm":35,"leanDeg":10,"wallMm":6,"floorMm":6,"lipMm":2,"filletMm":6,"edgeMm":2,"dividers":{"heightMm":20,"thicknessMm":5,"cornerMm":6,"cuts":[{"cell":0,"angleDeg":90,"atMm":0}]}}"#,
            ),
            0.0,
        ),
        (
            "컵",
            read(
                r#"{"type":"wheel","outer":[[28,0],[38,13.69],[41.01,46.95],[42.017,89.983]],"inner":null,"wallMm":4,"floorMm":5,"cornerMm":10,"foot":{"diameterMm":50,"widthMm":5,"heightMm":5},"lip":{"roundness":1,"tiltDeg":0}}"#,
            ),
            0.0,
        ),
        (
            "접시",
            read(
                r#"{"type":"wheel","outer":[[66,0],[85.14,7.01],[100.56,16.02],[110.994,28.034]],"inner":null,"wallMm":5,"floorMm":6,"cornerMm":15,"foot":null,"lip":{"roundness":1,"tiltDeg":0}}"#,
            ),
            0.0,
        ),
        (
            "병",
            read(
                r#"{"type":"wheel","outer":[[38,0],[60,40],[62,90],[26,150],[30,185]],"inner":null,"wallMm":5,"floorMm":7,"cornerMm":12,"foot":null,"lip":{"roundness":1,"tiltDeg":0}}"#,
            ),
            0.0,
        ),
        (
            "육각",
            read(
                r#"{"type":"tray","plan":{"type":"polygon","sides":6,"diameterMm":100,"cornerMm":0},"heightMm":80,"leanDeg":0,"wallMm":5,"floorMm":6,"lipMm":1.5,"filletMm":3,"edgeMm":1,"dividers":null}"#,
            ),
            0.0,
        ),
    ]
}

fn object(generator: Generator, touch: Option<Touch>) -> SceneObject {
    let mut doc = Document::new();
    let id = add(&mut doc, generator, Transform::IDENTITY);
    let mut object = doc.object(&id).unwrap().clone();
    object.touch = touch;
    object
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

fn fingers() -> Texture {
    Texture {
        pattern: Pattern::Fingers {
            size_mm: 16.0,
            loose: 0.5,
            seed: 1,
        },
        depth_mm: 1.2,
        side: TextureSide::Outside,
        lay: TextureLay::Around,
        low_mm: 5.0,
        high_mm: 5.0,
    }
}

#[test]
fn touched_pots_keep_their_size_and_stay_whole() {
    std::thread::scope(|scope| {
        for (name, generator, wall) in pots() {
            scope.spawn(move || {
                let plain =
                    inspect_object(&object(generator.clone(), None), &Clay::example()).unwrap();
                let touched = object(generator.clone(), Some(TOUCH));
                let now = inspect_object(&touched, &Clay::example())
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
                for (a, b) in [
                    (plain.finished.width, now.finished.width),
                    (plain.finished.height, now.finished.height),
                    (plain.finished.depth, now.finished.depth),
                ] {
                    assert!((a - b).abs() < 0.02, "{name}: {a} → {b}");
                }
                let (full, left) = (plain.capacity_ml.unwrap(), now.capacity_ml.unwrap());
                assert!(left < full && left > 0.7 * full, "{name}: {full} → {left}");
                let (mesh, areas) = build_glazed(&generator, &[], Some(&TOUCH))
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(mesh.indices.len(), areas.len());
                assert!(!self_intersects(&mesh).unwrap(), "{name}");
                if wall > 0.0 {
                    let thin = thinnest(&mesh).unwrap().0;
                    assert!(thin > 0.82 * wall, "{name}: {thin}");
                }
                let marked = build_surface(&generator, &[fingers()], Some(&TOUCH))
                    .unwrap_or_else(|e| panic!("{name} 손자국: {e}"));
                assert!(marked.volume() < mesh.volume(), "{name}");
            });
        }
    });
}

#[test]
fn still_touches_change_nothing_and_solids_are_left_alone() {
    let (_, cup, _) = &pots()[0];
    let still = Touch {
        sway_mm: 0.0,
        rim_mm: 0.0,
        coil: 0.0,
        seed: 9,
    };
    assert_eq!(
        build_surface(cup, &[], Some(&still)).unwrap(),
        build_mesh(cup).unwrap()
    );
    let solid = Generator::Cylinder {
        diameter_mm: 80.0,
        height_mm: 40.0,
        wall_mm: None,
    };
    assert_eq!(
        build_surface(&solid, &[], Some(&TOUCH)).unwrap(),
        build_mesh(&solid).unwrap()
    );
    let slab = Generator::Extrusion {
        outline: vec![[0.0, 0.0], [0.0, 50.0], [50.0, 0.0]],
        thickness_mm: 6.0,
    };
    assert!(build_surface(&slab, &[], Some(&TOUCH)).is_err());
}

/// 손맛을 준 컵이 놓인 문서와 컵의 번호
fn touched_cup() -> (Document, String) {
    let mut doc = Document::new();
    let id = add(&mut doc, pots()[0].1.clone(), Transform::IDENTITY);
    let mut cup = doc.object(&id).unwrap().clone();
    cup.touch = Some(TOUCH);
    apply(&mut doc, Edit::ReplaceObject { object: cup }).unwrap();
    (doc, id)
}

#[test]
fn handles_join_the_bent_wall_and_come_off_in_place() {
    let (mut doc, cup) = touched_cup();
    let handle = Generator::Sweep {
        path: vec![[0.0, 22.0], [28.0, 18.0], [28.0, -18.0], [0.0, -22.0]],
        width_mm: 14.0,
        thickness_mm: 8.0,
        end: None,
        section: HandleSection::Oval,
        flare_mm: 3.0,
    };
    let placed = Transform {
        position: [38.5, 45.0, 0.0],
        ..Transform::IDENTITY
    };
    let handle = add(&mut doc, handle, placed.clone());
    let joined = apply(
        &mut doc,
        Edit::JoinObjects {
            ids: vec![cup, handle],
            operation: BooleanOperation::Union,
        },
    )
    .unwrap()
    .unwrap();
    let whole = doc.object(&joined).unwrap().clone();
    assert_eq!(whole.touch, Some(TOUCH));
    let mesh = build_surface(&whole.generator, &[], whole.touch.as_ref()).unwrap();
    assert_eq!(mesh.shell_volumes().len(), 1);
    // 휜 이음매의 바늘 같은 면을 얇은 벽으로 잘못 읽지 않는다.
    for seed in 0..12 {
        let touch = Touch {
            sway_mm: 40.0,
            rim_mm: 8.0,
            coil: 0.0,
            seed,
        };
        let mesh = build_surface(&whole.generator, &[], Some(&touch)).unwrap();
        let thin = thinnest(&mesh).unwrap().0;
        assert!(thin > 0.75 * 5.0, "{seed}: {thin}");
    }
    apply(&mut doc, Edit::SeparateObject { id: joined }).unwrap();
    let apart = &doc.view().project.objects;
    assert_eq!((apart[0].touch, apart[1].touch), (Some(TOUCH), None));
    for k in 0..3 {
        let miss = apart[1].transform.position[k] - placed.position[k];
        assert!(miss.abs() < 1e-3, "{miss}");
    }
}

#[test]
fn holes_open_where_the_bent_wall_was_pressed() {
    let (mut doc, id) = touched_cup();
    let cup = doc.object(&id).unwrap().clone();
    let mesh = build_surface(&cup.generator, &[], cup.touch.as_ref()).unwrap();
    let (far, normal) = Probe::new(&mesh)
        .first([100.0, 55.0, 0.0], [-1.0, 0.0, 0.0])
        .unwrap();
    let point = [100.0 - far, 55.0, 0.0];
    apply(
        &mut doc,
        Edit::PierceObject {
            id: id.clone(),
            point,
            normal,
            diameter_mm: 8.0,
            repeat: 1,
        },
    )
    .unwrap();
    let cup = doc.object(&id).unwrap();
    let mesh = build_surface(&cup.generator, &[], cup.touch.as_ref()).unwrap();
    let open = |y: f64, z: f64| {
        let hit = Probe::new(&mesh).first([100.0, y, z], [-1.0, 0.0, 0.0]);
        hit.is_none_or(|(d, _)| d > far + 10.0)
    };
    assert!(open(55.0, 0.0) && open(58.0, 0.0) && open(52.0, 0.0) && open(55.0, 3.0));
    assert!(!open(60.0, 0.0) && !open(50.0, 0.0) && !open(55.0, 5.0));
}

#[test]
fn lids_are_measured_on_the_bent_mouth() {
    let (mut doc, cup) = touched_cup();
    let lid = apply(
        &mut doc,
        Edit::FitLid {
            vessel: cup.clone(),
            lid: None,
        },
    )
    .unwrap()
    .unwrap();
    let lid = doc.object(&lid).unwrap();
    // 판은 입구의 가장 높은 곳에 얹히고, 턱은 가장 좁은 곳에도 들어간다.
    assert!((lid.transform.position[1] - 90.0).abs() < 0.3);
    let cup = doc.object(&cup).unwrap();
    let pot = build_surface(&cup.generator, &[], cup.touch.as_ref()).unwrap();
    let mut top = build_mesh(&lid.generator).unwrap();
    for p in &mut top.positions {
        *p = lid.transform.apply(*p);
    }
    let shared =
        ceramic_geometry::boolean(&pot, &top, ceramic_geometry::BooleanOp::Intersection, false)
            .map_or(0.0, |m| m.volume());
    assert!(shared < 1.0, "{shared}");
}

#[test]
fn points_ride_on_the_bent_surface() {
    let (_, cup, _) = &pots()[0];
    let mesh = build_surface(cup, &[], Some(&TOUCH)).unwrap();
    let points = touched_points(cup, &TOUCH, &[[40.0, 70.0, 0.0], [0.0, 0.0, 40.0]]).unwrap();
    let [x, y, z] = points[0];
    let long = x.hypot(z);
    let from = [x / long * 200.0, y, z / long * 200.0];
    let (far, _) = Probe::new(&mesh)
        .first(from, [-x / long, 0.0, -z / long])
        .unwrap();
    assert!((200.0 - far - long).abs() < 0.1, "{far} {long}");
}

#[test]
fn soft_clay_is_checked() {
    for (name, generator, _) in pots() {
        let report = check_object(&object(generator, None), &Clay::example()).unwrap();
        let stand = report.stand.unwrap();
        println!("{name}: {stand:?}");
        assert!(stand.droop.is_none_or(|d| d.load < 1.0), "{name}");
    }
    let flared = r#"{"type":"wheel","outer":[[45,0],[50,30],[130,38]],"inner":null,"wallMm":5,"floorMm":6,"cornerMm":6,"foot":null,"lip":{"roundness":1,"tiltDeg":0}}"#;
    if let Ok(generator) = serde_json::from_str(flared) {
        let report = check_object(&object(generator, None), &Clay::example()).unwrap();
        let droop = report.stand.unwrap().droop.unwrap();
        assert!(droop.load > 1.0 && !droop.inward, "{droop:?}");
    } else {
        panic!("물레 기물을 읽지 못했다");
    }
}
