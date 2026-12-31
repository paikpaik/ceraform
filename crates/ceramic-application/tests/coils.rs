//! 바닥 모양과 줄마다 굵기를 바꾼 코일 기물이 다른 기능과 함께 쓰인다.

use ceramic_application::{
    build_glazed, build_mesh, build_surface, coil_view, inspect, mold_report, Document, Edit,
};
use ceramic_domain::{
    BooleanOperation, Clay, Generator, Mold, Part, Smoothing, Texture, Transform,
};
use ceramic_geometry::{self_intersects, Area};

fn shape(json: &str) -> Generator {
    serde_json::from_str(json).unwrap()
}

/// `plan`은 바닥 둘레, `more`는 굵기를 정하는 값
fn coil(plan: &str, more: &str) -> Generator {
    shape(&format!(
        r#"{{"type":"coil","plan":{plan},"path":[[60,0],[68,30],[62,70]],"coilMm":10,"baseMm":8,"smoothed":false{more}}}"#
    ))
}

const PLANS: [&str; 4] = [
    r#"{"type":"ellipse","widthMm":120,"depthMm":80}"#,
    r#"{"type":"rectangle","widthMm":120,"depthMm":90,"cornerMm":20}"#,
    r#"{"type":"polygon","sides":3,"diameterMm":100,"cornerMm":25}"#,
    r#"{"type":"drawn","outline":[[-60,-40],[60,-40],[60,40],[0,25],[-60,45]],"cornerMm":15}"#,
];
const SIZES: [&str; 3] = [
    "",
    r#","tipMm":6"#,
    r#","tipMm":8,"rows":[{"row":1,"coilMm":13},{"row":5,"coilMm":13}]"#,
];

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

#[test]
fn handles_and_feet_join_every_outline() {
    let handle = shape(
        r#"{"type":"sweep","path":[[2,20],[26,17],[27,-8],[-3,-20]],"widthMm":14,"thicknessMm":7,"flareMm":3}"#,
    );
    let feet = shape(
        r#"{"type":"feet","form":{"type":"ring","widthMm":7,"notches":null},"heightMm":10,"insetMm":4,"leanDeg":0,"flareMm":2,"turnDeg":0}"#,
    );
    for plan in &PLANS[..3] {
        for size in SIZES {
            let body = coil(plan, size);
            let far = build_mesh(&body).unwrap().bounds().unwrap().1[0];
            let at = Transform {
                position: [far - 9.0, 38.0, 0.0],
                ..Transform::IDENTITY
            };
            for (name, part, at) in [("손잡이", &handle, at), ("굽", &feet, Transform::IDENTITY)]
            {
                let mesh = build_mesh(&on(body.clone(), name, part.clone(), at))
                    .unwrap_or_else(|e| panic!("{plan} {size} {name}: {e}"));
                assert!(!self_intersects(&mesh).unwrap(), "{plan} {size} {name}");
            }
        }
    }
}

#[test]
fn capacity_and_rows_follow_the_outline() {
    let clay = Clay::example();
    let k = clay.forming_scale();
    let round = inspect(&coil("null", ""), &clay).unwrap();
    let ellipse = inspect(&coil(PLANS[0], ""), &clay).unwrap();
    let ratio = ellipse.capacity_ml.unwrap() / round.capacity_ml.unwrap();
    assert!((0.6..0.75).contains(&ratio), "{ratio}");
    let coils = ellipse.coils.unwrap();
    // 라마누잔의 타원 둘레
    let (a, b) = (60.0_f64, 40.0_f64);
    let around = std::f64::consts::PI * (3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt());
    assert!((coils.lengths_mm[0] / (around * k) - 1.0).abs() < 1e-3);

    let accents = coil(PLANS[0], SIZES[2]);
    let sizes = inspect(&accents, &clay)
        .unwrap()
        .coils
        .unwrap()
        .diameters_mm;
    assert!((sizes[0] - 13.0 * k).abs() < 1e-9 && (sizes[4] - 13.0 * k).abs() < 1e-9);
    assert!((sizes[sizes.len() - 1] - 8.0 * k).abs() < 1e-9);
    let rows = coil_view(&accents).unwrap();
    assert_eq!(rows.len(), sizes.len());
    // 첫 줄의 중심은 중심선의 첫 점이다.
    assert!((rows[0].center[0] - 60.0).abs() < 1e-9 && rows[0].center[1].abs() < 1e-9);
}

#[test]
fn textures_and_glaze_cover_an_outlined_coil() {
    let patterns: Vec<Texture> = [
        r#"{"pattern":{"type":"comb","angleDeg":90,"spacingMm":5,"waveMm":0,"wavelengthMm":40,"loose":0},"depthMm":0.8,"side":"outside","lay":"around","lowMm":8,"highMm":8}"#,
        r#"{"pattern":{"type":"cloth","angleDeg":0,"spacingMm":4,"loose":0.3},"depthMm":0.5,"side":"inside","lay":"over","lowMm":0,"highMm":4}"#,
    ]
    .iter()
    .map(|json| serde_json::from_str(json).unwrap())
    .collect();
    for plan in &PLANS[..2] {
        let body = coil(plan, SIZES[1]);
        let plain = build_mesh(&body).unwrap();
        for pattern in &patterns {
            let made = build_surface(&body, std::slice::from_ref(pattern), None).unwrap();
            assert_eq!(made.validate(), Ok(()));
            assert!(plain.volume() - made.volume() > 300.0);
        }
        let (_, areas) = build_glazed(&body, &[], None).unwrap();
        for area in [Area::Outside, Area::Inside, Area::Contact] {
            assert!(areas.contains(&area), "{plan} {area:?}");
        }
    }
}

#[test]
fn only_round_coils_take_molds_and_lids() {
    let mold: Mold = serde_json::from_str(
        r#"{"outside":"block","plasterMm":35,"keyMm":12,"spareMm":20,"spareDeg":10,"basePart":true,"draftDeg":0}"#,
    )
    .unwrap();
    let smooth = |plan| {
        let mut body = coil(plan, "");
        if let Generator::Coil { smoothed, .. } = &mut body {
            *smoothed = Smoothing::Both;
        }
        body
    };
    assert!(mold_report(&smooth("null"), &mold, &Clay::example(), 250.0).is_ok());
    let refused = mold_report(&smooth(PLANS[0]), &mold, &Clay::example(), 250.0);
    assert!(refused.unwrap_err().to_string().contains("둥근"));

    let lid = |plan| {
        let mut doc = Document::new();
        let add = Edit::AddObject {
            name: "코일".into(),
            transform: Transform::IDENTITY,
            generator: coil(plan, ""),
        };
        let vessel = doc.apply(0, add).unwrap().unwrap();
        doc.apply(1, Edit::FitLid { vessel, lid: None }).map(|_| ())
    };
    assert!(lid("null").is_ok());
    for plan in PLANS {
        assert!(lid(plan).is_err());
    }
}

#[test]
fn each_side_is_smoothed_alone() {
    let clay = Clay::example();
    let finished = |plan: &str, value: &str| {
        let text = serde_json::to_string(&coil(plan, SIZES[1])).unwrap();
        shape(&text.replace(r#""smoothed":"none""#, &format!(r#""smoothed":{value}"#)))
    };
    for plan in ["null", PLANS[0], PLANS[3]] {
        let measure = |value| inspect(&finished(plan, value), &clay).unwrap();
        let [bare, outside, inside, both] =
            [r#""none""#, r#""outside""#, r#""inside""#, r#""both""#].map(measure);
        // 겉은 바깥 크기만, 안은 담기는 양만 바꾼다.
        assert_eq!(outside.capacity_ml, bare.capacity_ml);
        assert_eq!(inside.capacity_ml, both.capacity_ml);
        assert!(inside.capacity_ml > bare.capacity_ml);
        assert_eq!(inside.finished.width, bare.finished.width);
        assert_eq!(outside.finished.width, both.finished.width);
        assert!(outside.finished.width < bare.finished.width);
        // 준비할 점토는 다듬기 전의 양이다.
        assert_eq!(inside.clay_mass_g, bare.clay_mass_g);
    }
    assert_eq!(finished("null", "true"), finished("null", r#""both""#));
    assert_eq!(finished("null", "false"), finished("null", r#""none""#));
    let bad = serde_json::from_str::<Generator>(
        r#"{"type":"coil","path":[[38,0],[46,60]],"coilMm":9,"baseMm":7,"smoothed":"top"}"#,
    );
    assert!(bad.unwrap_err().to_string().contains("inside"));
}

#[test]
fn older_coils_read_as_round_and_even() {
    let old = r#"{"type":"coil","path":[[38,0],[46,60]],"coilMm":9,"baseMm":7,"smoothed":false}"#;
    let Generator::Coil {
        plan, tip_mm, rows, ..
    } = shape(old)
    else {
        panic!("코일이다");
    };
    assert!(plan.is_none() && tip_mm.is_none() && rows.is_empty());
    for bad in [
        r#","rows":[{"row":0,"coilMm":9}]"#,
        r#","rows":[{"row":2,"coilMm":9},{"row":2,"coilMm":8}]"#,
        r#","tipMm":0"#,
    ] {
        assert!(build_mesh(&coil("null", bad)).is_err(), "{bad}");
    }
}
