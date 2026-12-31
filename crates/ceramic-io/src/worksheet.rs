//! 작업대에 두고 보는 A4 지시서. 배치를 먼저 정한 뒤 PDF와 미리보기 SVG로 똑같이 그린다.

use crate::template::{
    draw_marks, escape, font_data, polyline, rectangle, set_line, svg_style, PT_PER_MM,
};
use crate::{write_atomic, IoError};
use base64::{engine::general_purpose::STANDARD, Engine};
use ceramic_geometry::{Drawing, Line, Mark};
use krilla::color::rgb;
use krilla::geom::{Point, Size, Transform};
use krilla::image::Image;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule};
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};
use serde::Deserialize;
use std::fmt::Write;
use std::path::Path;
use std::sync::OnceLock;

type P = [f64; 2];

const PAGE: P = [210.0, 297.0];
const MARGIN: f64 = 13.0;
const GUTTER: f64 = 9.0;
const COLUMN: f64 = (PAGE[0] - 2.0 * MARGIN - GUTTER) / 2.0;
/// 본문이 끝나는 자리. 그 아래에는 쪽 번호를 적는다.
const BOTTOM: f64 = PAGE[1] - 17.0;
const BODY: f64 = 3.1;
const SMALL: f64 = 2.6;
const LINE: f64 = 4.7;
/// 설명 글이 시작하는 자리
const LABEL: f64 = 23.0;
const MEMO: f64 = 22.0;
const SOFT: u8 = 95;

/// 단면을 그릴 수 있는 크기.
pub const SECTION_ROOM: P = [116.0, 78.0];
const PICTURE_ROOM: P = [
    PAGE[0] - 2.0 * MARGIN - SECTION_ROOM[0] - 6.0,
    SECTION_ROOM[1],
];

/// 기물 하나의 지시서.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub title: String,
    /// 제목 아래에 적는 작가, 날짜, 개수
    pub about: Vec<String>,
    /// base64로 적은 JPEG
    pub picture: Option<String>,
    #[serde(skip)]
    pub section: Option<Drawing>,
    #[serde(skip)]
    pub section_note: String,
    /// 왼쪽과 오른쪽 단
    pub columns: [Vec<Topic>; 2],
    /// 두 단 가운데 더 짧은 쪽에 잇는 것
    #[serde(default)]
    pub rest: Vec<Topic>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Topic {
    pub title: String,
    #[serde(default)]
    pub note: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Block {
    /// 이름과 값
    Facts {
        rows: Vec<Fact>,
    },
    /// 첫 칸은 왼쪽, 나머지는 오른쪽에 맞춘다. `check`이면 줄마다 표시할 네모를 그린다.
    Table {
        head: Vec<String>,
        rows: Vec<Vec<String>>,
        #[serde(default)]
        foot: Vec<String>,
        #[serde(default)]
        check: bool,
    },
    /// 왼쪽에서 오른쪽으로 늘어놓는 짧은 항목
    List {
        columns: usize,
        items: Vec<String>,
    },
    Heading {
        text: String,
    },
    Note {
        text: String,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct Fact {
    pub label: String,
    /// 줄바꿈을 그대로 지킨다.
    pub value: String,
    #[serde(default)]
    pub strong: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Op {
    Text {
        at: P,
        size: f64,
        bold: bool,
        gray: u8,
        text: String,
    },
    Rule {
        from: P,
        to: P,
        gray: u8,
        width: f64,
    },
    Tick {
        at: P,
    },
    Picture {
        at: P,
        size: P,
    },
    /// 도면의 왼쪽 위를 놓을 자리
    Section {
        at: P,
    },
}

/// 글자 폭을 재는 굵기 두 가지의 글꼴.
struct Faces {
    data: [(Vec<u8>, u32); 2],
}

impl Faces {
    /// 시스템 글꼴을 찾는 데 시간이 걸려 한 번만 읽는다.
    fn get() -> Result<&'static Self, IoError> {
        static FACES: OnceLock<Option<Faces>> = OnceLock::new();
        FACES
            .get_or_init(|| {
                let regular = font_data(fontdb::Weight::NORMAL).ok()?;
                let bold = font_data(fontdb::Weight::SEMIBOLD).ok()?;
                Some(Self {
                    data: [regular, bold],
                })
            })
            .as_ref()
            .ok_or_else(|| IoError::Template("한글 글꼴을 찾지 못했습니다".into()))
    }

    fn fonts(&self) -> Option<[Font; 2]> {
        let [a, b] = [0, 1].map(|i| {
            let (data, index) = &self.data[i];
            Font::new(data.clone().into(), *index)
        });
        Some([a?, b?])
    }

    fn ruler(&self) -> Result<Ruler<'_>, IoError> {
        let face = |i: usize| {
            let (data, index) = &self.data[i];
            ttf_parser::Face::parse(data, *index)
                .map_err(|e| IoError::Template(format!("한글 글꼴을 읽지 못했습니다: {e}")))
        };
        Ok(Ruler([face(0)?, face(1)?]))
    }
}

struct Ruler<'a>([ttf_parser::Face<'a>; 2]);

impl Ruler<'_> {
    fn width(&self, text: &str, size: f64, bold: bool) -> f64 {
        let face = &self.0[usize::from(bold)];
        let units: f64 = text
            .chars()
            .map(|c| {
                face.glyph_index(c)
                    .and_then(|id| face.glyph_hor_advance(id))
                    .map_or(f64::from(face.units_per_em()), f64::from)
            })
            .sum();
        units / f64::from(face.units_per_em()) * size
    }

    /// 낱말 사이에서, 한 낱말이 넘치면 글자 사이에서 줄을 바꾼다.
    fn wrap(&self, text: &str, room: f64, size: f64, bold: bool) -> Vec<String> {
        let fits = |line: &str| self.width(line, size, bold) <= room;
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let line = lines.last_mut().expect("한 줄은 있다");
            let joined = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if fits(&joined) {
                *line = joined;
                continue;
            }
            if !line.is_empty() {
                lines.push(String::new());
            }
            for c in word.chars() {
                let line = lines.last_mut().expect("한 줄은 있다");
                let longer = format!("{line}{c}");
                if fits(&longer) || line.is_empty() {
                    *line = longer;
                } else {
                    lines.push(c.to_string());
                }
            }
        }
        lines
    }

    fn cut(&self, text: &str, room: f64, size: f64, bold: bool) -> String {
        if self.width(text, size, bold) <= room {
            return text.into();
        }
        let mut short: String = text.into();
        while short.pop().is_some() {
            let line = format!("{}…", short.trim_end());
            if self.width(&line, size, bold) <= room {
                return line;
            }
        }
        String::new()
    }
}

/// 한 단을 위에서 아래로 채운다. 넘치면 다음 장의 같은 단으로 간다.
struct Column<'a> {
    ruler: &'a Ruler<'a>,
    x: f64,
    y: f64,
    page: usize,
    pages: Vec<Vec<Op>>,
}

/// 이어지는 장에서 본문이 시작하는 자리
const NEXT_TOP: f64 = 30.0;

impl Column<'_> {
    fn room(&mut self, height: f64) {
        if self.y + height > BOTTOM {
            self.page += 1;
            self.y = NEXT_TOP;
        }
        while self.pages.len() <= self.page {
            self.pages.push(Vec::new());
        }
    }

    fn put(&mut self, op: Op) {
        self.pages[self.page].push(op);
    }

    fn text(&mut self, x: f64, size: f64, bold: bool, gray: u8, text: impl Into<String>) {
        // 글자 밑줄은 줄 높이의 4분의 3쯤에 온다.
        let at = [self.x + x, self.y + LINE * 0.72];
        self.put(Op::Text {
            at,
            size,
            bold,
            gray,
            text: text.into(),
        });
    }

    fn right(&mut self, x: f64, size: f64, bold: bool, gray: u8, text: &str) {
        let width = self.ruler.width(text, size, bold);
        self.text(x - width, size, bold, gray, text);
    }

    fn rule(&mut self, gray: u8, width: f64) {
        let y = self.y;
        self.put(Op::Rule {
            from: [self.x, y],
            to: [self.x + COLUMN, y],
            gray,
            width,
        });
    }

    fn topic(&mut self, topic: &Topic) {
        // 제목만 장 끝에 남지 않게 한다.
        self.room(9.0 + 2.0 * LINE);
        self.text(0.0, 3.7, true, 0, topic.title.as_str());
        let left = COLUMN - self.ruler.width(&topic.title, 3.7, true) - 4.0;
        let note = self.ruler.cut(&topic.note, left, SMALL, false);
        self.right(COLUMN, SMALL, false, SOFT, &note);
        self.y += 5.6;
        self.rule(0, 0.3);
        self.y += 1.6;
        for (i, block) in topic.blocks.iter().enumerate() {
            if i > 0 && matches!(block, Block::Heading { .. }) {
                self.y += 2.5;
            }
            self.block(block);
        }
        self.y += 5.0;
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Facts { rows } => {
                for Fact {
                    label,
                    value,
                    strong,
                } in rows
                {
                    let ruler = self.ruler;
                    let label = ruler.cut(label, LABEL - 1.5, BODY, false);
                    let wrap = |line| ruler.wrap(line, COLUMN - LABEL, BODY, *strong);
                    let lines: Vec<_> = value.lines().flat_map(wrap).collect();
                    for (i, line) in lines.into_iter().enumerate() {
                        self.room(LINE);
                        if i == 0 {
                            self.text(0.0, BODY, false, SOFT, label.as_str());
                        }
                        self.text(LABEL, BODY, *strong, 0, line);
                        self.y += LINE;
                    }
                }
            }
            Block::Table {
                head,
                rows,
                foot,
                check,
            } => self.table(head, rows, foot, *check),
            Block::List { columns, items } => {
                let wide = COLUMN / (*columns).max(1) as f64;
                for row in items.chunks((*columns).max(1)) {
                    self.room(LINE);
                    for (i, item) in row.iter().enumerate() {
                        let item = self.ruler.cut(item, wide - 2.0, BODY, false);
                        self.text(wide * i as f64, BODY, false, 0, item);
                    }
                    self.y += LINE;
                }
            }
            Block::Heading { text } => {
                self.room(2.0 + 3.0 * LINE);
                for line in self.ruler.wrap(text, COLUMN, BODY, true) {
                    self.room(LINE);
                    self.text(0.0, BODY, true, 0, line);
                    self.y += LINE;
                }
            }
            Block::Note { text } => {
                for line in self.ruler.wrap(text, COLUMN, SMALL, false) {
                    self.room(4.0);
                    self.text(0.0, SMALL, false, SOFT, line);
                    self.y += 4.0;
                }
                self.y += 0.6;
            }
        }
    }

    fn table(&mut self, head: &[String], rows: &[Vec<String>], foot: &[String], check: bool) {
        const CHECK: f64 = 6.0;
        let ruler = self.ruler;
        let end = COLUMN - if check { CHECK } else { 0.0 };
        // 뒤에서부터 칸마다 오른쪽 끝
        let count = head.len();
        let mut ends = vec![end; count];
        for i in (1..count).rev() {
            let all = rows.iter().map(Vec::as_slice).chain([foot]);
            let cells = all.filter_map(|row| row.get(i));
            let widest = cells
                .map(|cell| ruler.width(cell, BODY, true))
                .chain([ruler.width(&head[i], SMALL, false)])
                .fold(0.0, f64::max);
            ends[i - 1] = ends[i] - widest - 4.0;
        }
        self.room(3.0 * LINE);
        for (i, cell) in head.iter().enumerate() {
            if i == 0 {
                self.text(0.0, SMALL, false, SOFT, cell.as_str());
            } else {
                self.right(ends[i], SMALL, false, SOFT, cell);
            }
        }
        self.y += LINE;
        let last = (!foot.is_empty()).then_some(foot);
        let all = rows.iter().map(|row| (row.as_slice(), false));
        for (row, bold) in all.chain(last.map(|row| (row, true))) {
            let name = row.first().map_or("", String::as_str);
            let lines = ruler.wrap(name, ends[0].max(10.0), BODY, bold);
            self.room(LINE * lines.len() as f64);
            self.rule(if bold { 0 } else { 205 }, if bold { 0.2 } else { 0.12 });
            for (i, cell) in row.iter().enumerate().skip(1).take(count.max(1) - 1) {
                self.right(ends[i], BODY, bold, 0, cell);
            }
            if check && !bold {
                self.put(Op::Tick {
                    at: [self.x + COLUMN - 3.0, self.y + 0.9],
                });
            }
            for line in lines {
                self.text(0.0, BODY, bold, 0, line);
                self.y += LINE;
            }
        }
        self.y += 1.4;
    }
}

/// 장마다 그릴 것.
fn lay_out(sheet: &Sheet, picture: Option<P>, ruler: &Ruler) -> Vec<Vec<Op>> {
    let wide = PAGE[0] - 2.0 * MARGIN;
    let mut y = 36.0;
    let mut first = Vec::new();
    let drawn = sheet.section.as_ref().map(|section| section.bounds().1);
    let fitted = picture.map(|[w, h]| {
        let fit = (PICTURE_ROOM[0] / w).min(PICTURE_ROOM[1] / h);
        [w * fit, h * fit]
    });
    // 납작한 기물이면 그만큼 낮은 자리만 쓴다.
    let tall = [drawn, fitted]
        .into_iter()
        .flatten()
        .map(|size| size[1])
        .fold(0.0, f64::max);
    let mut across = 0.0;
    if let Some(size) = drawn {
        first.push(Op::Section {
            at: [
                MARGIN + (SECTION_ROOM[0] - size[0]) / 2.0,
                y + (tall - size[1]) / 2.0,
            ],
        });
        first.push(Op::Text {
            at: [MARGIN, y + tall + 5.0],
            size: SMALL,
            bold: false,
            gray: SOFT,
            text: ruler.cut(&sheet.section_note, SECTION_ROOM[0], SMALL, false),
        });
        across = SECTION_ROOM[0] + 6.0;
    }
    if let Some(size) = fitted {
        first.push(Op::Picture {
            at: [
                MARGIN + across + (PICTURE_ROOM[0] - size[0]) / 2.0,
                y + (tall - size[1]) / 2.0,
            ],
            size,
        });
    }
    if tall > 0.0 {
        y += tall + 10.0;
    }

    let mut pages = vec![first];
    let mut columns = [0.0, COLUMN + GUTTER].map(|x| Column {
        ruler,
        x: MARGIN + x,
        y,
        page: 0,
        pages: vec![Vec::new()],
    });
    for (column, topics) in columns.iter_mut().zip(&sheet.columns) {
        topics.iter().for_each(|topic| column.topic(topic));
    }
    for topic in &sheet.rest {
        let [left, right] = &mut columns;
        let first = (left.page, left.y) <= (right.page, right.y);
        if first { left } else { right }.topic(topic);
    }
    let ends = columns.each_ref().map(|column| (column.page, column.y));
    for column in columns {
        for (n, ops) in column.pages.into_iter().enumerate() {
            if pages.len() <= n {
                pages.push(Vec::new());
            }
            pages[n].extend(ops);
        }
    }

    // 메모는 두 단 아래와 더 빈 단 가운데 넓은 쪽을 모두 쓴다. 둘 다 좁으면 새 장에 둔다.
    let last = pages.len() - 1;
    let [left, right] = [0, 1].map(|i| {
        let (page, y) = ends[i];
        if page == last {
            y
        } else {
            NEXT_TOP
        }
    });
    let emptier = if left <= right { 0.0 } else { COLUMN + GUTTER };
    let below = (MARGIN, left.max(right), wide);
    let beside = (MARGIN + emptier, left.min(right), COLUMN);
    let area = |(_, y, wide): (f64, f64, f64)| {
        if y + MEMO <= BOTTOM {
            (BOTTOM - y) * wide
        } else {
            0.0
        }
    };
    let (x, y, wide) = if area(below) > 0.0 && area(below) >= area(beside) {
        below
    } else if area(beside) > 0.0 {
        beside
    } else {
        pages.push(Vec::new());
        (MARGIN, NEXT_TOP, wide)
    };
    let memo = pages.last_mut().expect("한 장은 있다");
    memo.push(Op::Text {
        at: [x, y + 3.5],
        size: 3.7,
        bold: true,
        gray: 0,
        text: "메모".into(),
    });
    let mut line = y + 5.6;
    let mut gray = 0;
    while line <= BOTTOM + 0.1 {
        memo.push(Op::Rule {
            from: [x, line],
            to: [x + wide, line],
            gray,
            width: if gray == 0 { 0.3 } else { 0.12 },
        });
        gray = 170;
        line += 8.0;
    }

    let total = pages.len();
    for (n, ops) in pages.iter_mut().enumerate() {
        heading(ops, sheet, ruler, n);
        if total > 1 {
            let text = format!("{}/{total}쪽", n + 1);
            ops.push(Op::Text {
                at: [
                    PAGE[0] - MARGIN - ruler.width(&text, SMALL, false),
                    PAGE[1] - 9.0,
                ],
                size: SMALL,
                bold: false,
                gray: SOFT,
                text,
            });
        }
    }
    pages
}

fn heading(ops: &mut Vec<Op>, sheet: &Sheet, ruler: &Ruler, page: usize) {
    let end = PAGE[0] - MARGIN;
    let kind = "작업 지시서";
    let kind_width = ruler.width(kind, BODY, false);
    let (size, y) = if page == 0 { (7.0, 20.0) } else { (4.4, 18.0) };
    let mut text = |at: P, size: f64, bold: bool, gray: u8, text: String| {
        ops.push(Op::Text {
            at,
            size,
            bold,
            gray,
            text,
        })
    };
    let room = end - MARGIN - kind_width - 8.0;
    text(
        [MARGIN, y],
        size,
        true,
        0,
        ruler.cut(&sheet.title, room, size, true),
    );
    text([end - kind_width, y], BODY, false, SOFT, kind.into());
    let mut rule = y + 4.0;
    if page == 0 {
        let about = ruler.cut(&sheet.about.join("  ·  "), end - MARGIN, BODY, false);
        text([MARGIN, y + 6.5], BODY, false, SOFT, about);
        rule = y + 10.0;
    }
    ops.push(Op::Rule {
        from: [MARGIN, rule],
        to: [end, rule],
        gray: 0,
        width: 0.5,
    });
}

/// 그림과 그 크기(px).
struct Picture {
    data: Vec<u8>,
    image: Image,
    size: P,
}

fn picture_of(sheet: &Sheet) -> Result<Option<Picture>, IoError> {
    let Some(text) = &sheet.picture else {
        return Ok(None);
    };
    let broken = |_| IoError::Template("기물 그림을 읽지 못했습니다".into());
    let data = STANDARD.decode(text).map_err(|e| broken(e.to_string()))?;
    let image = Image::from_jpeg(data.clone().into(), true).map_err(broken)?;
    let (w, h) = image.size();
    Ok(Some(Picture {
        data,
        image,
        size: [w, h].map(f64::from),
    }))
}

/// 도면의 점을 종이의 자리로 옮긴다.
fn mover(drawing: &Drawing, at: P) -> impl Fn(P) -> P {
    let corner = drawing.bounds().0;
    move |p| [p[0] - corner[0] + at[0], p[1] - corner[1] + at[1]]
}

pub fn save_worksheet(path: &Path, sheets: &[Sheet]) -> Result<(), IoError> {
    write_atomic(path, &pdf(sheets)?)
}

fn pdf(sheets: &[Sheet]) -> Result<Vec<u8>, IoError> {
    let faces = Faces::get()?;
    let ruler = faces.ruler()?;
    let fonts = faces
        .fonts()
        .ok_or_else(|| IoError::Template("한글 글꼴을 읽지 못했습니다".into()))?;
    let mut document = krilla::Document::new();
    for sheet in sheets {
        let picture = picture_of(sheet)?;
        for ops in lay_out(sheet, picture.as_ref().map(|p| p.size), &ruler) {
            let [w, h] = PAGE.map(|v| v as f32 * PT_PER_MM);
            let settings = PageSettings::from_wh(w, h).expect("용지 크기는 0보다 크다");
            let mut page = document.start_page_with(settings);
            let mut surface = page.surface();
            // 이후 좌표는 모두 mm
            surface.push_transform(&Transform::from_scale(PT_PER_MM, PT_PER_MM));
            for op in &ops {
                draw(&mut surface, &fonts, sheet, picture.as_ref(), op);
            }
            surface.pop();
            surface.finish();
            page.finish();
        }
    }
    document
        .finish()
        .map_err(|e| IoError::Template(format!("PDF를 만들지 못했습니다: {e:?}")))
}

fn draw(
    surface: &mut Surface,
    fonts: &[Font; 2],
    sheet: &Sheet,
    picture: Option<&Picture>,
    op: &Op,
) {
    match op {
        Op::Text {
            at,
            size,
            bold,
            gray,
            text,
        } => {
            surface.set_stroke(None);
            surface.set_fill(Some(Fill {
                paint: rgb::Color::new(*gray, *gray, *gray).into(),
                opacity: NormalizedF32::ONE,
                rule: FillRule::NonZero,
            }));
            surface.draw_text(
                Point::from_xy(at[0] as f32, at[1] as f32),
                fonts[usize::from(*bold)].clone(),
                *size as f32,
                text,
                false,
                TextDirection::Auto,
            );
        }
        Op::Rule {
            from,
            to,
            gray,
            width,
        } => {
            set_line(surface, *gray, *width as f32, None);
            surface.draw_path(&polyline(&[*from, *to], false));
        }
        Op::Tick { at } => {
            set_line(surface, 110, 0.2, None);
            surface.draw_path(&rectangle(*at, [TICK; 2]));
        }
        Op::Picture { at, size } => {
            let Some(picture) = picture else { return };
            let Some(size) = Size::from_wh(size[0] as f32, size[1] as f32) else {
                return;
            };
            surface.push_transform(&Transform::from_translate(at[0] as f32, at[1] as f32));
            surface.draw_image(picture.image.clone(), size);
            surface.pop();
        }
        Op::Section { at } => {
            if let Some(drawing) = &sheet.section {
                draw_marks(surface, &fonts[0], drawing, mover(drawing, *at));
            }
        }
    }
}

const TICK: f64 = 3.0;

/// 장마다 하나씩, PDF와 똑같이 배치한 SVG.
pub fn worksheet_pages(sheets: &[Sheet]) -> Result<Vec<String>, IoError> {
    let ruler = Faces::get()?.ruler()?;
    let mut pages = Vec::new();
    for sheet in sheets {
        let picture = picture_of(sheet)?;
        for ops in lay_out(sheet, picture.as_ref().map(|p| p.size), &ruler) {
            pages.push(svg(&ops, sheet, picture.as_ref()));
        }
    }
    Ok(pages)
}

fn svg(ops: &[Op], sheet: &Sheet, picture: Option<&Picture>) -> String {
    let [w, h] = PAGE;
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}mm" height="{h}mm" font-family="'Apple SD Gothic Neo','Malgun Gothic','Noto Sans KR',sans-serif"><rect width="{w}" height="{h}" fill="#fff"/>"##
    );
    let text = |out: &mut String, [x, y]: P, size: f64, bold: bool, gray: u8, text: &str| {
        let weight = if bold { 600 } else { 400 };
        let _ = write!(
            out,
            r#"<text x="{x:.2}" y="{y:.2}" font-size="{size}" font-weight="{weight}" fill="rgb({gray},{gray},{gray})">{}</text>"#,
            escape(text)
        );
    };
    for op in ops {
        match op {
            Op::Text {
                at,
                size,
                bold,
                gray,
                text: words,
            } => text(&mut out, *at, *size, *bold, *gray, words),
            Op::Rule {
                from: [x, y],
                to: [u, v],
                gray,
                width,
            } => {
                let _ = write!(
                    out,
                    r#"<path d="M{x:.2},{y:.2}L{u:.2},{v:.2}" stroke="rgb({gray},{gray},{gray})" stroke-width="{width}"/>"#
                );
            }
            Op::Tick { at: [x, y] } => {
                let _ = write!(
                    out,
                    r##"<rect x="{x:.2}" y="{y:.2}" width="{TICK}" height="{TICK}" fill="none" stroke="#6e6e6e" stroke-width="0.2"/>"##
                );
            }
            Op::Picture {
                at: [x, y],
                size: [w, h],
            } => {
                if let Some(picture) = picture {
                    let _ = write!(
                        out,
                        r#"<image x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" href="data:image/jpeg;base64,{}"/>"#,
                        STANDARD.encode(&picture.data)
                    );
                }
            }
            Op::Section { at } => {
                let Some(drawing) = &sheet.section else {
                    continue;
                };
                let moved = mover(drawing, *at);
                for mark in &drawing.marks {
                    svg_mark(&mut out, mark, &moved, &text);
                }
            }
        }
    }
    out.push_str("</svg>");
    out
}

fn svg_mark(
    out: &mut String,
    mark: &Mark,
    moved: &impl Fn(P) -> P,
    text: &impl Fn(&mut String, P, f64, bool, u8, &str),
) {
    let mut shape = |tag: String, line: Line| {
        let (_, width, dash) = svg_style(line);
        let color = match line {
            Line::Thin | Line::Axis => "#6e6e6e",
            _ => "#000",
        };
        let _ = write!(
            out,
            r#"{tag} fill="none" stroke="{color}" stroke-width="{width}"{dash}/>"#
        );
    };
    match mark {
        Mark::Path {
            points,
            closed,
            line,
        } => {
            let list: Vec<_> = points
                .iter()
                .map(|&p| moved(p))
                .map(|[x, y]| format!("{x:.2},{y:.2}"))
                .collect();
            let tag = if *closed { "polygon" } else { "polyline" };
            shape(format!(r#"<{tag} points="{}""#, list.join(" ")), *line);
        }
        Mark::Circle {
            center,
            radius,
            line,
        } => {
            let [x, y] = moved(*center);
            shape(
                format!(r#"<circle cx="{x:.2}" cy="{y:.2}" r="{radius:.2}""#),
                *line,
            );
        }
        Mark::Text {
            at,
            text: words,
            align,
        } => {
            let [x, y] = moved(*at);
            let x = align.start(x, Drawing::text_width(words));
            text(out, [x, y], Drawing::TEXT_MM, false, 0, words);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceramic_geometry::Align;

    fn facts(count: usize) -> Block {
        let fact = |i| Fact {
            label: format!("이름 {i}"),
            value: "12.0 × 34.0 mm".into(),
            strong: i == 0,
        };
        Block::Facts {
            rows: (0..count).map(fact).collect(),
        }
    }

    fn sheet(left: Vec<Block>, right: Vec<Block>) -> Sheet {
        let topic = |blocks: Vec<Block>| {
            vec![Topic {
                title: "치수".into(),
                note: "mm".into(),
                blocks,
            }]
        };
        Sheet {
            title: "컵 <1>".into(),
            about: vec!["작가".into(), "2026-12-31".into()],
            columns: [topic(left), topic(right)],
            ..Default::default()
        }
    }

    fn table(rows: usize) -> Block {
        let row = |i| vec![format!("원료 {i}"), "25.00".into(), "250.0".into()];
        Block::Table {
            head: ["원료", "%", "g"].map(String::from).into(),
            rows: (0..rows).map(row).collect(),
            foot: ["합계", "100", "1000"].map(String::from).into(),
            check: true,
        }
    }

    /// 모든 글자가 종이 안에, 자기 단 안에 있는지 본다.
    fn check(pages: &[Vec<Op>], ruler: &Ruler) {
        for op in pages.iter().flatten() {
            if let Op::Text {
                at,
                size,
                bold,
                text,
                ..
            } = op
            {
                let end = at[0] + ruler.width(text, *size, *bold);
                assert!(
                    at[0] >= MARGIN - 0.01 && end <= PAGE[0] - MARGIN + 0.01,
                    "{op:?}"
                );
                assert!(at[1] < PAGE[1] - 8.0, "{op:?}");
                if at[1] > 36.0 && at[0] < MARGIN + COLUMN {
                    assert!(end <= MARGIN + COLUMN + 0.01, "{op:?}");
                }
            }
        }
    }

    fn words(ops: &[Op]) -> Vec<&str> {
        ops.iter()
            .filter_map(|op| match op {
                Op::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_short_sheet_fits_on_one_page_with_a_memo() {
        let ruler = Faces::get().unwrap().ruler().unwrap();
        let pages = lay_out(&sheet(vec![facts(6)], vec![table(8)]), None, &ruler);
        check(&pages, &ruler);
        assert_eq!(pages.len(), 1);
        assert!(words(&pages[0]).contains(&"메모"));
        let ticks = pages[0].iter().filter(|op| matches!(op, Op::Tick { .. }));
        assert_eq!(ticks.count(), 8, "합계에는 표시할 네모가 없다");
    }

    #[test]
    fn long_columns_continue_on_the_next_page_without_losing_rows() {
        let ruler = Faces::get().unwrap().ruler().unwrap();
        let items = (0..200).map(|i| format!("줄 {i}")).collect();
        let list = Block::List { columns: 3, items };
        let pages = lay_out(&sheet(vec![facts(3), list], vec![table(60)]), None, &ruler);
        check(&pages, &ruler);
        assert!(pages.len() >= 2);
        let all: Vec<_> = pages.iter().flat_map(|ops| words(ops)).collect();
        for wanted in ["줄 0", "줄 199", "원료 59", "합계"] {
            assert_eq!(all.iter().filter(|text| **text == wanted).count(), 1);
        }
        assert!(all.contains(&"2/2쪽") || all.contains(&"3/3쪽"));
    }

    #[test]
    fn long_words_are_wrapped_or_cut_inside_the_column() {
        let ruler = Faces::get().unwrap().ruler().unwrap();
        let long = "가나다라마바사아자차카타파하".repeat(8);
        let mut sheet = sheet(
            vec![
                Block::Facts {
                    rows: vec![Fact {
                        label: long.clone(),
                        value: long.clone(),
                        strong: true,
                    }],
                },
                Block::Note { text: long.clone() },
                Block::Heading { text: long.clone() },
            ],
            vec![Block::Table {
                head: vec!["원료".into(), "g".into()],
                rows: vec![vec![long.clone(), "10".into()]],
                foot: Vec::new(),
                check: true,
            }],
        );
        sheet.title = long.clone();
        sheet.about = vec![long];
        check(&lay_out(&sheet, None, &ruler), &ruler);
    }

    #[test]
    fn preview_and_pdf_are_made_from_the_same_pages() {
        let mut one = sheet(vec![facts(4)], vec![table(3)]);
        let mut drawing = Drawing::default();
        drawing.dimension([0.0, 0.0], [40.0, 0.0], Align::Middle, "너비 40.0");
        one.section = Some(drawing);
        let pages = worksheet_pages(&[one.clone(), one.clone()]).unwrap();
        assert_eq!(pages.len(), 2);
        assert!(pages[0].contains("컵 &lt;1&gt;") && pages[0].contains("너비 40.0"));
        let made = pdf(&[one]).unwrap();
        assert!(made.starts_with(b"%PDF"));
    }

    #[test]
    fn the_rest_goes_under_the_shorter_column() {
        let ruler = Faces::get().unwrap().ruler().unwrap();
        for (left, right, x) in [(9, 3, MARGIN + COLUMN + GUTTER), (3, 9, MARGIN)] {
            let mut sheet = sheet(vec![facts(left)], vec![facts(right)]);
            sheet.rest = vec![Topic {
                title: "소성".into(),
                note: String::new(),
                blocks: vec![facts(2)],
            }];
            let pages = lay_out(&sheet, None, &ruler);
            let at = pages[0].iter().find_map(|op| match op {
                Op::Text { at, text, .. } if text == "소성" => Some(at[0]),
                _ => None,
            });
            assert_eq!(at, Some(x));
        }
    }

    #[test]
    fn memo_moves_beside_a_long_column_instead_of_a_new_page() {
        let ruler = Faces::get().unwrap().ruler().unwrap();
        let pages = lay_out(&sheet(vec![facts(4)], vec![facts(44)]), None, &ruler);
        assert_eq!(pages.len(), 1);
        assert!(words(&pages[0]).contains(&"메모"));
    }

    #[test]
    fn a_broken_picture_is_refused() {
        let mut one = sheet(Vec::new(), Vec::new());
        one.picture = Some("AAAA".into());
        assert!(worksheet_pages(&[one]).is_err());
    }
}
