//! 물레 기물: 만들기, 치수 맞추기, 손잡이 합치기, 저장, 출력.

use ceramic_application::*;
use ceramic_domain::*;
use ceramic_geometry::{Drawing, Mark};

fn wheel(outer: &[[f64; 2]], foot: Option<f64>) -> Generator {
    Generator::Wheel {
        outer: outer.to_vec(),
        inner: None,
        wall_mm: 4.0,
        floor_mm: 5.0,
        corner_mm: 8.0,
        foot: foot.map(|diameter_mm| Foot {
            diameter_mm,
            width_mm: 5.0,
            height_mm: 6.0,
        }),
        lip: Lip {
            roundness: 1.0,
            tilt_deg: 0.0,
        },
        photo: None,
    }
}

fn cup() -> Generator {
    wheel(
        &[[30.0, 0.0], [38.0, 12.0], [41.0, 45.0], [42.0, 92.0]],
        Some(50.0),
    )
}

fn vase() -> Generator {
    wheel(
        &[
            [38.0, 0.0],
            [58.0, 45.0],
            [62.0, 90.0],
            [34.0, 150.0],
            [24.0, 175.0],
            [32.0, 200.0],
        ],
        None,
    )
}

fn with_inner(generator: &Generator) -> Generator {
    let points = wheel_section(generator).unwrap().inner;
    let mut next = generator.clone();
    if let Generator::Wheel { inner, .. } = &mut next {
        *inner = Some(points);
    }
    next
}

#[test]
fn measured_sizes_can_be_set_exactly() {
    use WheelMeasure::*;
    for base in [cup(), vase(), with_inner(&cup()), with_inner(&vase())] {
        let before = wheel_section(&base).unwrap();
        for (measure, now) in [
            (Height, before.height_mm),
            (Rim, before.rim_mm),
            (Base, before.base_mm),
        ] {
            for target in [now * 0.9, now + 8.0] {
                let next = wheel_section(&fit_wheel(&base, measure, target).unwrap()).unwrap();
                let read = |s: &WheelSection| match measure {
                    Height => s.height_mm,
                    Rim => s.rim_mm,
                    _ => s.base_mm,
                };
                assert!((read(&next) - target).abs() < 1e-3, "{measure:?}");
                // 다른 치수는 그대로다.
                assert!((next.floor_mm - before.floor_mm).abs() < 0.01);
                if measure != Height {
                    assert!((next.height_mm - before.height_mm).abs() < 1e-3);
                }
                if measure != Rim {
                    assert!((next.rim_mm - before.rim_mm).abs() < 1e-3, "{measure:?}");
                }
                if measure != Base {
                    assert!((next.base_mm - before.base_mm).abs() < 1e-3, "{measure:?}");
                }
            }
        }
    }
    let wide = fit_wheel(&vase(), Belly, 140.0).unwrap();
    let section = wheel_section(&wide).unwrap();
    assert!((section.belly.unwrap().diameter_mm - 140.0).abs() < 1e-3);
    assert!(fit_wheel(&cup(), Height, 3.0).is_err());
    assert!(fit_wheel(&cup(), Base, 4.0).is_err());
}

#[test]
fn sizes_stay_when_the_wall_or_lip_changes() {
    type Change = fn(&mut f64, &mut f64, &mut Lip);
    let changes: [Change; 6] = [
        |wall, _, _| *wall = 5.0,
        |wall, _, _| *wall = 2.5,
        |_, floor, _| *floor = 8.0,
        |_, _, lip| lip.roundness = 0.0,
        |_, _, lip| lip.tilt_deg = 30.0,
        |_, _, lip| lip.tilt_deg = -30.0,
    ];
    for base in [cup(), vase()] {
        let base = fit_wheel(&base, WheelMeasure::Height, 120.0).unwrap();
        let before = wheel_section(&base).unwrap();
        for (i, change) in changes.iter().enumerate() {
            let mut next = base.clone();
            if let Generator::Wheel {
                wall_mm,
                floor_mm,
                lip,
                ..
            } = &mut next
            {
                change(wall_mm, floor_mm, lip);
            }
            let raw = wheel_section(&next).unwrap();
            let after = wheel_section(&keep_wheel_sizes(&base, &next).unwrap()).unwrap();
            println!("{i}: {:.3} {:.3}", raw.height_mm, raw.rim_mm);
            assert!((after.height_mm - 120.0).abs() < 1e-3, "{i}");
            assert!((after.rim_mm - before.rim_mm).abs() < 1e-3, "{i}");
            assert!((after.base_mm - before.base_mm).abs() < 1e-3, "{i}");
            let wide = |s: &WheelSection| s.belly.map_or(0.0, |b| b.diameter_mm);
            assert!((wide(&after) - wide(&before)).abs() < 1e-3, "{i}");
        }
    }
    // 바깥 선을 직접 고친 것은 건드리지 않는다.
    assert_eq!(keep_wheel_sizes(&cup(), &vase()).unwrap(), vase());
}

#[test]
fn clay_includes_what_the_foot_trimming_removes() {
    let trimmed = inspect(&cup(), &Clay::example()).unwrap();
    assert!(trimmed.clay_volume_cm3 > trimmed.forming_volume_cm3 * 1.05);
    assert!(trimmed.capacity_ml.unwrap() > 300.0);
    let plain = inspect(&vase(), &Clay::example()).unwrap();
    assert!((plain.clay_volume_cm3 - plain.forming_volume_cm3).abs() < 1e-9);
}

#[test]
fn a_footed_cup_with_a_handle_reaches_every_output() {
    let mut document = Document::new();
    let id = |created: Option<String>| created.unwrap();
    let cup_id = id(document
        .apply(
            0,
            Edit::AddObject {
                name: "컵".into(),
                transform: Transform::IDENTITY,
                generator: cup(),
            },
        )
        .unwrap());
    let handle_id = id(document
        .apply(
            1,
            Edit::AddObject {
                name: "손잡이".into(),
                transform: Transform {
                    position: [39.0, 48.0, 0.0],
                    ..Transform::IDENTITY
                },
                generator: Generator::Sweep {
                    path: vec![[0.0, 25.0], [28.0, 21.0], [29.0, -10.0], [-1.0, -25.0]],
                    width_mm: 14.0,
                    thickness_mm: 7.0,
                    end: None,
                    section: Default::default(),
                    flare_mm: 0.0,
                },
            },
        )
        .unwrap());
    let mug_id = id(document
        .apply(
            2,
            Edit::JoinObjects {
                ids: vec![cup_id, handle_id],
                operation: BooleanOperation::Union,
            },
        )
        .unwrap());

    let clay = document.project().clay.clone();
    let alone = inspect(&cup(), &clay).unwrap();
    let mug = document.object(&mug_id).unwrap().clone();
    let joined = inspect(&mug.generator, &clay).unwrap();
    // 손잡이 끝은 안쪽으로 나오지 않는다.
    let (a, b) = (alone.capacity_ml.unwrap(), joined.capacity_ml.unwrap());
    assert!((a - b).abs() < a * 0.01, "{a} {b}");
    assert_eq!(joined.spills_at_mm, None);

    // 저장했다가 다시 열어도 같다.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("컵.ceramic");
    ceramic_io::save_project(&path, document.project()).unwrap();
    let reopened = Document::open(ceramic_io::load_project(&path).unwrap(), path).unwrap();
    assert_eq!(reopened.project(), document.project());
    let mug = reopened.object(&mug_id).unwrap();
    assert!(export_mesh(mug, Basis::Forming, &clay).is_ok());

    let k = clay.forming_scale();
    let drawings = wheel_drawings(&mug.generator, Basis::Forming, &clay).unwrap();
    assert_eq!(drawings.len(), 2);
    let texts: Vec<&str> = drawings[0]
        .marks
        .iter()
        .filter_map(|m| match m {
            Mark::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    for expected in [
        format!("높이 {:.1}", alone.finished.height * k),
        format!("바닥 {:.1}", 5.0 * k),
        format!("벽 {:.1}", 4.0 * k),
        format!("굽 높이 {:.1}", 6.0 * k),
    ] {
        assert!(texts.contains(&expected.as_str()), "{expected} {texts:?}");
    }
    let info = ceramic_io::TemplateInfo {
        object: "컵".into(),
        basis: "성형 크기".into(),
        author: "작가".into(),
    };
    // 확인할 때는 KEEP_DRAWINGS에 폴더를 주면 파일이 남는다.
    let out = std::env::var_os("KEEP_DRAWINGS").map_or(dir.path().into(), std::path::PathBuf::from);
    let mut all = drawings.clone();
    all.extend(wheel_drawings(&vase(), Basis::Forming, &clay).unwrap());
    ceramic_io::save_drawings_svg(&out.join("컵.svg"), &all, &info).unwrap();
    #[cfg(target_os = "macos")]
    ceramic_io::save_drawings_pdf(&out.join("컵.pdf"), &all, &info, ceramic_io::Paper::A3).unwrap();
    // 형판은 굽을 깎기 전의 높이와 같다.
    let height = |d: &Drawing| d.bounds().1[1];
    assert!((height(&drawings[1]) - 92.0 * k).abs() < 0.5);
}

#[test]
fn lids_fit_and_openings_can_be_sculpted() {
    let mut document = Document::new();
    let id = document
        .apply(
            0,
            Edit::AddObject {
                name: "컵".into(),
                transform: Transform::IDENTITY,
                generator: cup(),
            },
        )
        .unwrap()
        .unwrap();
    let fit = Edit::FitLid {
        vessel: id.clone(),
        lid: None,
    };
    let lid = document.apply(1, fit).unwrap().unwrap();
    assert!(matches!(
        document.object(&lid).unwrap().generator,
        Generator::Lid {
            opening: Opening::Round { diameter_mm },
            ..
        } if (74.0..78.0).contains(&diameter_mm)
    ));
    let sculpt = Edit::PrepareSculpt {
        id: id.clone(),
        detail_mm: 4.0,
    };
    document.apply(2, sculpt).unwrap();
    let sculpted = &document.object(&id).unwrap().generator;
    assert_eq!(
        wheel_drawings(sculpted, Basis::Finished, &Clay::example())
            .unwrap()
            .len(),
        2
    );
    let plate = Generator::Extrusion {
        outline: vec![[0.0, 0.0], [50.0, 0.0], [50.0, 50.0]],
        thickness_mm: 5.0,
    };
    assert!(wheel_drawings(&plate, Basis::Finished, &Clay::example()).is_err());
}
