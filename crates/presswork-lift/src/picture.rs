use presswork_ocr::{Area, PageImage};

/// 288 dots per inch, so that small raised figures stay clear.
const LARGEST_SCALE: f32 = 4.0;
/// The API makes a picture with a longer side smaller.
const LONGEST_SIDE: f32 = 2_560.0;
/// The API counts one token for each square of this size, and makes a picture with more tokens
/// smaller.
const TOKEN_SIDE: f32 = 28.0;
const MOST_TOKENS: f32 = 4_600.0;

#[derive(Debug, thiserror::Error)]
pub enum PictureError {
    #[error("the area has no pixels")]
    Empty,
    #[error("the picture was not written: {0}")]
    Write(#[from] png::EncodingError),
}

/// The number of pixels for one point, at which the picture of the area is clear and not too
/// large.
#[must_use]
pub fn scale(area: Area) -> f32 {
    let longest = area.width.max(area.height).max(1.0);
    let surface = (area.width * area.height).max(1.0);
    LARGEST_SCALE
        .min(LONGEST_SIDE / longest)
        .min((MOST_TOKENS * TOKEN_SIDE * TOKEN_SIDE / surface).sqrt())
}

/// Cuts the area out of the image of its page, which has this number of pixels for one point.
#[must_use]
pub fn cut(page: &PageImage, scale: f32, area: Area) -> PageImage {
    let left = pixels(area.x * scale).min(page.width);
    let top = pixels(area.y * scale).min(page.height);
    let width = pixels(area.width * scale).min(page.width - left);
    let height = pixels(area.height * scale).min(page.height - top);
    let row = |y: u32| {
        let start = 4 * (index(y) * index(page.width) + index(left));
        page.rgba.get(start..start + 4 * index(width))
    };
    let rgba = (top..top + height)
        .filter_map(row)
        .flatten()
        .copied()
        .collect();
    PageImage {
        width,
        height,
        rgba,
    }
}

/// Writes the picture as a PNG file in shades of gray, which is small.
pub fn png(picture: &PageImage) -> Result<Vec<u8>, PictureError> {
    if picture.rgba.is_empty() {
        return Err(PictureError::Empty);
    }
    let gray: Vec<u8> = picture
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[red, green, blue, _]| shade(red, green, blue))
        .collect();
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, picture.width, picture.height);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&gray)?;
    Ok(file)
}

fn shade(red: u8, green: u8, blue: u8) -> u8 {
    let sum = 299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue);
    u8::try_from(sum / 1000).unwrap_or(u8::MAX)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a side of a page has fewer pixels than u32 can count"
)]
fn pixels(length: f32) -> u32 {
    length.max(0.0).round() as u32
}

fn index(pixel: u32) -> usize {
    usize::try_from(pixel).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    fn tokens(area: Area) -> f32 {
        let scale = scale(area);
        (area.width * scale / TOKEN_SIDE).ceil() * (area.height * scale / TOKEN_SIDE).ceil()
    }

    #[test]
    fn a_picture_is_as_clear_as_the_api_can_see_it() {
        assert!((scale(area(0.0, 0.0, 300.0, 200.0)) - LARGEST_SCALE).abs() < 1e-6);
        for area in [
            area(0.0, 0.0, 595.0, 842.0),
            area(0.0, 0.0, 842.0, 595.0),
            area(0.0, 0.0, 1_200.0, 90.0),
            area(0.0, 0.0, 400.0, 420.0),
        ] {
            let scale = scale(area);
            assert!(area.width.max(area.height) * scale <= LONGEST_SIDE + 1.0);
            assert!(tokens(area) <= 4_784.0, "{area:?}: {}", tokens(area));
            assert!(scale > 2.0, "{area:?}: {scale}");
        }
    }

    #[test]
    fn a_picture_has_the_pixels_of_its_area() {
        let rgba = (0..12).flat_map(|pixel| [pixel, 0, 0, 255]).collect();
        let page = PageImage {
            width: 4,
            height: 3,
            rgba,
        };

        let picture = cut(&page, 2.0, area(0.5, 0.5, 1.0, 9.0));

        assert_eq!((picture.width, picture.height), (2, 2));
        let red: Vec<u8> = picture.rgba.iter().step_by(4).copied().collect();
        assert_eq!(red, [5, 6, 9, 10]);
        assert_eq!(cut(&page, 2.0, area(9.0, 0.0, 1.0, 1.0)).width, 0);
    }

    #[test]
    fn the_file_of_a_picture_is_gray() {
        let picture = PageImage {
            width: 2,
            height: 1,
            rgba: vec![255, 255, 255, 255, 255, 0, 0, 255],
        };

        let file = png(&picture).unwrap();

        let mut reader = png::Decoder::new(std::io::Cursor::new(&file))
            .read_info()
            .unwrap();
        let mut gray = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut gray).unwrap();
        assert_eq!((info.width, info.height), (2, 1));
        assert_eq!(info.color_type, png::ColorType::Grayscale);
        assert_eq!(gray, [255, 76]);
        let empty = PageImage {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
        assert!(matches!(png(&empty), Err(PictureError::Empty)));
    }
}
