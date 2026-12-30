//! 자유형 기물이 다른 기능과 함께 쓰인다.

use ceramic_application::{
    build_glazed, build_mesh, build_surface, inspect, mold_report, Document, Edit,
};
use ceramic_domain::{
    BooleanOperation, Clay, Generator, Mold, Part, Project, Texture, Transform, SCHEMA_VERSION,
};
use ceramic_geometry::{self_intersects, Area};

fn shape(json: &str) -> Generator {
    serde_json::from_str(json).unwrap()
}

/// 한쪽이 부른 조약돌 모양. `wave`는 입구 높이가 오르내리는 폭이다.
fn pebble(wave: f64) -> Generator {
    let rings = [
        (0.0, 36.0),
        (20.0, 56.0),
        (44.0, 62.0),
        (66.0, 56.0),
        (80.0, 48.0),
    ];
    let last = rings.len() - 1;
    let rings = rings
        .iter()
        .enumerate()
        .map(|(i, (y, r))| {
            (0..8)
                .map(|j| {
                    let a = std::f64::consts::TAU * f64::from(j) / 8.0;
                    let r = r * (1.0 + 0.14 * a.cos() + 0.06 * (2.0 * a).sin());
                    let lift = if i == last { wave * a.sin() } else { 0.0 };
                    [r * a.cos(), y + lift, -0.85 * r * a.sin()]
                })
                .collect()
        })
        .collect();
    Generator::Freeform {
        rings,
        wall_mm: 6.0,
        rim_mm: Some(4.0),
        floor_mm: 7.0,
        corner_mm: 8.0,
    }
}

fn on(body: Generator, name: &str, generator: Generator, transform: Transform) -> Generator {
    let part = |name: &str, generator, transform| Part {
        name: name.into(),
        transform,
        generator,
    };
    Generator::Boolean {
        operation: BooleanOperation::Union,
        trim_inside: true,
        parts: vec![
            part("몸통", body, Transform::IDENTITY),
            part(name, generator, transform),
        ],
    }
}

fn handle() -> (Generator, Transform) {
    let at = Transform {
        position: [66.0, 42.0, 0.0],
        ..Transform::IDENTITY
    };
    let handle = r#"{"type":"sweep","path":[[2,18],[28,16],[29,-10],[0,-18]],"widthMm":14,"thicknessMm":7,"flareMm":3}"#;
    (shape(handle), at)
}

#[test]
fn handles_and_feet_join_without_changing_what_it_holds() {
    let clay = Clay::example();
    for wave in [0.0, 6.0] {
        let body = pebble(wave);
        let alone = inspect(&body, &clay).unwrap();
        assert_eq!(alone.spills_at_mm, None);
        let (handle, at) = handle();
        let feet = [
            r#"{"type":"ring","widthMm":7,"notches":null}"#,
            r#"{"type":"legs","count":3,"shape":"round","widthMm":14,"tipMm":10,"thicknessMm":14}"#,
        ]
        .map(|form| {
            shape(&format!(
                r#"{{"type":"feet","form":{form},"heightMm":10,"insetMm":5,"leanDeg":0,"flareMm":2,"turnDeg":0}}"#
            ))
        });
        let mut parts = vec![("손잡이", handle, at)];
        parts.extend(feet.map(|f| ("굽", f, Transform::IDENTITY)));
        for (name, part, at) in parts {
            let made = on(body.clone(), name, part, at);
            let mesh = build_mesh(&made).unwrap_or_else(|e| panic!("{wave} {name}: {e}"));
            assert!(!self_intersects(&mesh).unwrap(), "{wave} {name}");
            let report = inspect(&made, &clay).unwrap();
            let ratio = report.capacity_ml.unwrap() / alone.capacity_ml.unwrap();
            assert!((ratio - 1.0).abs() < 0.01, "{wave} {name}: {ratio}");
            // 일부러 준 입구의 높낮이를 새는 곳으로 알리지 않는다.
            assert_eq!(report.spills_at_mm, None, "{wave} {name}");
        }
    }
}

#[test]
fn lower_rims_hold_less() {
    let clay = Clay::example();
    let held = |wave| inspect(&pebble(wave), &clay).unwrap().capacity_ml.unwrap();
    assert!(held(8.0) < held(0.0) * 0.95);
}

/// 한 점을 끌어내는 동안 담기는 양과 흙이 갑자기 뛰지 않는다. 급히 꺾여 안쪽을 펴기 시작하는 자리도 지난다.
#[test]
fn pulling_a_point_changes_it_steadily() {
    let clay = Clay::example();
    let mut last: Option<(f64, f64)> = None;
    for step in 0..8 {
        let mut body = pebble(0.0);
        let Generator::Freeform { rings, .. } = &mut body else {
            unreachable!()
        };
        let [x, _, z] = &mut rings[3][7];
        *x += 4.0 * f64::from(step);
        *z += 4.0 * f64::from(step);
        let report = inspect(&body, &clay).unwrap();
        let now = (report.capacity_ml.unwrap(), report.finished_volume_cm3);
        if let Some((held, solid)) = last {
            assert!(
                (0.0..3.5).contains(&(now.0 - held)),
                "{step}: {held} → {}",
                now.0
            );
            assert!(
                (0.0..4.0).contains(&(now.1 - solid)),
                "{step}: {solid} → {}",
                now.1
            );
        }
        last = Some(now);
    }
}

#[test]
fn textures_and_glaze_cover_it() {
    let patterns: Vec<Texture> = [
        r#"{"pattern":{"type":"comb","angleDeg":90,"spacingMm":5,"waveMm":0,"wavelengthMm":40,"loose":0},"depthMm":0.8,"side":"outside","lay":"around","lowMm":8,"highMm":8}"#,
        r#"{"pattern":{"type":"cloth","angleDeg":0,"spacingMm":4,"loose":0.3},"depthMm":0.5,"side":"inside","lay":"over","lowMm":0,"highMm":4}"#,
    ]
    .iter()
    .map(|json| serde_json::from_str(json).unwrap())
    .collect();
    let body = pebble(4.0);
    let plain = build_mesh(&body).unwrap();
    for pattern in &patterns {
        let made = build_surface(&body, std::slice::from_ref(pattern)).unwrap();
        assert_eq!(made.validate(), Ok(()));
        assert!(plain.volume() - made.volume() > 300.0);
    }
    let (_, areas) = build_glazed(&body, &[]).unwrap();
    for area in [Area::Outside, Area::Inside, Area::Contact] {
        assert!(areas.contains(&area), "{area:?}");
    }
}

#[test]
fn molds_and_lids_say_why_not() {
    let mold: Mold = serde_json::from_str(
        r#"{"outside":"block","plasterMm":35,"keyMm":12,"spareMm":20,"spareDeg":10,"basePart":true,"draftDeg":0}"#,
    )
    .unwrap();
    let refused = mold_report(&pebble(0.0), &mold, &Clay::example(), 250.0);
    assert!(refused.unwrap_err().to_string().contains("둥근"));
    let mut doc = Document::new();
    let add = Edit::AddObject {
        name: "조약돌".into(),
        transform: Transform::IDENTITY,
        generator: pebble(0.0),
    };
    let vessel = doc.apply(0, add).unwrap().unwrap();
    let refused = doc.apply(1, Edit::FitLid { vessel, lid: None });
    assert!(refused.unwrap_err().to_string().contains("자유형"));
}

#[test]
fn it_is_saved_as_written() {
    let text = r#"{"type":"freeform","rings":[[[40.0,0.0,0.0],[-20.0,0.0,-35.0],[-20.0,0.0,35.0]],[[50.0,60.0,0.0],[-25.0,60.0,-43.0],[-25.0,60.0,43.0]]],"wallMm":6.0,"rimMm":null,"floorMm":7.0,"cornerMm":6.0}"#;
    let made = shape(text);
    assert_eq!(serde_json::to_string(&made).unwrap(), text);
    assert_eq!(shape(&text.replace(r#""rimMm":null,"#, "")), made);
    assert!(build_mesh(&made).is_ok());
    for bad in [
        text.replace("60.0,0.0", "1e9,0.0"),
        text.replace(r#""rimMm":null"#, r#""rimMm":0"#),
    ] {
        assert!(build_mesh(&shape(&bad)).is_err());
    }
    let one_ring = shape(
        r#"{"type":"freeform","rings":[[[40,0,0],[-20,0,-35],[-20,0,35]]],"wallMm":6,"floorMm":7,"cornerMm":6}"#,
    );
    assert!(build_mesh(&one_ring).is_err());
}

#[test]
fn older_files_still_open() {
    let mut old = serde_json::to_value(Document::new().project()).unwrap();
    old["schemaVersion"] = 14.into();
    let project: Project = serde_json::from_value(old).unwrap();
    let opened = Document::open(project, "a.ceramic".into()).unwrap();
    assert_eq!(opened.project().schema_version, SCHEMA_VERSION);
}
