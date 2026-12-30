//! Makes the pages of the measurement: a clean PDF file, and a scan of an old copy.

use std::path::Path;
use std::sync::{Arc, mpsc};

use presswork_lift::{Form, code};
use presswork_ocr::{Area, PageImage, PageText, PdfReader, Word};
use presswork_typst::{ExportSettings, Fonts, Format, World, compile, export};

use crate::Result;
use crate::tables::Sample;

/// 200 dots per inch, as in many scans.
const SCAN_SCALE: f32 = 200.0 / 72.0;
const TURN: f32 = 0.009;
const PAPER: f32 = 226.0;
const INK: f32 = 58.0;

pub(crate) struct Page {
    pub(crate) picture: PageImage,
    pub(crate) lines: Vec<Vec<Word>>,
    pub(crate) text: String,
}

pub(crate) fn pages(fonts: &Arc<Fonts>, sample: &Sample) -> Result<(Page, Page)> {
    let form = Form {
        lines: true,
        ..Form::default()
    };
    let source = format!(
        "#set page(width: 400pt, height: auto, margin: 18pt)\n{}\n{}",
        sample.design,
        code(&sample.content, &form)
    );
    let mut world = World::new(Arc::clone(fonts), None);
    world.set_text(Path::new("main.typ"), &source);
    let compiled = compile(&world);
    let Some(document) = compiled.document else {
        return Err(format!("{}: {:?}", sample.name, compiled.diagnostics).into());
    };
    let settings = ExportSettings {
        print_profile: None,
        format: Format::Pdf,
        standards: Vec::new(),
        pixel_per_pt: 1.0,
        date: None,
        pages: None,
    };
    let file = export(&document, &settings)?;
    let reader = PdfReader::open(file.into_iter().next().ok_or("no file")?)?;
    let (width, height) = *reader.sizes().first().ok_or("no page")?;
    let area = Area {
        x: 0.0,
        y: 0.0,
        width,
        height,
    };
    let text = text(&reader)?;
    let clean = Page {
        picture: image(&reader, presswork_lift::scale(area))?,
        lines: text.lines_in(area),
        text: text.columns_in(area),
    };
    let scan = Page {
        picture: worn(&image(&reader, SCAN_SCALE)?),
        lines: Vec::new(),
        text: String::new(),
    };
    Ok((clean, scan))
}

fn image(reader: &PdfReader, scale: f32) -> Result<PageImage> {
    let (sender, receiver) = mpsc::channel();
    reader.image(0, scale, move |image| {
        let _ = sender.send(image);
    });
    Ok(receiver.recv()?)
}

fn text(reader: &PdfReader) -> Result<PageText> {
    let (sender, receiver) = mpsc::channel();
    reader.text(0, move |text| {
        let _ = sender.send(text);
    });
    Ok(receiver.recv()?)
}

/// Turns the page a little, makes the ink run, and adds spots. Each run gives the same picture.
fn worn(page: &PageImage) -> PageImage {
    let (width, height) = (page.width, page.height);
    let (middle_x, middle_y) = (number(width) / 2.0, number(height) / 2.0);
    let mut noise = Noise(0x9E37_79B9);
    let mut rgba = Vec::with_capacity(page.rgba.len());
    for y in 0..height {
        for x in 0..width {
            let (from_x, from_y) = (number(x) - middle_x, number(y) - middle_y);
            let source_x = from_x - TURN * from_y + middle_x;
            let source_y = from_y + TURN * from_x + middle_y;
            let light = blurred(page, source_x, source_y);
            let shade = 14.0 * (number(x) / number(width));
            let grain = 26.0 * (noise.next() - 0.5);
            let spot = if noise.next() > 0.9985 { 90.0 } else { 0.0 };
            let value = INK + (PAPER - INK) * light - shade + grain - spot;
            let value = byte(value);
            rgba.extend([value, value, value, 255]);
        }
    }
    PageImage {
        width,
        height,
        rgba,
    }
}

/// The light around a point, from 0 for ink to 1 for paper.
fn blurred(page: &PageImage, x: f32, y: f32) -> f32 {
    let mut sum = 0.0;
    for (across, down) in [(0.0, 0.0), (0.9, 0.0), (-0.9, 0.0), (0.0, 0.9), (0.0, -0.9)] {
        sum += light(page, x + across, y + down);
    }
    sum / 5.0
}

fn light(page: &PageImage, x: f32, y: f32) -> f32 {
    let place = |value: f32, size: u32| (0..size).nth(whole(value)?);
    let (Some(x), Some(y)) = (place(x, page.width), place(y, page.height)) else {
        return 1.0;
    };
    let start = 4 * (u64::from(y) * u64::from(page.width) + u64::from(x));
    let pixel = usize::try_from(start).ok().and_then(|at| page.rgba.get(at));
    f32::from(pixel.copied().unwrap_or(u8::MAX)) / 255.0
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a negative number is not in the picture, and all others are small"
)]
fn whole(value: f32) -> Option<usize> {
    (value >= 0.0).then_some(value as usize)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is in the range of a byte"
)]
fn byte(value: f32) -> u8 {
    value.clamp(0.0, 255.0) as u8
}

fn number(value: u32) -> f32 {
    u16::try_from(value).map_or(f32::from(u16::MAX), f32::from)
}

/// Numbers from 0 to 1 that look random.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        number(self.0 >> 16) / f32::from(u16::MAX)
    }
}
