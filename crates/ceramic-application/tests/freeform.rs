//! 자유형 기물이 다른 기능과 함께 쓰인다.

use ceramic_application::{
    build_glazed, build_mesh, build_surface, inspect, into_freeform, mold_report, Document, Edit,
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
        edges: vec![],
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
        let made = build_surface(&body, std::slice::from_ref(pattern), None).unwrap();
        assert_eq!(made.validate(), Ok(()));
        assert!(plain.volume() - made.volume() > 300.0);
    }
    let (_, areas) = build_glazed(&body, &[], None).unwrap();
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
    old["schemaVersion"] = 15.into();
    let project: Project = serde_json::from_value(old).unwrap();
    let opened = Document::open(project, "a.ceramic".into()).unwrap();
    assert_eq!(opened.project().schema_version, SCHEMA_VERSION);
}

/// 이어 만들 수 있는 기물
const SOURCES: [(&str, &str); 14] = [
    (
        "컵",
        r#"{"type":"wheel","outer":[[28,0],[38,13.69],[41.01,46.95],[42.017,89.983]],"inner":null,"wallMm":4,"floorMm":5,"cornerMm":10,"foot":{"diameterMm":50,"widthMm":5,"heightMm":5},"lip":{"roundness":1,"tiltDeg":0}}"#,
    ),
    (
        "그릇",
        r#"{"type":"wheel","outer":[[31,0],[51.9,16.91],[68.56,41.78],[75.315,69.632]],"inner":null,"wallMm":4.5,"floorMm":6,"cornerMm":20,"foot":null,"lip":{"roundness":1,"tiltDeg":0}}"#,
    ),
    (
        "접시",
        r#"{"type":"wheel","outer":[[66,0],[85.14,7.01],[100.56,16.02],[110.994,28.034]],"inner":null,"wallMm":5,"floorMm":6,"cornerMm":15,"foot":null,"lip":{"roundness":1,"tiltDeg":0}}"#,
    ),
    (
        "병",
        r#"{"type":"wheel","outer":[[38,0],[60,40],[62,90],[26,150],[30,185]],"inner":null,"wallMm":5,"floorMm":7,"cornerMm":12,"foot":null,"lip":{"roundness":1,"tiltDeg":0}}"#,
    ),
    (
        "코일",
        r#"{"type":"coil","plan":null,"path":[[45,0],[62,45],[50,100]],"coilMm":10,"baseMm":9,"smoothed":"none"}"#,
    ),
    (
        "타원 코일",
        r#"{"type":"coil","plan":{"type":"ellipse","widthMm":120,"depthMm":80},"path":[[60,0],[72,45],[62,90]],"coilMm":10,"tipMm":7,"baseMm":9,"smoothed":"none"}"#,
    ),
    (
        "네모 코일",
        r#"{"type":"coil","plan":{"type":"rectangle","widthMm":120,"depthMm":90,"cornerMm":20},"path":[[60,0],[66,45],[60,80]],"coilMm":10,"baseMm":9,"smoothed":"both"}"#,
    ),
    (
        "핀치볼",
        r#"{"type":"bowl","diameterMm":120,"heightMm":60,"footMm":0,"wallMm":6}"#,
    ),
    (
        "원통",
        r#"{"type":"cylinder","diameterMm":80,"heightMm":100,"wallMm":5}"#,
    ),
    (
        "상자",
        r#"{"type":"box","widthMm":100,"depthMm":70,"heightMm":60,"wallMm":6}"#,
    ),
    (
        "팔각 접시",
        r#"{"type":"tray","plan":{"type":"polygon","sides":8,"diameterMm":180,"cornerMm":0},"heightMm":35,"leanDeg":20,"wallMm":6,"floorMm":6,"lipMm":2,"filletMm":4,"edgeMm":1,"dividers":null}"#,
    ),
    (
        "육각",
        r#"{"type":"tray","plan":{"type":"polygon","sides":6,"diameterMm":100,"cornerMm":0},"heightMm":80,"leanDeg":0,"wallMm":5,"floorMm":6,"lipMm":1.5,"filletMm":3,"edgeMm":1,"dividers":null}"#,
    ),
    (
        "둥근 네모",
        r#"{"type":"tray","plan":{"type":"rectangle","widthMm":200,"depthMm":140,"cornerMm":25},"heightMm":40,"leanDeg":8,"wallMm":6,"floorMm":7,"lipMm":3,"filletMm":6,"edgeMm":2,"dividers":null}"#,
    ),
    (
        "그린 바닥",
        r#"{"type":"tray","plan":{"type":"drawn","outline":[[-80,-50],[80,-50],[80,10],[20,60],[-80,60]],"cornerMm":12},"heightMm":45,"leanDeg":5,"wallMm":6,"floorMm":7,"lipMm":3,"filletMm":6,"edgeMm":2,"dividers":null}"#,
    ),
];

#[test]
fn other_vessels_carry_on_as_points() {
    let clay = Clay::example();
    std::thread::scope(|scope| {
        for (name, text) in SOURCES {
            let clay = &clay;
            scope.spawn(move || {
                // 코일은 자국을 다듬은 모양을 이어받는다.
                let before = shape(&text.replace(r#""smoothed":"none""#, r#""smoothed":"both""#));
                let after = into_freeform(&shape(text)).unwrap_or_else(|e| panic!("{name}: {e}"));
                let Generator::Freeform { rings, edges, wall_mm, rim_mm, floor_mm, .. } = &after else {
                    panic!("{name}")
                };
                let [was, now] = [&before, &after].map(|g| inspect(g, clay).unwrap());
                let share = now.capacity_ml.unwrap() / was.capacity_ml.unwrap();
                let line = format!(
                    "{name}: 고리 {} 점 {} 날 {} 벽 {wall_mm}/{rim_mm:?} 바닥 {floor_mm} 용량 {:.1}→{:.1} ({share:.3})",
                    rings.len(), rings[0].len(), edges.len(), was.capacity_ml.unwrap(), now.capacity_ml.unwrap(),
                );
                println!("{line}");
                let [a, b] = [&before, &after].map(|g| build_mesh(g).unwrap().bounds().unwrap());
                for k in 0..3 {
                    assert!(((a.1[k] - a.0[k]) - (b.1[k] - b.0[k])).abs() < 0.15, "{line} {a:?} {b:?}");
                }
                assert!((share - 1.0).abs() < 0.03, "{line}");
            });
        }
    });
}

#[test]
fn only_plain_vessels_carry_on() {
    let solid = shape(r#"{"type":"cylinder","diameterMm":80,"heightMm":100,"wallMm":null}"#);
    assert!(into_freeform(&solid).is_err());
    assert!(into_freeform(&pebble(0.0)).is_err());
    let divided = SOURCES[12].1.replace(
        r#""dividers":null"#,
        r#""dividers":{"heightMm":25,"thicknessMm":5,"cornerMm":5,"cuts":[{"cell":0,"angleDeg":0,"atMm":0}]}"#,
    );
    let refused = into_freeform(&shape(&divided)).unwrap_err().to_string();
    assert!(refused.contains("칸막이"), "{refused}");
}
