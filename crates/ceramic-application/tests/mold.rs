use ceramic_application::{export_mold, mold_report, Document, Edit, MoldOutput};
use ceramic_domain::*;

const MOLD: Mold = Mold {
    outside: MoldOutside::Block,
    plaster_mm: 30.0,
    key_mm: 14.0,
    spare_mm: 20.0,
    spare_deg: 10.0,
    base_part: false,
    draft_deg: 3.0,
};

fn wheel(outer: &[[f64; 2]], foot: Option<Foot>) -> Generator {
    Generator::Wheel {
        outer: outer.to_vec(),
        inner: None,
        wall_mm: 4.0,
        floor_mm: 5.0,
        corner_mm: 10.0,
        foot,
        lip: Lip {
            roundness: 1.0,
            tilt_deg: 0.0,
        },
        photo: None,
    }
}

fn cup() -> Generator {
    let foot = Foot {
        diameter_mm: 50.0,
        width_mm: 5.0,
        height_mm: 5.0,
    };
    wheel(
        &[[28.0, 0.0], [38.0, 13.69], [41.01, 46.95], [42.017, 89.983]],
        Some(foot),
    )
}

fn vase() -> Generator {
    wheel(
        &[
            [36.0, 0.0],
            [53.77, 39.74],
            [59.57, 84.44],
            [39.96, 139.07],
            [25.23, 170.86],
            [33.334, 198.675],
        ],
        None,
    )
}

fn plate() -> Generator {
    let foot = Foot {
        diameter_mm: 124.0,
        width_mm: 6.0,
        height_mm: 5.0,
    };
    wheel(
        &[
            [66.0, 0.0],
            [85.14, 7.01],
            [100.56, 16.02],
            [110.994, 28.034],
        ],
        Some(foot),
    )
}

#[test]
fn round_vessels_make_sound_molds() {
    let clay = Clay::example();
    let bowl = Generator::Bowl {
        diameter_mm: 120.0,
        height_mm: 60.0,
        foot_mm: 45.0,
        wall_mm: 6.0,
    };
    let cylinder = Generator::Cylinder {
        diameter_mm: 80.0,
        height_mm: 90.0,
        wall_mm: Some(4.0),
    };
    let coil = |smoothed| Generator::Coil {
        plan: None,
        tip_mm: None,
        rows: Vec::new(),
        path: vec![[38.0, 0.0], [50.0, 35.0], [46.0, 75.0], [32.0, 100.0]],
        coil_mm: 9.0,
        base_mm: 7.0,
        smoothed,
    };
    let cases = [
        (cup(), 3),
        (vase(), 2),
        (plate(), 3),
        (bowl, 2),
        (cylinder, 2),
        (coil(Smoothing::Both), 2),
        (coil(Smoothing::None), 2),
    ];
    for (generator, parts) in cases {
        for outside in [MoldOutside::Block, MoldOutside::Round] {
            let mold = Mold { outside, ..MOLD };
            let report = mold_report(&generator, &mold, &clay, 220.0).unwrap();
            assert!(report.sound && report.form_sound, "{generator:?}");
            assert_eq!(report.forms.len(), if parts == 3 { 5 } else { 3 });
            for form in &report.forms {
                let split = form.size.width.max(form.size.depth) > 220.0;
                assert_eq!(form.prints.len() > 1, split, "{form:?}");
                for print in &form.prints {
                    assert!(print.size.width.max(print.size.depth) <= 220.0 + 1e-6);
                }
            }
            assert_eq!(report.parts.len(), parts, "{generator:?}");
        }
    }
}

#[test]
fn cavity_follows_the_shrinkage_and_ignores_the_rounded_lip() {
    let clay = Clay::example();
    let k = clay.forming_scale();
    let report = mold_report(&cup(), &MOLD, &clay, 220.0).unwrap();
    let section = &report.section;
    assert!((section.trim_mm - section.floor_mm - 90.0 * k).abs() < 0.05);
    // 입구 높이에서는 입술을 둥글리기 전의 겉지름이다.
    let rim = section
        .cavity
        .iter()
        .find(|p| (p[1] - section.trim_mm).abs() < 1e-6)
        .unwrap();
    assert!((rim[0] - 42.017 * k).abs() < 0.05, "{rim:?}");
    assert!((report.wall_mm.unwrap() - 4.0 * k).abs() < 1e-9);
}

#[test]
fn mold_uses_the_body_only_and_survives_edits() {
    let mut document = Document::new();
    let handle = Generator::Sweep {
        path: vec![[0.0, 25.0], [28.0, 20.0], [28.0, -12.0], [0.0, -25.0]],
        width_mm: 14.0,
        thickness_mm: 7.0,
        end: None,
        section: Default::default(),
        flare_mm: 0.0,
    };
    let mut add = |generator: Generator, x: f64, revision: u64| {
        let transform = Transform {
            position: [x, 0.0, 0.0],
            ..Transform::IDENTITY
        };
        let name = "컵".to_string();
        document
            .apply(
                revision,
                Edit::AddObject {
                    name,
                    transform,
                    generator,
                },
            )
            .unwrap()
            .unwrap()
    };
    let (body, handle) = (add(cup(), 0.0, 0), add(handle, 39.0, 1));
    let mut object = document.object(&body).unwrap().clone();
    object.mold = Some(MOLD);
    document.apply(2, Edit::ReplaceObject { object }).unwrap();

    let ids = vec![body, handle];
    let operation = BooleanOperation::Union;
    let mug = document
        .apply(3, Edit::JoinObjects { ids, operation })
        .unwrap()
        .unwrap();
    let object = document.object(&mug).unwrap();
    let clay = Clay::example();
    let mold = object.mold.unwrap();
    assert_eq!(
        mold_report(&object.generator, &mold, &clay, 220.0).unwrap(),
        mold_report(&cup(), &MOLD, &clay, 220.0).unwrap()
    );
    let parts = export_mold(object, &clay, MoldOutput::Plaster).unwrap();
    assert_eq!(
        parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(),
        ["앞쪽", "뒤쪽", "바닥"]
    );
    let forms = export_mold(object, &clay, MoldOutput::Form { bed_mm: 220.0 }).unwrap();
    assert_eq!(
        forms.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(),
        ["앞쪽 판", "뒤쪽 판", "앞뒤 틀", "바닥 판", "바닥 틀"]
    );
    // 출력판(z=0)에 바로 놓인다.
    for (name, mesh) in &forms {
        assert!(mesh.bounds().unwrap().0[2].abs() < 1e-6, "{name}");
    }

    // 작은 프린터에서는 나눠 저장하고, 너무 작으면 이유를 알리되 석고 파트는 막지 않는다.
    let forms = export_mold(object, &clay, MoldOutput::Form { bed_mm: 150.0 }).unwrap();
    assert!(forms.iter().any(|p| p.0 == "앞쪽 판 2"));
    let report = mold_report(&cup(), &MOLD, &clay, 40.0).unwrap();
    assert!(report.sound && !report.form_sound);
    assert!(report.form_problem.unwrap().contains("프린터"));

    document.apply(4, Edit::SeparateObject { id: mug }).unwrap();
    let molds: Vec<_> = document.project().objects.iter().map(|o| o.mold).collect();
    assert_eq!(molds, [Some(MOLD), None]);
}

#[test]
fn refuses_what_a_split_mold_cannot_release() {
    let clay = Clay::example();
    let block = Generator::Box {
        width_mm: 90.0,
        depth_mm: 70.0,
        height_mm: 60.0,
        wall_mm: Some(5.0),
    };
    let reason = mold_report(&block, &MOLD, &clay, 220.0)
        .unwrap_err()
        .to_string();
    assert!(reason.contains("둥근 기물"));
    let thin = Mold {
        plaster_mm: 5.0,
        ..MOLD
    };
    assert!(mold_report(&cup(), &thin, &clay, 220.0).is_err());
}

#[test]
fn projects_from_before_molds_still_open() {
    let mut document = Document::new();
    let edit = Edit::AddObject {
        name: "컵".into(),
        transform: Transform::IDENTITY,
        generator: cup(),
    };
    document.apply(0, edit).unwrap();
    let mut old = serde_json::to_value(document.project()).unwrap();
    old["schemaVersion"] = 7.into();
    old["objects"][0].as_object_mut().unwrap().remove("mold");
    let project = serde_json::from_value(old).unwrap();
    let opened = Document::open(project, "a.ceramic".into()).unwrap();
    assert_eq!(opened.project(), document.project());
}
