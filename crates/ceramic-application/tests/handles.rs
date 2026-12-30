//! 손잡이의 단면, 굵기, 붙는 자리를 여러 기물에서 확인한다.

use ceramic_application::{build_mesh, Document, Edit};
use ceramic_domain::{
    BooleanOperation, Generator, HandleEnd, HandleSection, Part, Plan, Smoothing, Transform,
};

fn at(x: f64, y: f64) -> Transform {
    Transform {
        position: [x, y, 0.0],
        ..Transform::IDENTITY
    }
}

fn handle(section: HandleSection, flare_mm: f64) -> Generator {
    Generator::Sweep {
        path: vec![[0., 25.], [28., 22.], [30., -10.], [0., -25.]],
        width_mm: 16.0,
        thickness_mm: 8.0,
        end: Some(HandleEnd {
            width_mm: 12.0,
            thickness_mm: 6.0,
        }),
        section,
        flare_mm,
    }
}

fn joined(body: Generator, handle: Generator, x: f64) -> Generator {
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
            part("손잡이", handle, at(x, 45.0)),
        ],
    }
}

#[test]
fn every_section_joins_every_vessel() {
    let bodies = [
        Generator::Cylinder {
            diameter_mm: 80.0,
            height_mm: 90.0,
            wall_mm: Some(4.0),
        },
        Generator::Box {
            width_mm: 80.0,
            depth_mm: 80.0,
            height_mm: 90.0,
            wall_mm: Some(4.0),
        },
        // 벽이 안으로 기운 기물
        Generator::Tray {
            plan: Plan::Polygon {
                sides: 6,
                diameter_mm: 80.0,
                corner_mm: 5.0,
            },
            height_mm: 90.0,
            lean_deg: 6.0,
            wall_mm: 5.0,
            floor_mm: 6.0,
            lip_mm: 1.5,
            fillet_mm: 3.0,
            edge_mm: 1.0,
            dividers: None,
        },
        // 줄마다 벽이 울퉁불퉁한 코일
        Generator::Coil {
            plan: None,
            tip_mm: None,
            rows: Vec::new(),
            path: vec![[36.0, 0.0], [38.0, 45.0], [36.0, 90.0]],
            coil_mm: 8.0,
            base_mm: 6.0,
            smoothed: Smoothing::None,
        },
        // 허리가 들어간 기물
        Generator::Coil {
            plan: None,
            tip_mm: None,
            rows: Vec::new(),
            path: vec![[46.0, 0.0], [36.0, 45.0], [46.0, 90.0]],
            coil_mm: 8.0,
            base_mm: 6.0,
            smoothed: Smoothing::Both,
        },
    ];
    let sections = [
        HandleSection::Oval,
        HandleSection::Strap,
        HandleSection::Groove,
        HandleSection::Half,
    ];
    for body in bodies {
        let bare = build_mesh(&body).unwrap().volume();
        for section in sections {
            let volume = |flare| {
                let joined = joined(body.clone(), handle(section, flare), 36.0);
                let mesh = build_mesh(&joined)
                    .unwrap_or_else(|e| panic!("{body:?} {section:?} {flare}: {e}"));
                assert_eq!(mesh.validate(), Ok(()));
                // 붙은 자리 속에 빈 공간이 남으면 구울 때 터진다.
                assert_eq!(
                    mesh.shell_volumes().len(),
                    1,
                    "{body:?} {section:?} {flare}"
                );
                mesh.volume()
            };
            let (plain, flared) = (volume(0.0), volume(4.0));
            assert!(plain > bare + 3000.0, "{body:?} {section:?}");
            let more = flared - plain;
            assert!(more > 50.0 && more < 2000.0, "{body:?} {section:?} {more}");
        }
    }
}

#[test]
fn projects_from_before_handle_sections_still_open() {
    let mut doc = Document::new();
    let plain = Generator::Sweep {
        path: vec![[0., 25.], [28., 0.], [0., -25.]],
        width_mm: 16.0,
        thickness_mm: 8.0,
        end: None,
        section: HandleSection::Oval,
        flare_mm: 0.0,
    };
    let edit = Edit::AddObject {
        name: "손잡이".into(),
        transform: Transform::IDENTITY,
        generator: plain.clone(),
    };
    doc.apply(0, edit).unwrap();
    let mut old = serde_json::to_value(doc.project()).unwrap();
    old["schemaVersion"] = 9.into();
    let generator = old["objects"][0]["generator"].as_object_mut().unwrap();
    for key in ["end", "section", "flareMm"] {
        assert!(generator.remove(key).is_some(), "{key}");
    }
    let old = serde_json::from_value(old).unwrap();
    let doc = Document::open(old, "a.ceramic".into()).unwrap();
    assert_eq!(doc.project().objects[0].generator, plain);
}

#[test]
fn bad_sizes_are_refused() {
    let doc = |generator| {
        Document::new().apply(
            0,
            Edit::AddObject {
                name: "손잡이".into(),
                transform: Transform::IDENTITY,
                generator,
            },
        )
    };
    for flare in [-1.0, f64::NAN, 1e9] {
        assert!(doc(handle(HandleSection::Oval, flare)).is_err());
    }
    let mut thin = handle(HandleSection::Oval, 4.0);
    if let Generator::Sweep { end, .. } = &mut thin {
        end.as_mut().unwrap().thickness_mm = 0.0;
    }
    assert!(doc(thin).is_err());
}
