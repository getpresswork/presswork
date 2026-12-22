use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pasted {
    File(PathBuf),
    Image(Arc<[u8]>),
}

pub(crate) fn read() -> Option<Pasted> {
    let mut clipboard = arboard::Clipboard::new()
        .inspect_err(|error| tracing::warn!(%error, "The clipboard did not open"))
        .ok()?;
    let file = clipboard
        .get()
        .file_list()
        .ok()
        .and_then(|files| files.into_iter().next());
    if let Some(file) = file {
        return Some(Pasted::File(file));
    }
    let image = clipboard.get_image().ok()?;
    let file = png_file(image.width, image.height, &image.bytes)?;
    Some(Pasted::Image(file.into()))
}

fn png_file(width: usize, height: usize, pixels: &[u8]) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut file,
        u32::try_from(width).ok()?,
        u32::try_from(height).ok()?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let written = encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(pixels));
    match written {
        Ok(()) => Some(file),
        Err(error) => {
            tracing::warn!(%error, "The image of the clipboard was not kept");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pixels_of_the_clipboard_become_a_png_file() {
        let pixels = [255, 0, 0, 255, 0, 0, 255, 128];

        let file = png_file(2, 1, &pixels).unwrap();

        let mut reader = png::Decoder::new(std::io::Cursor::new(file))
            .read_info()
            .unwrap();
        let mut found = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut found).unwrap();
        assert_eq!((frame.width, frame.height), (2, 1));
        assert_eq!(found, pixels);
    }

    #[test]
    fn pixels_that_do_not_fill_the_image_give_no_file() {
        assert_eq!(png_file(2, 2, &[0; 4]), None);
        assert_eq!(png_file(0, 0, &[]), None);
    }
}
