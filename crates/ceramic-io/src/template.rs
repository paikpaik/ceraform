//! 실제 크기(1:1) 재단 템플릿과 단면 도안. SVG는 한 장에, PDF는 인쇄 용지에 나눠 그린다.

use crate::{write_atomic, IoError};
use ceramic_geometry::{Align, Drawing, Line, Mark, Outline, Piece};
use krilla::color::rgb;
use krilla::geom::{Path as PdfPath, PathBuilder, Point, Rect, Transform};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};
use serde::Deserialize;
use std::fmt::Write;
use std::path::Path;

pub(crate) const PT_PER_MM: f32 = 72.0 / 25.4;
const MARGIN: f64 = 10.0;
/// 축척 확인 자와 설명이 들어가는 아래 여백.
const FOOTER: f64 = 30.0;
/// 이웃한 장과 겹쳐 붙이는 폭.
const OVERLAP: f64 = 10.0;
/// 재단선이 인쇄 영역 끝에서 잘리지 않게 두는 여유.
const PAD: f64 = 0.5;
const RULER: f64 = 100.0;
const MAX_PAGES: usize = 100;
const RULER_NOTE: &str = "100 mm: 인쇄한 뒤 자로 재어 확인하세요";

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Paper {
    A4,
    A3,
}

impl Paper {
    fn portrait(self) -> [f64; 2] {
        match self {
            Self::A4 => [210.0, 297.0],
            Self::A3 => [297.0, 420.0],
        }
    }
}

/// 도면에 함께 인쇄하는 설명.
#[derive(Debug, Clone)]
pub struct TemplateInfo {
    pub object: String,
    /// 예: "성형 크기 (수축률 11.65% 보정)"
    pub basis: String,
    /// 도안을 그린 작가. 정하지 않았으면 비어 있다.
    pub author: String,
}

fn describe(piece: &Piece, info: &TemplateInfo) -> String {
    let [w, h] = piece.outline.bounds().1;
    let size = match piece.outline {
        Outline::Circle { diameter } => format!("지름 {diameter:.1} mm"),
        Outline::Polygon(_) => format!("{w:.1} × {h:.1} mm"),
    };
    format!(
        "{} - {} {}장 · {size} · 두께 {:.1} mm",
        info.object, piece.name, piece.count, piece.thickness
    )
}

/// 재단할 조각마다 설명을 붙인 도면
pub fn piece_drawings(pieces: &[Piece], info: &TemplateInfo) -> Vec<Drawing> {
    let draw = |piece| {
        let mut captions = vec![describe(piece, info)];
        captions.extend(piece.note.iter().map(|note| format!("점선: {note}")));
        Drawing {
            captions,
            ..Drawing::from(piece)
        }
    };
    pieces.iter().map(draw).collect()
}

pub fn save_drawings_svg(
    path: &Path,
    drawings: &[Drawing],
    info: &TemplateInfo,
) -> Result<(), IoError> {
    write_atomic(path, svg(drawings, info).as_bytes())
}

/// SVG에서 쓰는 색, 굵기, 점선 간격
pub(crate) fn svg_style(line: Line) -> (&'static str, f64, &'static str) {
    match line {
        Line::Cut => ("#c00000", 0.25, ""),
        Line::Edge => ("#000", 0.35, ""),
        Line::Guide => ("#0050a0", 0.25, r#" stroke-dasharray="3 1.5""#),
        Line::Thin => ("#666", 0.13, ""),
        Line::Axis => ("#666", 0.18, r#" stroke-dasharray="8 1.5 1 1.5""#),
    }
}

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn svg(drawings: &[Drawing], info: &TemplateInfo) -> String {
    let mut body = String::new();
    let text = |body: &mut String, y: f64, value: &str| {
        let _ = writeln!(
            body,
            r##"<text x="{MARGIN}" y="{y:.3}" font-size="4" font-family="sans-serif" fill="#000">{}</text>"##,
            escape(value)
        );
    };
    let mut heading = format!("{} · {}", info.object, info.basis);
    if !info.author.is_empty() {
        let _ = write!(heading, " · {}", info.author);
    }
    text(&mut body, 14.0, &heading);
    let _ = writeln!(
        body,
        r##"<path d="M{MARGIN},20h{RULER}M{MARGIN},18v4M{},18v4" fill="none" stroke="#000" stroke-width="0.25"/>"##,
        MARGIN + RULER
    );
    text(&mut body, 27.0, RULER_NOTE);

    let mut y = 38.0;
    let mut width: f64 = 2.0 * MARGIN + RULER;
    for drawing in drawings {
        let ([x0, y0], [w, h]) = drawing.bounds();
        let (dx, dy) = (MARGIN - x0, y - y0);
        for mark in &drawing.marks {
            let (shape, line) = match mark {
                Mark::Path {
                    points,
                    closed,
                    line,
                } => {
                    let list: Vec<_> = points
                        .iter()
                        .map(|p| format!("{:.4},{:.4}", p[0] + dx, p[1] + dy))
                        .collect();
                    let tag = if *closed { "polygon" } else { "polyline" };
                    (format!(r#"<{tag} points="{}""#, list.join(" ")), *line)
                }
                Mark::Circle {
                    center: [x, y],
                    radius,
                    line,
                } => (
                    format!(
                        r#"<circle cx="{:.4}" cy="{:.4}" r="{radius:.4}""#,
                        x + dx,
                        y + dy
                    ),
                    *line,
                ),
                Mark::Text { at, text, align } => {
                    let anchor = match align {
                        Align::Start => "start",
                        Align::Middle => "middle",
                        Align::End => "end",
                    };
                    let _ = writeln!(
                        body,
                        r##"<text x="{:.3}" y="{:.3}" font-size="{}" font-family="sans-serif" fill="#000" text-anchor="{anchor}">{}</text>"##,
                        at[0] + dx,
                        at[1] + dy,
                        Drawing::TEXT_MM,
                        escape(text)
                    );
                    continue;
                }
            };
            let (color, stroke, dash) = svg_style(line);
            let _ = writeln!(
                body,
                r#"{shape} fill="none" stroke="{color}" stroke-width="{stroke}"{dash}/>"#
            );
        }
        for (i, caption) in drawing.captions.iter().enumerate() {
            text(&mut body, y + h + 6.0 + 5.0 * i as f64, caption);
        }
        y += h + 12.0 + 5.0 * drawing.captions.len() as f64;
        width = width.max(w + 2.0 * MARGIN);
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.3}mm\" height=\"{y:.3}mm\" viewBox=\"0 0 {width:.3} {y:.3}\">\n{body}</svg>\n"
    )
}

pub fn save_drawings_pdf(
    path: &Path,
    drawings: &[Drawing],
    info: &TemplateInfo,
    paper: Paper,
) -> Result<(), IoError> {
    write_atomic(path, &pdf(drawings, info, paper)?)
}

/// 도면 하나를 여러 장에 나누는 방법.
#[derive(Debug, Clone, PartialEq)]
struct Tiling {
    page: [f64; 2],
    /// 한 장에서 그림이 들어가는 크기.
    area: [f64; 2],
    count: [usize; 2],
}

impl Tiling {
    /// 세로와 가로 방향 중 장수가 적은 쪽. 같으면 세로.
    fn plan(size: [f64; 2], paper: Paper) -> Self {
        let [short, long] = paper.portrait();
        [[short, long], [long, short]]
            .map(|page| {
                let area = [page[0] - 2.0 * MARGIN, page[1] - MARGIN - FOOTER];
                let count = [0, 1].map(|k| {
                    let extra = size[k] + 2.0 * PAD - area[k];
                    // 첫 장 뒤로는 겹치는 폭을 뺀 만큼씩 나아간다.
                    1 + (extra.max(0.0) / (area[k] - OVERLAP) - 1e-9)
                        .ceil()
                        .max(0.0) as usize
                });
                Self { page, area, count }
            })
            .into_iter()
            .min_by_key(|t| t.pages())
            .expect("방향은 항상 두 가지다")
    }

    fn pages(&self) -> usize {
        self.count[0].saturating_mul(self.count[1])
    }

    fn step(&self, k: usize) -> f64 {
        self.area[k] - OVERLAP
    }
}

fn pdf(drawings: &[Drawing], info: &TemplateInfo, paper: Paper) -> Result<Vec<u8>, IoError> {
    let plans: Vec<_> = drawings
        .iter()
        .map(|p| Tiling::plan(p.bounds().1, paper))
        .collect();
    let total: usize = plans.iter().map(Tiling::pages).sum();
    if total > MAX_PAGES {
        return Err(IoError::Template(format!(
            "인쇄할 종이가 {MAX_PAGES}장을 넘습니다 ({total}장). SVG로 저장해 주세요"
        )));
    }
    let font = korean_font()?;
    let mut document = krilla::Document::new();
    let mut number = 0;
    for (drawing, plan) in drawings.iter().zip(&plans) {
        for row in 0..plan.count[1] {
            for column in 0..plan.count[0] {
                number += 1;
                let [w, h] = plan.page.map(|v| v as f32 * PT_PER_MM);
                let settings = PageSettings::from_wh(w, h).expect("용지 크기는 0보다 크다");
                let mut page = document.start_page_with(settings);
                let mut surface = page.surface();
                // 이후 좌표는 모두 mm
                surface.push_transform(&Transform::from_scale(PT_PER_MM, PT_PER_MM));
                draw_tile(&mut surface, &font, drawing, plan, [column, row]);
                let place = if plan.pages() == 1 {
                    String::new()
                } else {
                    format!(
                        " · 가로 {}/{}, 세로 {}/{} (회색 점선끼리 겹쳐 붙이기)",
                        column + 1,
                        plan.count[0],
                        row + 1,
                        plan.count[1]
                    )
                };
                let mut footer = vec![RULER_NOTE.to_string()];
                footer.extend(drawing.captions.iter().cloned());
                footer.push(format!("{} · {number}/{total}쪽{place}", info.basis));
                draw_footer(&mut surface, &font, plan.page[1], &footer, &info.author);
                surface.pop();
                surface.finish();
                page.finish();
            }
        }
    }
    document
        .finish()
        .map_err(|e| IoError::Template(format!("PDF를 만들지 못했습니다: {e:?}")))
}

fn draw_tile(surface: &mut Surface, font: &Font, drawing: &Drawing, plan: &Tiling, at: [usize; 2]) {
    let [w, h] = plan.area;
    let clip = rectangle([MARGIN, MARGIN], [w, h]);
    surface.push_clip_path(&clip, &FillRule::NonZero);
    let offset = [0, 1].map(|k| MARGIN - at[k] as f64 * plan.step(k));
    surface.push_transform(&Transform::from_translate(
        offset[0] as f32,
        offset[1] as f32,
    ));

    // 장과 장이 겹치는 띠의 양쪽 끝. 이웃한 두 장에 똑같이 그려져 맞춤선이 된다.
    let extent = [0, 1].map(|k| plan.step(k) * plan.count[k] as f64 + OVERLAP);
    set_line(surface, 150, 0.2, Some(2.0));
    for k in 0..2 {
        for i in 1..plan.count[k] {
            for edge in [0.0, OVERLAP] {
                let v = plan.step(k) * i as f64 + edge;
                let (a, b) = if k == 0 {
                    ([v, 0.0], [v, extent[1]])
                } else {
                    ([0.0, v], [extent[0], v])
                };
                surface.draw_path(&polyline(&[a, b], false));
            }
        }
    }

    let ([x0, y0], _) = drawing.bounds();
    let moved = |p: [f64; 2]| [p[0] - x0 + PAD, p[1] - y0 + PAD];
    draw_marks(surface, font, drawing, moved);
    surface.pop();
    surface.pop();
}

/// `moved`는 도면의 점을 종이의 자리로 옮긴다.
pub(crate) fn draw_marks(
    surface: &mut Surface,
    font: &Font,
    drawing: &Drawing,
    moved: impl Fn([f64; 2]) -> [f64; 2],
) {
    for mark in &drawing.marks {
        match mark {
            Mark::Path {
                points,
                closed,
                line,
            } => {
                set_style(surface, *line);
                let points: Vec<_> = points.iter().map(|&p| moved(p)).collect();
                surface.draw_path(&polyline(&points, *closed));
            }
            Mark::Circle {
                center,
                radius,
                line,
            } => {
                set_style(surface, *line);
                surface.draw_path(&circle(moved(*center), *radius));
            }
            Mark::Text { at, text, align } => {
                let [x, y] = moved(*at);
                let x = align.start(x, Drawing::text_width(text));
                draw_text(surface, font, [x, y], text);
            }
        }
    }
}

fn draw_text(surface: &mut Surface, font: &Font, [x, y]: [f64; 2], text: &str) {
    surface.set_stroke(None);
    surface.set_fill(Some(Fill {
        paint: rgb::Color::new(0, 0, 0).into(),
        opacity: NormalizedF32::ONE,
        rule: FillRule::NonZero,
    }));
    surface.draw_text(
        Point::from_xy(x as f32, y as f32),
        font.clone(),
        Drawing::TEXT_MM as f32,
        text,
        false,
        TextDirection::Auto,
    );
}

fn set_style(surface: &mut Surface, line: Line) {
    match line {
        Line::Cut => set_line(surface, 0, 0.3, None),
        Line::Edge => set_line(surface, 0, 0.35, None),
        Line::Guide => set_line(surface, 0, 0.25, Some(3.0)),
        Line::Thin => set_line(surface, 110, 0.13, None),
        Line::Axis => set_line(surface, 110, 0.18, Some(6.0)),
    }
}

fn draw_footer(
    surface: &mut Surface,
    font: &Font,
    page_height: f64,
    lines: &[String],
    author: &str,
) {
    let y = page_height - FOOTER + 6.0;
    set_line(surface, 0, 0.25, None);
    for segment in [
        [[MARGIN, y], [MARGIN + RULER, y]],
        [[MARGIN, y - 2.0], [MARGIN, y + 2.0]],
        [[MARGIN + RULER, y - 2.0], [MARGIN + RULER, y + 2.0]],
    ] {
        surface.draw_path(&polyline(&segment, false));
    }
    for (i, line) in lines.iter().enumerate() {
        draw_text(surface, font, [MARGIN, y + 5.0 + 4.0 * i as f64], line);
    }
    if !author.is_empty() {
        draw_text(surface, font, [MARGIN + RULER + 5.0, y + 1.0], author);
    }
}

pub(crate) fn set_line(surface: &mut Surface, gray: u8, width: f32, dash: Option<f32>) {
    surface.set_fill(None);
    surface.set_stroke(Some(Stroke {
        paint: rgb::Color::new(gray, gray, gray).into(),
        width,
        dash: dash.map(|length| StrokeDash {
            array: vec![length, length],
            offset: 0.0,
        }),
        ..Default::default()
    }));
}

pub(crate) fn polyline(points: &[[f64; 2]], closed: bool) -> PdfPath {
    let mut builder = PathBuilder::new();
    for (i, p) in points.iter().enumerate() {
        let (x, y) = (p[0] as f32, p[1] as f32);
        if i == 0 {
            builder.move_to(x, y);
        } else {
            builder.line_to(x, y);
        }
    }
    if closed {
        builder.close();
    }
    builder.finish().expect("점이 둘 이상인 유한한 선이다")
}

pub(crate) fn rectangle([x, y]: [f64; 2], [w, h]: [f64; 2]) -> PdfPath {
    let mut builder = PathBuilder::new();
    builder.push_rect(
        Rect::from_xywh(x as f32, y as f32, w as f32, h as f32).expect("인쇄 영역은 0보다 크다"),
    );
    builder.finish().expect("사각형은 비어 있지 않다")
}

fn circle([x, y]: [f64; 2], r: f64) -> PdfPath {
    // 사분원을 근사하는 베지어 조절점 거리
    let k = 0.552_284_749_8 * r;
    let mut builder = PathBuilder::new();
    let p = |dx: f64, dy: f64| ((x + dx) as f32, (y + dy) as f32);
    let (sx, sy) = p(r, 0.0);
    builder.move_to(sx, sy);
    for [a, b, c] in [
        [p(r, k), p(k, r), p(0.0, r)],
        [p(-k, r), p(-r, k), p(-r, 0.0)],
        [p(-r, -k), p(-k, -r), p(0.0, -r)],
        [p(k, -r), p(r, -k), p(r, 0.0)],
    ] {
        builder.cubic_to(a.0, a.1, b.0, b.1, c.0, c.1);
    }
    builder.close();
    builder.finish().expect("원은 비어 있지 않다")
}

/// 운영체제에 설치된 한글 글꼴. 쓰인 글자만 PDF에 포함된다.
fn korean_font() -> Result<Font, IoError> {
    let (data, index) = font_data(fontdb::Weight::NORMAL)?;
    Font::new(data.into(), index).ok_or_else(no_font)
}

pub(crate) fn no_font() -> IoError {
    IoError::Template("PDF에 쓸 한글 글꼴을 찾지 못했습니다. SVG로 저장해 주세요".into())
}

/// 글꼴 파일의 내용과 그 안에서의 번호.
pub(crate) fn font_data(weight: fontdb::Weight) -> Result<(Vec<u8>, u32), IoError> {
    let mut fonts = fontdb::Database::new();
    fonts.load_system_fonts();
    let families = [
        "Apple SD Gothic Neo",
        "Malgun Gothic",
        "Noto Sans KR",
        "Noto Sans CJK KR",
        "NanumGothic",
    ]
    .map(fontdb::Family::Name);
    fonts
        .query(&fontdb::Query {
            families: &families,
            weight,
            ..Default::default()
        })
        .and_then(|id| fonts.with_face_data(id, |data, index| (data.to_vec(), index)))
        .ok_or_else(no_font)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceramic_geometry::{unfold_cup, Seam};

    fn info() -> TemplateInfo {
        TemplateInfo {
            object: "컵 <1> & 2".into(),
            basis: "성형 크기".into(),
            author: "작가 <가>".into(),
        }
    }

    #[test]
    fn svg_is_drawn_in_real_millimeters() {
        let out = svg(
            &piece_drawings(&unfold_cup(80.0, 90.0, 4.0, Seam::Miter), &info()),
            &info(),
        );
        // 벽 238.761 + 사선 여유 4 + 여백 20
        assert!(out.contains(r#"width="262.761mm""#));
        assert!(out.contains(r#"viewBox="0 0 262.761 "#));
        assert_eq!(out.matches("stroke-dasharray").count(), 2);
        assert!(out.contains(r#"r="40.0000""#));
        assert!(out.contains("컵 &lt;1&gt; &amp; 2"));
        assert!(out.contains("성형 크기 · 작가 &lt;가&gt;"));
    }

    #[test]
    fn tiles_cover_the_whole_piece() {
        for size in [
            [50.0, 50.0],
            [270.0, 98.0],
            [186.0, 253.0],
            [187.0, 262.0],
            [900.0, 700.0],
        ] {
            for paper in [Paper::A4, Paper::A3] {
                let plan = Tiling::plan(size, paper);
                for (k, length) in size.iter().enumerate() {
                    let covered = plan.step(k) * (plan.count[k] - 1) as f64 + plan.area[k];
                    assert!(covered >= length + 2.0 * PAD - 1e-6, "{size:?} {plan:?}");
                }
            }
        }
        // 가로로 돌리면 한 장에 들어간다.
        assert_eq!(Tiling::plan([270.0, 98.0], Paper::A4).count, [1, 1]);
        assert_eq!(Tiling::plan([277.0, 98.0], Paper::A4).pages(), 2);
    }

    #[test]
    fn pdf_pages_are_checked_before_drawing() {
        let huge = piece_drawings(&unfold_cup(8000.0, 5000.0, 10.0, Seam::Butt), &info());
        assert!(matches!(
            pdf(&huge, &info(), Paper::A4),
            Err(IoError::Template(_))
        ));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn pdf_is_created_with_system_font() {
        let out = pdf(
            &piece_drawings(&unfold_cup(120.0, 90.0, 4.0, Seam::Miter), &info()),
            &info(),
            Paper::A4,
        )
        .unwrap();
        assert!(out.starts_with(b"%PDF-"));
        // 글꼴은 쓰인 글자만 들어가야 한다.
        assert!(out.len() < 500_000, "{}", out.len());
    }
}
