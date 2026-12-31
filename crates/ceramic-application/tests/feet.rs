//! 굽과 다리를 여러 기물에 붙이고, 떼고, 고친다.

use ceramic_application::{
    build_glazed, build_mesh, inspect, unfold, Basis, Document, Edit, SeamChoice,
};
use ceramic_domain::{
    BooleanOperation, Clay, FeetForm, Generator, LegShape, Notches, Part, SceneObject, Transform,
};
use ceramic_geometry::{self_intersects, Area};

fn shape(json: &str) -> Generator {
    serde_json::from_str(json).unwrap()
}

fn bodies() -> Vec<(&'static str, Generator)> {
    vec![
        (
            "원통",
            shape(r#"{"type":"cylinder","diameterMm":90,"heightMm":70,"wallMm":5}"#),
        ),
        (
            "상자",
            shape(r#"{"type":"box","widthMm":120,"depthMm":80,"heightMm":50,"wallMm":5}"#),
        ),
        (
            "판",
            shape(
                r#"{"type":"extrusion","outline":[[-70,-50],[70,-50],[70,50],[-70,50]],"thicknessMm":7}"#,
            ),
        ),
        (
            "볼",
            shape(r#"{"type":"bowl","diameterMm":130,"heightMm":60,"footMm":0,"wallMm":5}"#),
        ),
        (
            "코일",
            shape(
                r#"{"type":"coil","path":[[40,0],[55,45],[40,90]],"coilMm":9,"baseMm":8,"smoothed":false}"#,
            ),
        ),
        (
            "물레",
            shape(
                r#"{"type":"wheel","outer":[[35,0],[50,20],[55,60]],"inner":null,"wallMm":4,"floorMm":6,"cornerMm":8,"foot":null,"lip":{"roundness":1,"tiltDeg":0}}"#,
            ),
        ),
        (
            "육각",
            shape(
                r#"{"type":"tray","plan":{"type":"polygon","sides":6,"diameterMm":130,"cornerMm":5},"heightMm":40,"leanDeg":15,"wallMm":6,"floorMm":7,"lipMm":1.5,"filletMm":3,"edgeMm":2,"dividers":null}"#,
            ),
        ),
        (
            "네모",
            shape(
                r#"{"type":"tray","plan":{"type":"rectangle","widthMm":180,"depthMm":120,"cornerMm":20},"heightMm":30,"leanDeg":8,"wallMm":6,"floorMm":7,"lipMm":1.5,"filletMm":3,"edgeMm":0,"dividers":{"heightMm":25,"thicknessMm":5,"cornerMm":4,"cuts":[{"cell":0,"angleDeg":90,"atMm":10}]}}"#,
            ),
        ),
        (
            "오므린",
            shape(
                r#"{"type":"tray","plan":{"type":"ellipse","widthMm":100,"depthMm":70},"heightMm":60,"leanDeg":-10,"wallMm":6,"floorMm":7,"lipMm":1.5,"filletMm":3,"edgeMm":3,"dividers":null}"#,
            ),
        ),
    ]
}

fn ring(notches: Option<Notches>) -> FeetForm {
    FeetForm::Ring {
        width_mm: 7.0,
        notches,
    }
}

fn legs(shape: LegShape, count: u32) -> FeetForm {
    FeetForm::Legs {
        shape,
        count,
        width_mm: 14.0,
        tip_mm: 10.0,
        thickness_mm: 7.0,
    }
}

const CUT: Notches = Notches {
    count: 4,
    width_mm: 14.0,
    height_mm: 6.0,
};

fn feet(form: FeetForm) -> Generator {
    Generator::Feet {
        plan: None,
        form,
        height_mm: 12.0,
        inset_mm: 5.0,
        lean_deg: 0.0,
        flare_mm: 3.0,
        turn_deg: 0.0,
    }
}

fn part(name: &str, generator: Generator) -> Part {
    Part {
        name: name.into(),
        transform: Transform::IDENTITY,
        generator,
    }
}

fn on(body: Generator, feet: Generator) -> Generator {
    Generator::Boolean {
        operation: BooleanOperation::Union,
        trim_inside: true,
        parts: vec![part("몸통", body), part("굽", feet)],
    }
}

fn edit(doc: &mut Document, edit: Edit) -> Option<String> {
    doc.apply(doc.view().revision, edit).unwrap()
}

fn add(doc: &mut Document, generator: Generator) -> String {
    let edit_ = Edit::AddObject {
        name: "기물".into(),
        transform: Transform::IDENTITY,
        generator,
    };
    edit(doc, edit_).unwrap()
}

/// 놓인 자리에서 잰 가장 낮은 곳
fn lowest(object: &SceneObject) -> f64 {
    build_mesh(&object.generator)
        .unwrap()
        .positions
        .iter()
        .map(|p| object.transform.apply(*p)[1])
        .fold(f64::MAX, f64::min)
}

#[test]
fn every_foot_joins_every_vessel() {
    for (name, body) in bodies() {
        let plain = build_mesh(&body).unwrap();
        for form in [
            ring(None),
            ring(Some(CUT)),
            legs(LegShape::Round, 3),
            legs(LegShape::Round, 4),
            legs(LegShape::Slab, 4),
            legs(LegShape::Ball, 3),
        ] {
            let case = format!("{name} {form:?}");
            let mesh =
                build_mesh(&on(body.clone(), feet(form))).unwrap_or_else(|e| panic!("{case}: {e}"));
            assert!(!self_intersects(&mesh).unwrap(), "{case}");
            let (lo, hi) = mesh.bounds().unwrap();
            let top = plain.bounds().unwrap().1[1];
            assert!((lo[1] + 12.0).abs() < 1e-6, "{case}: {lo:?}");
            assert!((hi[1] - top).abs() < 1e-6, "{case}: {hi:?}");
            assert!(mesh.volume() > plain.volume() + 500.0, "{case}");
        }
    }
}

#[test]
fn feet_lift_the_vessel_and_follow_its_size() {
    let mut doc = Document::new();
    let id = add(&mut doc, bodies()[0].1.clone());
    let attach = Edit::AddPart {
        id: id.clone(),
        part: part("굽", feet(ring(None))),
    };
    edit(&mut doc, attach.clone());
    let object = doc.object(&id).unwrap().clone();
    assert!(lowest(&object).abs() < 1e-6);
    // 하나만 붙일 수 있다.
    assert!(doc.apply(doc.view().revision, attach).is_err());

    let mut wider = object.clone();
    if let Generator::Boolean { parts, .. } = &mut wider.generator {
        parts[0].generator =
            shape(r#"{"type":"cylinder","diameterMm":140,"heightMm":70,"wallMm":5}"#);
    }
    let span = |o: &SceneObject| {
        let mesh = build_mesh(&o.generator).unwrap();
        let touching = mesh.positions.iter().filter(|p| p[1] < -11.9);
        touching.map(|p| p[0]).fold(0.0, f64::max)
    };
    assert!((span(&wider) - span(&object) - 25.0).abs() < 0.1);
}

#[test]
fn separated_feet_keep_their_place_and_join_again() {
    let mut doc = Document::new();
    let id = add(&mut doc, bodies()[6].1.clone());
    let attach = Edit::AddPart {
        id: id.clone(),
        part: part("굽", feet(ring(Some(CUT)))),
    };
    edit(&mut doc, attach);
    let whole = doc.object(&id).unwrap().clone();

    edit(&mut doc, Edit::SeparateObject { id });
    let apart = doc.project().objects.clone();
    assert_eq!(apart.len(), 2);
    assert!(lowest(&apart[1]).abs() < 1e-6);
    assert!((lowest(&apart[0]) - 12.0).abs() < 1e-6);
    let pieces = unfold(
        &apart[1].generator,
        Basis::Finished,
        &Clay::example(),
        SeamChoice::Butt,
    )
    .unwrap();
    // 모서리가 둥근 띠는 한 장을 휘어 두른다.
    assert_eq!(pieces.iter().map(|p| p.count).sum::<u32>(), 1);
    assert!(pieces[0].note.as_ref().unwrap().contains("4곳"));

    // 굽을 먼저 골라도 기물에 굽이 붙는다.
    let ids = vec![apart[1].id.clone(), apart[0].id.clone()];
    let operation = BooleanOperation::Union;
    let id = edit(&mut doc, Edit::JoinObjects { ids, operation }).unwrap();
    let again = doc.object(&id).unwrap();
    assert_eq!(again.generator, whole.generator);
    assert!(lowest(again).abs() < 1e-6);
}

#[test]
fn a_vessel_set_apart_moves_onto_the_feet() {
    let mut doc = Document::new();
    let id = add(&mut doc, bodies()[0].1.clone());
    let attach = Edit::AddPart {
        id: id.clone(),
        part: part("다리", feet(legs(LegShape::Round, 3))),
    };
    edit(&mut doc, attach);
    edit(&mut doc, Edit::SeparateObject { id });
    let mut vessel = doc.project().objects[0].clone();
    let feet = doc.project().objects[1].id.clone();
    vessel.transform.position[1] = 0.0;
    let ids = vec![vessel.id.clone(), feet];
    edit(&mut doc, Edit::ReplaceObject { object: vessel });
    let operation = BooleanOperation::Union;
    let id = edit(&mut doc, Edit::JoinObjects { ids, operation }).unwrap();
    assert!(lowest(doc.object(&id).unwrap()).abs() < 1e-6);
}

#[test]
fn stability_depends_on_how_wide_the_feet_stand() {
    let tips = |body: &Generator, inset: f64, form| {
        let mut feet = feet(form);
        if let Generator::Feet { inset_mm, .. } = &mut feet {
            *inset_mm = inset;
        }
        inspect(&on(body.clone(), feet), &Clay::example())
            .unwrap()
            .tips_at_deg
            .unwrap()
    };
    let body = &bodies()[0].1;
    assert_eq!(inspect(body, &Clay::example()).unwrap().tips_at_deg, None);
    let three = legs(LegShape::Round, 3);
    let [wide, narrow] = [2.0, 20.0].map(|inset| tips(body, inset, three));
    assert!(wide > narrow + 5.0, "{wide} {narrow}");
    // 다리 셋보다 띠가 덜 넘어진다.
    assert!(tips(body, 2.0, ring(None)) > wide);
}

#[test]
fn glaze_leaves_the_ground_side_apart() {
    let side_of = |form, pick: &dyn Fn([f64; 3], [f64; 3]) -> bool| {
        let (mesh, areas) =
            build_glazed(&on(bodies()[0].1.clone(), feet(form)), &[], None).unwrap();
        let mut found = Vec::new();
        for (t, area) in mesh.indices.iter().zip(areas) {
            let [a, b, c] = t.map(|v| mesh.positions[v as usize]);
            let at = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            let [u, v] = [b, c].map(|p| [0, 1, 2].map(|k| p[k] - a[k]));
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            if pick(at, n) && !found.contains(&area) {
                found.push(area);
            }
        }
        found
    };
    let bottom =
        |at: [f64; 3], n: [f64; 3]| at[1].abs() < 0.01 && at[0].hypot(at[2]) < 25.0 && n[1] < 0.0;
    let outward = |at: [f64; 3], n: [f64; 3]| at[0] * n[0] + at[2] * n[2];
    let wall = |at: [f64; 3], n: [f64; 3]| {
        (-9.0..-5.0).contains(&at[1]) && n[1].abs() < 0.01 * n[0].hypot(n[2])
    };
    for form in [ring(None), ring(Some(CUT)), legs(LegShape::Round, 3)] {
        assert_eq!(side_of(form, &bottom), [Area::Under], "{form:?}");
    }
    let within = |at, n| wall(at, n) && outward(at, n) < 0.0;
    let without = |at, n| wall(at, n) && outward(at, n) > 0.0;
    assert_eq!(side_of(ring(None), &within), [Area::Under]);
    assert_eq!(side_of(ring(None), &without), [Area::Outside]);
    let ground = |at: [f64; 3], n: [f64; 3]| at[1] < -11.99 && n[1] < 0.0;
    assert_eq!(side_of(ring(None), &ground), [Area::Contact]);
}

#[test]
fn places_without_a_floor_explain_themselves() {
    let carved = shape(
        r#"{"type":"wheel","outer":[[35,0],[50,20],[55,60]],"inner":null,"wallMm":4,"floorMm":6,"cornerMm":8,"foot":{"diameterMm":60,"widthMm":5,"heightMm":5},"lip":{"roundness":1,"tiltDeg":0}}"#,
    );
    let handle = shape(
        r#"{"type":"sweep","path":[[1,25],[28,21],[29,-10],[-1,-25]],"widthMm":14,"thicknessMm":7}"#,
    );
    let error = |body| {
        build_mesh(&on(body, feet(ring(None))))
            .unwrap_err()
            .to_string()
    };
    assert!(error(carved).contains("깎은"));
    assert!(error(handle).contains("바닥이 있는"));
    assert!(build_mesh(&feet(ring(None))).is_err());
}
