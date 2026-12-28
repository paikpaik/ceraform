//! 사진에서 물레 기물 만들기, 합치기와 저장에서 사진 지키기.

use ceramic_application::*;
use ceramic_domain::*;
use ceramic_geometry::Photo as Pixels;
use std::path::PathBuf;

/// 높이 200, 바닥 반지름 45, 입구 반지름 75인 그릇. 바닥에서 20까지는 곧은 굽이다.
fn picture() -> Pixels {
    let radius = |up: f64| {
        if up < 20.0 {
            45.0
        } else {
            45.0 + 30.0 * ((up - 20.0) / 180.0).sqrt()
        }
    };
    let rgba = (0..300 * 300)
        .flat_map(|i| {
            let (x, up) = (
                (i % 300) as f64 + 0.5 - 160.0,
                260.0 - (i / 300) as f64 - 0.5,
            );
            let on = (0.0..=200.0).contains(&up) && x.abs() <= radius(up);
            if on {
                [120, 70, 50, 255]
            } else {
                [230, 230, 225, 255]
            }
        })
        .collect();
    Pixels::new(300, 300, rgba).unwrap()
}

fn options(known: Known, value_mm: f64) -> PhotoOptions {
    PhotoOptions {
        sensitivity: 0.5,
        crop: None,
        known,
        value_mm,
    }
}

#[test]
fn draft_has_the_measured_size() {
    let photo = picture();
    for (known, value) in [
        (Known::Height, 80.0),
        (Known::Rim, 120.0),
        (Known::Widest, 300.0),
        (Known::Height, 12.0),
    ] {
        let draft = draft_from_photo(&photo, &options(known, value)).unwrap();
        let s = &draft.section;
        let read = match known {
            Known::Height => s.height_mm,
            _ => s.rim_mm,
        };
        assert!((read - value).abs() < 0.05, "{known:?} {read}");
        assert!((s.rim_mm / s.height_mm - 0.75).abs() < 0.03, "{s:?}");
        // 사진의 바닥 가운데는 원점, 입구 가운데는 높이에 온다.
        let [a, b, c, d, e, f] = draft.matrix;
        let at = |x: f64, y: f64| [a * x + c * y + e, b * x + d * y + f];
        let (floor, top) = (at(160.0, 260.0), at(160.0, 60.0));
        let near = s.height_mm * 0.015;
        assert!(floor.iter().chain(&[top[0]]).all(|v| v.abs() < near));
        assert!((top[1] - s.height_mm).abs() < near);
        build_mesh(&draft.wheel).unwrap();
        assert!(matches!(
            draft.wheel,
            Generator::Wheel { foot: Some(_), .. }
        ));
    }
    assert!(draft_from_photo(&photo, &options(Known::Height, f64::NAN)).is_err());
}

#[test]
fn crop_keeps_the_photo_in_place() {
    let photo = picture();
    let whole = draft_from_photo(&photo, &options(Known::Height, 80.0)).unwrap();
    let cropped = PhotoOptions {
        crop: Some([50, 30, 220, 250]),
        ..options(Known::Height, 80.0)
    };
    let part = draft_from_photo(&photo, &cropped).unwrap();
    for (x, y) in whole.matrix.iter().zip(part.matrix) {
        assert!((x - y).abs() < 0.5, "{:?} {:?}", whole.matrix, part.matrix);
    }
}

#[test]
fn photo_survives_joining_undo_and_saving() {
    let draft = draft_from_photo(&picture(), &options(Known::Height, 80.0)).unwrap();
    let jpeg = vec![0xff, 0xd8, 0xff, 7, 7];
    let mut generator = draft.wheel;
    let Generator::Wheel { photo, .. } = &mut generator else {
        unreachable!()
    };
    *photo = Some(Photo {
        image: PhotoImage::new("photo-test".into(), jpeg.clone()).unwrap(),
        matrix: draft.matrix,
    });
    let mut document = Document::new();
    let mut add = |generator: Generator| {
        let edit = Edit::AddObject {
            name: "그릇".into(),
            transform: Transform::IDENTITY,
            generator,
        };
        let revision = document.view().revision;
        document.apply(revision, edit).unwrap().unwrap()
    };
    let block = Generator::Box {
        width_mm: 200.0,
        depth_mm: 10.0,
        height_mm: 10.0,
        wall_mm: None,
    };
    let ids = vec![add(generator), add(block)];
    let operation = BooleanOperation::Union;
    document
        .apply(2, Edit::JoinObjects { ids, operation })
        .unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.ceramic");
    ceramic_io::save_project(&path, document.project()).unwrap();
    let kept = |d: &Document| {
        let photos = d.project().objects[0].generator.photos();
        photos.iter().map(|p| p.jpeg().to_vec()).collect::<Vec<_>>()
    };
    assert_eq!(kept(&document), std::slice::from_ref(&jpeg));
    document.undo(3).unwrap();
    assert_eq!(kept(&document), std::slice::from_ref(&jpeg));

    let project = ceramic_io::load_project(&path).unwrap();
    let opened = Document::open(project, PathBuf::from("a.ceramic")).unwrap();
    assert_eq!(kept(&opened), [jpeg]);
}
