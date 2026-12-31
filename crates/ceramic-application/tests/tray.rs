//! 판 기물: 칸막이가 있는 접시를 만들고, 재고, 재단할 조각으로 나눈다.

use ceramic_application::{
    build_glazed, build_mesh, inspect, tray_view, unfold, AppError, Basis, Document, Edit,
    SeamChoice,
};
use ceramic_domain::{BooleanOperation, Clay, Cut, Dividers, Generator, Plan, Transform};
use ceramic_geometry::{Area, Outline};

fn plate() -> Generator {
    let cut = |angle_deg, at_mm| Cut {
        cell: 0,
        angle_deg,
        at_mm,
    };
    Generator::Tray {
        plan: Plan::Rectangle {
            width_mm: 260.0,
            depth_mm: 190.0,
            corner_mm: 45.0,
        },
        height_mm: 28.0,
        lean_deg: 10.0,
        wall_mm: 6.0,
        floor_mm: 6.0,
        lip_mm: 3.0,
        fillet_mm: 8.0,
        edge_mm: 2.0,
        dividers: Some(Dividers {
            height_mm: 22.0,
            thickness_mm: 6.0,
            corner_mm: 14.0,
            cuts: vec![cut(0.0, -12.0), cut(90.0, 0.0)],
        }),
    }
}

fn jar(plan: Plan, dividers: Option<Dividers>) -> Generator {
    Generator::Tray {
        plan,
        height_mm: 80.0,
        lean_deg: 0.0,
        wall_mm: 5.0,
        floor_mm: 5.0,
        lip_mm: 0.0,
        fillet_mm: 4.0,
        edge_mm: 1.0,
        dividers,
    }
}

fn apply(document: &mut Document, edit: Edit) -> Result<Option<String>, AppError> {
    let revision = document.view().revision;
    document.apply(revision, edit)
}

fn add(document: &mut Document, name: &str, generator: Generator, position: [f64; 3]) -> String {
    let edit = Edit::AddObject {
        name: name.into(),
        transform: Transform {
            position,
            ..Transform::IDENTITY
        },
        generator,
    };
    apply(document, edit).unwrap().unwrap()
}

#[test]
fn plate_keeps_its_size_and_reports_each_cell() {
    let report = inspect(&plate(), &Clay::example()).unwrap();
    assert!((report.finished.width - 260.0).abs() < 0.05, "{report:?}");
    assert!((report.finished.depth - 190.0).abs() < 0.05);
    assert!((report.finished.height - 28.0).abs() < 1e-6);
    assert_eq!((report.trapped_voids, report.spills_at_mm), (0, None));
    let view = tray_view(&plate()).unwrap();
    assert_eq!((view.cells.len(), view.cuts.len()), (3, 2));
    let cells: f64 = view.cells.iter().map(|c| c.capacity_ml).sum();
    let brim = report.capacity_ml.unwrap();
    assert!(cells > 300.0 && cells < brim, "{cells} {brim}");
}

#[test]
fn plate_is_glazed_inside_and_bare_underneath() {
    let (mesh, areas) = build_glazed(&plate(), &[], None).unwrap();
    let kind = |x: f64, z: f64, up: bool| {
        let centered = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            let side =
                |p: [f64; 3], q: [f64; 3]| (q[0] - p[0]) * (z - p[2]) - (q[2] - p[2]) * (x - p[0]);
            let s = [side(a, b), side(b, c), side(c, a)];
            if up {
                s.iter().all(|v| *v <= 0.0)
            } else {
                s.iter().all(|v| *v >= 0.0)
            }
        };
        let hit = mesh.indices.iter().position(centered).unwrap();
        areas[hit]
    };
    assert_eq!(kind(0.3, 40.2, true), Area::Inside);
    assert_eq!(kind(0.3, 40.2, false), Area::Contact);
}

#[test]
fn cutting_sheet_is_scaled_for_shrinkage() {
    let clay = Clay::example();
    let sheet = |basis| unfold(&plate(), basis, &clay, SeamChoice::Miter).unwrap();
    let (finished, forming) = (sheet(Basis::Finished), sheet(Basis::Forming));
    let names: Vec<_> = forming.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["바닥", "벽", "칸막이 1", "칸막이 2"]);
    for (a, b) in finished.iter().zip(&forming) {
        let (a, b) = (&a.outline, &b.outline);
        let ratio = b.bounds().1[0] / a.bounds().1[0];
        assert!((ratio - clay.forming_scale()).abs() < 1e-6, "{ratio}");
    }
    let round = Plan::Ellipse {
        width_mm: 90.0,
        depth_mm: 90.0,
    };
    let pieces = unfold(&jar(round, None), Basis::Finished, &clay, SeamChoice::Butt).unwrap();
    assert_eq!(pieces[0].outline, Outline::Circle { diameter: 90.0 });
}

#[test]
fn lids_fit_round_and_square_mouths_only() {
    let round = Plan::Ellipse {
        width_mm: 90.0,
        depth_mm: 90.0,
    };
    let square = Plan::Rectangle {
        width_mm: 100.0,
        depth_mm: 80.0,
        corner_mm: 0.0,
    };
    let hexagon = Plan::Polygon {
        sides: 6,
        diameter_mm: 90.0,
        corner_mm: 0.0,
    };
    let low = Dividers {
        height_mm: 74.0,
        thickness_mm: 5.0,
        corner_mm: 8.0,
        cuts: vec![Cut {
            cell: 0,
            angle_deg: 90.0,
            at_mm: 0.0,
        }],
    };
    let mut document = Document::new();
    let mut fit = |generator| {
        let vessel = add(&mut document, "함", generator, [0.0; 3]);
        let edit = Edit::FitLid { vessel, lid: None };
        apply(&mut document, edit)
    };
    assert!(fit(jar(round.clone(), None)).is_ok());
    assert!(fit(jar(square, None)).is_ok());
    assert!(fit(jar(hexagon, None)).is_err());
    let id = fit(jar(round, Some(low))).unwrap().unwrap();
    let lid = document
        .project()
        .objects
        .iter()
        .find(|o| o.id == id)
        .unwrap();
    let Generator::Lid { flange_mm, .. } = lid.generator else {
        panic!("뚜껑이 아니다")
    };
    assert!(flange_mm <= 5.0, "턱이 칸막이에 걸린다: {flange_mm}");
}

#[test]
fn handles_join_and_older_projects_still_open() {
    let mut document = Document::new();
    let pot = add(&mut document, "식기판", plate(), [0.0; 3]);
    let ear = Generator::Sweep {
        path: vec![[0.0, 8.0], [22.0, 6.0], [22.0, -4.0], [0.0, -6.0]],
        width_mm: 30.0,
        thickness_mm: 6.0,
        end: None,
        section: Default::default(),
        flare_mm: 0.0,
    };
    let ear = add(&mut document, "손잡이", ear, [125.0, 15.0, 0.0]);
    let edit = Edit::JoinObjects {
        ids: vec![pot, ear],
        operation: BooleanOperation::Union,
    };
    apply(&mut document, edit).unwrap();
    let joined = &document.project().objects[0].generator;
    let mesh = build_mesh(joined).unwrap();
    assert_eq!(mesh.shell_volumes().len(), 1);
    // 손잡이 끝이 칸 안으로 튀어나오지 않는다.
    let inside = |p: &[f64; 3]| p[0].abs() < 110.0 && p[1] > 23.0 && p[2].abs() < 20.0;
    assert!(!mesh.positions.iter().any(inside));

    let text = serde_json::to_value(document.project()).unwrap();
    let again = Document::open(
        serde_json::from_value(text.clone()).unwrap(),
        "a.ceramic".into(),
    );
    assert_eq!(again.unwrap().project(), document.project());
    let mut old = serde_json::to_value(Document::new().project()).unwrap();
    old["schemaVersion"] = 8.into();
    assert!(Document::open(serde_json::from_value(old).unwrap(), "b.ceramic".into()).is_ok());
}

#[test]
fn absurd_values_are_refused() {
    let broken = |edit: fn(&mut serde_json::Value)| {
        let mut value = serde_json::to_value(plate()).unwrap();
        edit(&mut value);
        let generator: Generator = serde_json::from_value(value).unwrap();
        build_mesh(&generator).is_err()
    };
    assert!(broken(|v| v["leanDeg"] = 75.into()));
    assert!(broken(|v| v["filletMm"] = (-1).into()));
    assert!(broken(|v| v["wallMm"] = 0.into()));
    assert!(broken(|v| v["dividers"]["cuts"][0]["atMm"] = 1e9.into()));
    assert!(broken(|v| v["plan"]["cornerMm"] = 200.into()));
}
