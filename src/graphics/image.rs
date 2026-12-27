// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One image of a context entry. It is decoded when it is made, encoded
//! for the terminal's graphics protocol whenever it is laid out at another
//! size, and drawn as encoded. A picture that cannot be decoded never
//! becomes an [`Image`]; one that cannot be encoded draws nothing.
//!
//! Between encodings an image keeps its file as it was read, compressed
//! in its own format, rather than the decoded picture, which takes four
//! bytes a pixel: 144 MB for one of 6000×6000. A new size of the image
//! in cells decodes it again. What shows stays what was read first, also
//! when the file changes on disk.

use std::io::Cursor;

use ::image::{DynamicImage, ImageFormat, ImageReader, ImageResult};
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::widgets::Widget;
use ratatui_image::errors::Errors;
use ratatui_image::protocol::Protocol as Encoded;
use ratatui_image::protocol::halfblocks::Halfblocks;
use ratatui_image::protocol::iterm2::Iterm2;
use ratatui_image::protocol::kitty::{Kitty, KittyOptions};
use ratatui_image::protocol::sixel::Sixel;
use ratatui_image::{FilterType, FontSize, Resize};

use super::kitty::HeldId;
use super::placeholders::PlacedImage;
use super::{CellSize, Images, Protocol};

/// One image file, as read, and encoded for the size it was last laid out
/// at.
pub struct Image {
    images: Images,
    state: State,
}

enum State {
    /// The file as read; the decoded picture until its first encoding;
    /// the encoding once it was laid out.
    Ready {
        read: Read,
        picture: Option<DynamicImage>,
        encoding: Option<Encoding>,
    },
    /// An encoding failed. The image draws nothing from then on, where
    /// encoding again at every size would log the same error each time.
    Failed,
}

/// The bytes of an image file as asqr read them, the format they were
/// first decoded in and the picture's width and height in pixels. The
/// format is kept, as a file without a signature, such as TGA, was told
/// by the extension of a path the bytes no longer have. The pixel size
/// tells the cells the picture takes at a new size without decoding it.
pub(super) struct Read {
    pub(super) bytes: Vec<u8>,
    pub(super) format: ImageFormat,
    pub(super) pixels: (u32, u32),
}

impl Read {
    fn decode(&self) -> ImageResult<DynamicImage> {
        ImageReader::with_format(Cursor::new(&self.bytes), self.format).decode()
    }
}

/// The picture encoded for one size, and under the Kitty protocol the id
/// the terminal keeps it under. The id's drop hands it on for deleting,
/// so the image's holder decides when the terminal lets go of it, and a
/// drawn image names it to the screen that mends it.
struct Encoding {
    encoded: Encoded,
    kitty_id: Option<HeldId>,
}

/// The filter asqr scales a picture with, to its cells or, under the Kitty
/// protocol, to their pixels divided by the divisor: each pixel of the
/// result mixes the pixels it covers, where the nearest pixel alone would
/// drop thin lines and text.
const SCALING: FilterType = FilterType::Triangle;

impl Image {
    /// The image `read`, decoded already into `picture`, to be encoded by
    /// `images` once it is laid out.
    pub(super) fn new(images: &Images, read: Read, picture: DynamicImage) -> Image {
        Image {
            images: images.clone(),
            state: State::Ready {
                read,
                picture: Some(picture),
                encoding: None,
            },
        }
    }

    /// Encodes the picture for an area of `available` cells, unless its
    /// encoding has the size it takes there already. With `enlarge`, the
    /// picture is scaled to fill the area as far as its proportions
    /// allow; without, it keeps its natural size and only shrinks when it
    /// does not fit.
    ///
    /// Under the Kitty protocol the picture fills its cells at their pixels
    /// divided by the largest common divisor of the cell's width and height
    /// that its enlargement allows, and the terminal enlarges it by that
    /// divisor into the same cells. Each cell gets whole pixels of the
    /// picture; enlarged with a fractional number per cell, Ghostty drew
    /// seams at cell boundaries (ADR 80).
    ///
    /// Under the Kitty protocol each encoding goes out under a new id.
    /// Ghostty deletes an image when a new transmission under its id
    /// begins, and shows it blank until that ends; under a new id the old
    /// copy stays untouched while the new one comes in, and the old id
    /// goes for deleting after the frame (ADR 42).
    ///
    /// The picture decoded when the image was made serves the first
    /// encoding; every later one decodes the file as read again. An area
    /// in which the picture takes the cells it has already decodes
    /// nothing.
    pub fn lay_out(&mut self, available: Size, enlarge: bool) {
        let State::Ready {
            read,
            picture,
            encoding,
        } = &mut self.state
        else {
            return;
        };
        if available.width == 0 || available.height == 0 {
            return;
        }
        let graphics = self.images.graphics;
        let font = FontSize::new(graphics.cell.width, graphics.cell.height);
        let size = cells_for(read.pixels, font, available, enlarge);
        if encoding
            .as_ref()
            .is_some_and(|encoding| encoding.encoded.size() == size)
        {
            return;
        }
        let picture = match picture.take().map_or_else(|| read.decode(), Ok) {
            Ok(picture) => picture,
            Err(error) => {
                tracing::warn!(%error, "could not decode an image again; it stays empty");
                self.state = State::Failed;
                return;
            }
        };
        let resize = if enlarge {
            Resize::Scale(Some(SCALING))
        } else {
            Resize::Fit(Some(SCALING))
        };
        // The cell size the picture is scaled for: a Kitty image fills
        // cells as many times smaller as its divisor, while its placement
        // names the cells in `size`, which the terminal enlarges it into.
        let scaled_for = match graphics.protocol {
            Protocol::Kitty => {
                let divisor = cell_divisor(graphics.cell, read.pixels, size);
                FontSize::new(font.width / divisor, font.height / divisor)
            }
            Protocol::HalfBlocks | Protocol::Sixel | Protocol::Iterm2 => font,
        };
        let resized = resize.resize(&picture, scaled_for, size, None);
        drop(picture);
        let encoded = encode(&self.images, resized, size);
        self.settle(encoded);
    }

    /// Keeps a new encoding, or on a failure logs it and lets the picture
    /// go. Either way the encoding before goes, and with it its Kitty id.
    fn settle(&mut self, encoded: Result<Encoding, Errors>) {
        match (encoded, &mut self.state) {
            (Ok(new), State::Ready { encoding, .. }) => *encoding = Some(new),
            (Err(error), _) => {
                tracing::warn!(%error, "could not encode an image; it stays empty");
                self.state = State::Failed;
            }
            (Ok(_), State::Failed) => {}
        }
    }

    /// The cells the image takes as last laid out; `None` before its first
    /// encoding and once an encoding failed, when it draws nothing.
    pub fn size(&self) -> Option<Size> {
        match &self.state {
            State::Ready {
                encoding: Some(encoding),
                ..
            } => Some(encoding.encoded.size()),
            State::Ready { encoding: None, .. } | State::Failed => None,
        }
    }

    /// Lets the encoding go while nothing shows the image, and with it a
    /// Kitty id, which goes for deleting after the frame (ADR 42). The
    /// next lay-out encodes it again from the file as read.
    pub fn release(&mut self) {
        if let State::Ready { encoding, .. } = &mut self.state {
            *encoding = None;
        }
    }

    /// An image whose encoding failed, which draws nothing, for viewers
    /// to be tested with one; no decodable file fails to encode on demand.
    #[cfg(test)]
    pub(crate) fn failed(images: &Images) -> Image {
        Image {
            images: images.clone(),
            state: State::Failed,
        }
    }

    /// Whether the image holds a decoded picture.
    #[cfg(test)]
    pub(crate) fn holds_picture(&self) -> bool {
        matches!(
            self.state,
            State::Ready {
                picture: Some(_),
                ..
            }
        )
    }

    /// Draws the image as it was last laid out into `area` of `buf`, which
    /// has the size it was laid out for. Under the Kitty protocol it says
    /// where it was drawn, for the screen to mend once everything over it
    /// is drawn too (ADR 48).
    pub fn draw(&self, area: Rect, buf: &mut Buffer) -> Option<PlacedImage> {
        let State::Ready {
            encoding: Some(encoding),
            ..
        } = &self.state
        else {
            return None;
        };
        ratatui_image::Image::new(&encoding.encoded).render(area, buf);
        let kitty_id = encoding.kitty_id.as_ref()?;
        Some(PlacedImage::read(
            buf,
            area,
            encoding.encoded.size(),
            kitty_id.id,
        ))
    }
}

/// The cells a picture of `pixels` (width, height) takes in `available`
/// cells of `font`: scaled to fill them as far as its proportions allow
/// with `enlarge`, else at its natural size and shrunk only where it does
/// not fit. This is `Resize::size_for` of ratatui-image 13.0.0-rc.4 for
/// `Scale` and `Fit`, which takes a decoded picture only for its width
/// and height; computed from the pixel size kept at the first decoding,
/// it tells whether a new area needs a new encoding before anything is
/// decoded.
fn cells_for(pixels: (u32, u32), font: FontSize, available: Size, enlarge: bool) -> Size {
    let (width, height) = pixels;
    let room_width = u32::from(available.width) * u32::from(font.width);
    let room_height = u32::from(available.height) * u32::from(font.height);
    let (width_px, height_px) = if enlarge {
        fit_area_proportionally(width, height, room_width, room_height)
    } else {
        fit_area_proportionally(
            width,
            height,
            room_width.min(width),
            room_height.min(height),
        )
    };
    // ratatui-image's `round_pixel_size_to_cells`, whose cast saturates a
    // side past `u16::MAX` cells.
    Size::new(
        (width_px as f32 / f32::from(font.width)).ceil() as u16,
        (height_px as f32 / f32::from(font.height)).ceil() as u16,
    )
}

/// The divisor of the cell's pixels that a Kitty image of `picture`
/// (width, height) pixels in `cells` is scaled for (ADR 80): the largest
/// divisor above 1 of the greatest common divisor of the cell's width and
/// height that the picture's enlargement into its cells reaches on both
/// sides, else 1. Each cell then holds whole pixels of the picture, and
/// the divisor never sends it with fewer pixels than it has. With cells
/// of 15×39 it is 3 for a picture enlarged 3 times or more.
fn cell_divisor(cell: CellSize, picture: (u32, u32), cells: Size) -> u16 {
    let room_width = u64::from(cells.width) * u64::from(cell.width);
    let room_height = u64::from(cells.height) * u64::from(cell.height);
    let (width, height) = (u64::from(picture.0), u64::from(picture.1));
    let common = greatest_common_divisor(cell.width, cell.height);
    (2..=common)
        .rev()
        .filter(|divisor| common.is_multiple_of(*divisor))
        .find(|&divisor| {
            u64::from(divisor) * width <= room_width && u64::from(divisor) * height <= room_height
        })
        .unwrap_or(1)
}

fn greatest_common_divisor(mut a: u16, mut b: u16) -> u16 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// The size of a picture of `width`×`height` pixels scaled to fit inside
/// `room_width`×`room_height`, its proportions kept: ratatui-image's
/// `fit_area_proportionally`, which it took from the `image` crate.
fn fit_area_proportionally(
    width: u32,
    height: u32,
    room_width: u32,
    room_height: u32,
) -> (u32, u32) {
    let ratio = f64::min(
        f64::from(room_width) / f64::from(width),
        f64::from(room_height) / f64::from(height),
    );
    let fitted_width = ((f64::from(width) * ratio).round() as u64).max(1);
    let fitted_height = ((f64::from(height) * ratio).round() as u64).max(1);
    if fitted_width > u64::from(u16::MAX) {
        let ratio = f64::from(u16::MAX) / f64::from(width);
        (
            u32::MAX,
            ((f64::from(height) * ratio).round() as u32).max(1),
        )
    } else if fitted_height > u64::from(u16::MAX) {
        let ratio = f64::from(u16::MAX) / f64::from(height);
        (((f64::from(width) * ratio).round() as u32).max(1), u32::MAX)
    } else {
        (fitted_width as u32, fitted_height as u32)
    }
}

/// `resized`, which fills `size` cells, under the Kitty protocol at their
/// pixels divided by the divisor ([`cell_divisor`]), encoded for the
/// protocol `images` makes images for. One function builds every protocol,
/// and under the Kitty protocol under a new id from the run's book.
///
/// It passes what `Picker::new_protocol` passes (ratatui-image
/// 13.0.0-rc.4 `picker.rs`, `new_protocol_raw`) but for the Kitty id,
/// shared memory and the cursor after a Sixel image: the tmux wrapping,
/// and compression only where the terminal said it inflates `o=z`. Shared
/// memory stays off, and asqr's query does not ask for it: it works only
/// with a terminal on the same machine, and every transmission leaves an
/// object behind for the terminal to unlink. `Sixel::new` saves and
/// restores the cursor around an image one column wide, which works in
/// every terminal. Without a background colour, a picture is padded with
/// transparent pixels.
fn encode(images: &Images, resized: DynamicImage, size: Size) -> Result<Encoding, Errors> {
    let graphics = images.graphics;
    let tmux = graphics.tmux_wrapped;
    let encoded = match graphics.protocol {
        Protocol::HalfBlocks => Encoded::Halfblocks(Halfblocks::new(resized, size)?),
        Protocol::Sixel => Encoded::Sixel(Sixel::new(resized, size, tmux)?),
        Protocol::Iterm2 => Encoded::ITerm2(Iterm2::new(resized, size, tmux)?),
        Protocol::Kitty => {
            let kitty_id = HeldId::issued(&images.book);
            let mut options = KittyOptions::default();
            options.is_tmux = tmux;
            options.compress = graphics.kitty_compression;
            let kitty = Kitty::new(resized, size, kitty_id.id, options);
            return with_kitty_id(kitty, kitty_id);
        }
    };
    Ok(Encoding {
        encoded,
        kitty_id: None,
    })
}

/// The Kitty encoding `kitty` under `kitty_id`. An encoding that failed
/// never went out, so its id goes back without a delete.
fn with_kitty_id(kitty: Result<Kitty, Errors>, kitty_id: HeldId) -> Result<Encoding, Errors> {
    match kitty {
        Ok(kitty) => Ok(Encoding {
            encoded: Encoded::Kitty(kitty),
            kitty_id: Some(kitty_id),
        }),
        Err(error) => {
            kitty_id.forget();
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;

    use ratatui_image::picker::{Capability, Picker, ProtocolType};

    use super::super::testing::{self, placeholder_cells, sent_key, sent_size, transmission};
    use super::super::{CellSize, Graphics};
    use super::*;

    /// Why the file at `path` does not decode, or `None` when it does.
    fn refused(path: &str) -> Option<String> {
        let bytes = fs::read(path).expect("the test file is readable");
        Images::half_blocks()
            .decode(bytes, path)
            .err()
            .map(|error| error.to_string())
    }

    /// A PNG, as the bytes of a file.
    fn png_bytes() -> Vec<u8> {
        let mut bytes = Vec::new();
        ::image::RgbImage::new(1, 1)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .expect("PNG is encodable into memory");
        bytes
    }

    /// No signature in the bytes and an extension no format knows: the
    /// error names the extension, so the asker can tell what to rename.
    #[test]
    fn a_file_with_an_unknown_extension_and_no_signature_names_the_extension() {
        let directory = tempfile::tempdir().expect("temporary directory is creatable");
        let path = directory.path().join("dot.xyzzy");
        fs::write(&path, b"no picture in here").expect("file is writable");

        let reason = refused(path.to_str().expect("a UTF-8 path")).expect("refused");

        assert!(reason.contains("xyzzy"), "{reason}");
    }

    /// A signature decides before the extension is asked, whatever format
    /// the extension names.
    #[test]
    fn the_signature_of_a_file_wins_over_its_extension() {
        let directory = tempfile::tempdir().expect("temporary directory is creatable");
        for name in ["picture.jpg", "picture.xyzzy", "picture"] {
            let path = directory.path().join(name);
            fs::write(&path, png_bytes()).expect("file is writable");

            let reason = refused(path.to_str().expect("a UTF-8 path"));

            assert_eq!(reason, None, "{name}");
        }
    }

    #[test]
    fn a_file_that_is_no_image_says_why() {
        let directory = tempfile::tempdir().expect("temporary directory is creatable");
        let path = directory.path().join("notes.png");
        fs::write(&path, b"no picture in here").expect("file is writable");

        let reason = refused(path.to_str().expect("a UTF-8 path")).expect("refused");

        assert!(!reason.is_empty());
    }

    #[test]
    fn a_regular_image_file_loads() {
        let directory = tempfile::tempdir().expect("temporary directory is creatable");
        let path = directory.path().join("dot.png");
        ::image::RgbImage::from_pixel(2, 2, ::image::Rgb([255, 0, 0]))
            .save(&path)
            .expect("image written");

        assert_eq!(refused(path.to_str().expect("a UTF-8 path")), None);
    }

    /// `image` laid out for `area` and drawn into a buffer of that area.
    fn drawn(image: &mut Image, area: Rect, enlarge: bool) -> Buffer {
        let mut buf = Buffer::empty(area);
        image.lay_out(area.as_size(), enlarge);
        image.draw(area, &mut buf);
        buf
    }

    /// A shrunk image averages its pixels. Columns of one pixel in black
    /// and white, halved, come out grey; picking every other pixel would
    /// leave only black or only white.
    #[test]
    fn a_shrunk_image_mixes_the_pixels_it_shrinks() {
        let stripes = ::image::RgbaImage::from_fn(400, 40, |x, _| {
            let shade = if x % 2 == 0 { 0 } else { 255 };
            ::image::Rgba([shade, shade, shade, 255])
        });
        let mut image = Images::half_blocks().image(stripes.into());

        let buf = drawn(&mut image, Rect::new(0, 0, 20, 2), false);

        let greys: Vec<_> = buf
            .content()
            .iter()
            .flat_map(|cell| [cell.fg, cell.bg])
            .filter(|colour| matches!(colour, ratatui::style::Color::Rgb(64..=192, _, _)))
            .collect();
        assert!(!greys.is_empty(), "{:?}", buf.content()[0]);
    }

    /// A decoded picture takes four bytes a pixel, 144 MB for one of
    /// 6000×6000, so it goes once it is encoded.
    #[test]
    fn an_image_keeps_no_decoded_picture_once_encoded() {
        let mut image = Images::half_blocks().image(testing::red());
        assert!(image.holds_picture(), "decoded until its first encoding");

        image.lay_out(Size::new(4, 4), true);

        assert!(!image.holds_picture());
    }

    /// The colours `buf` shows, foreground and background.
    fn colours(buf: &Buffer) -> BTreeSet<String> {
        buf.content()
            .iter()
            .flat_map(|cell| [cell.fg, cell.bg])
            .map(|colour| format!("{colour:?}"))
            .collect()
    }

    /// Without the decoded picture, another size decodes the image again
    /// from what was read.
    #[test]
    fn an_image_laid_out_at_another_size_encodes_again_from_what_was_read() {
        let directory = tempfile::tempdir().expect("temporary directory is creatable");
        let path = directory.path().join("dot.tga");
        ::image::RgbImage::from_pixel(2, 2, ::image::Rgb([255, 0, 0]))
            .save(&path)
            .expect("image written");
        let path = path.to_str().expect("a UTF-8 path");
        let bytes = fs::read(path).expect("readable");
        let mut image = Images::half_blocks()
            .decode(bytes, path)
            .expect("a TGA decodes");
        drawn(&mut image, Rect::new(0, 0, 2, 2), true);
        assert!(!image.holds_picture());

        let buf = drawn(&mut image, Rect::new(0, 0, 4, 8), true);

        assert!(
            colours(&buf).contains(&format!("{:?}", ratatui::style::Color::Rgb(255, 0, 0))),
            "{buf:?}"
        );
    }

    /// What was read decoded once, so decoding it again fails only where
    /// memory runs out; the image then draws nothing, as after a failed
    /// encoding.
    #[test]
    fn an_image_whose_bytes_no_longer_decode_draws_nothing() {
        let mut image = Images::half_blocks().image(testing::red());
        drawn(&mut image, Rect::new(0, 0, 2, 2), true);
        let State::Ready { read, .. } = &mut image.state else {
            panic!("encoded");
        };
        read.bytes.truncate(8);

        let area = Rect::new(0, 0, 4, 8);
        assert_eq!(drawn(&mut image, area, true), Buffer::empty(area));
        assert!(matches!(image.state, State::Failed));
    }

    /// `cells_for` follows ratatui-image's sizing, which an upgrade of the
    /// crate could change. The last two cases scale a picture past
    /// `u16::MAX` pixels wide and high, where both clamp that side.
    #[test]
    fn the_cells_of_a_picture_are_those_ratatui_image_gives_it() {
        let pixels = [
            (1, 1),
            (7, 3),
            (20, 40),
            (33, 1000),
            (4000, 1),
            (1, 4000),
            (640, 480),
        ];
        let areas = [(1, 1), (4, 8), (80, 24), (300, 100)];
        let fonts = [FontSize::new(10, 20), FontSize::new(7, 15)];
        let mut cases: Vec<((u32, u32), Size, FontSize, bool)> = Vec::new();
        for &(width, height) in &pixels {
            for &(columns, rows) in &areas {
                for font in fonts {
                    for enlarge in [false, true] {
                        cases.push(((width, height), Size::new(columns, rows), font, enlarge));
                    }
                }
            }
        }
        cases.push(((4000, 1), Size::new(7000, 100), FontSize::new(10, 20), true));
        cases.push(((1, 4000), Size::new(100, 7000), FontSize::new(10, 20), true));

        for (pixels, available, font, enlarge) in cases {
            let picture = DynamicImage::new_luma8(pixels.0, pixels.1);
            let resize = if enlarge {
                Resize::Scale(None)
            } else {
                Resize::Fit(None)
            };
            assert_eq!(
                cells_for(pixels, font, available, enlarge),
                resize.size_for(&picture, font, available),
                "{pixels:?} in {available:?} of {font:?}, enlarge {enlarge}"
            );
        }
    }

    /// The pictures, cell sizes and areas the divisor tests go through:
    /// the pictures of the cells test, cells with the common divisors 10
    /// and 3 and with none, and areas from one cell to a wide screen.
    const DIVISOR_PICTURES: [(u32, u32); 7] = [
        (1, 1),
        (7, 3),
        (20, 40),
        (33, 1000),
        (4000, 1),
        (1, 4000),
        (640, 480),
    ];
    const DIVISOR_CELLS: [(u16, u16); 3] = [(10, 20), (7, 15), (15, 39)];

    /// The divisor divides the cell sides' greatest common divisor, the
    /// picture's enlargement reaches it on both sides where it is above
    /// 1, and no larger common divisor is reached.
    #[test]
    fn the_divisor_is_the_largest_the_enlargement_allows() {
        for (width, height) in DIVISOR_CELLS {
            let cell = CellSize { width, height };
            let font = FontSize::new(width, height);
            let common = greatest_common_divisor(width, height);
            for pixels in DIVISOR_PICTURES {
                for (columns, rows) in [(1, 1), (4, 8), (80, 24), (300, 100)] {
                    for enlarge in [false, true] {
                        let cells = cells_for(pixels, font, Size::new(columns, rows), enlarge);
                        let reached = |divisor: u16| {
                            u64::from(divisor) * u64::from(pixels.0)
                                <= u64::from(cells.width) * u64::from(width)
                                && u64::from(divisor) * u64::from(pixels.1)
                                    <= u64::from(cells.height) * u64::from(height)
                        };
                        let divisor = cell_divisor(cell, pixels, cells);
                        let case = format!(
                            "{pixels:?} in {columns}×{rows} of {width}×{height}, enlarge {enlarge}: ÷{divisor}"
                        );

                        assert!(common.is_multiple_of(divisor), "{case}");
                        assert!(divisor == 1 || reached(divisor), "{case}");
                        assert!(
                            (divisor + 1..=common)
                                .filter(|larger| common.is_multiple_of(*larger))
                                .all(|larger| !reached(larger)),
                            "{case}"
                        );
                    }
                }
            }
        }
    }

    /// What a Kitty image sends fills its cells at their pixels divided by
    /// its divisor, and its placement names those cells.
    #[test]
    fn a_kitty_image_goes_out_at_its_cells_pixels_divided_by_the_divisor() {
        for (width, height) in DIVISOR_CELLS {
            let cell = CellSize { width, height };
            let font = FontSize::new(width, height);
            let images = Images::counting(Graphics {
                cell,
                ..Graphics::KITTY
            });
            for pixels in DIVISOR_PICTURES {
                for (columns, rows) in [(1, 1), (4, 8), (80, 24)] {
                    for enlarge in [false, true] {
                        let cells = cells_for(pixels, font, Size::new(columns, rows), enlarge);
                        let divisor = cell_divisor(cell, pixels, cells);
                        let mut image = images.image(picture(pixels.0, pixels.1));

                        let buf = drawn(&mut image, Rect::new(0, 0, columns, rows), enlarge);

                        let case = format!(
                            "{pixels:?} in {columns}×{rows} of {width}×{height}, enlarge {enlarge}: ÷{divisor}"
                        );
                        assert_eq!(
                            (sent_key(&buf, "c"), sent_key(&buf, "r")),
                            (u32::from(cells.width), u32::from(cells.height)),
                            "{case}"
                        );
                        assert_eq!(
                            sent_size(&buf),
                            (
                                u32::from(cells.width) * u32::from(width / divisor),
                                u32::from(cells.height) * u32::from(height / divisor),
                            ),
                            "{case}"
                        );
                    }
                }
            }
        }
    }

    /// A body that changes size but leaves the image's cells as they were
    /// costs no decoding: bytes that no longer decode still draw the
    /// encoding there is.
    #[test]
    fn a_new_body_size_with_the_same_image_size_decodes_nothing() {
        let mut image = Images::half_blocks().image(testing::red());
        drawn(&mut image, Rect::new(0, 0, 2, 2), false);
        let State::Ready { read, .. } = &mut image.state else {
            panic!("encoded");
        };
        read.bytes.truncate(8);

        let buf = drawn(&mut image, Rect::new(0, 0, 4, 8), false);

        assert!(matches!(image.state, State::Ready { .. }), "not decoded");
        assert!(
            colours(&buf).contains(&format!("{:?}", ratatui::style::Color::Rgb(255, 0, 0))),
            "{buf:?}"
        );
    }

    #[test]
    fn an_image_not_laid_out_or_laid_out_in_no_room_draws_nothing() {
        let mut image = Images::half_blocks().image(testing::red());
        let area = Rect::new(0, 0, 4, 4);
        let mut buf = Buffer::empty(area);

        image.draw(area, &mut buf);
        image.lay_out(Size::new(0, 4), true);
        image.draw(area, &mut buf);

        assert_eq!(buf, Buffer::empty(area));
    }

    /// An encoding that fails is logged once, and the image draws nothing
    /// from then on instead of encoding again at every size. A Kitty
    /// encoding that failed never went out, so its id goes back without a
    /// delete, while the encoding before it, which did, is deleted.
    #[test]
    fn an_image_whose_encoding_failed_draws_nothing_and_sends_no_delete() {
        let images = Images::kitty();
        let mut image = images.image(testing::red());
        drawn(&mut image, Rect::new(0, 0, 2, 2), true);
        assert_eq!(images.held(), [1]);

        let failed = with_kitty_id(
            Err(Errors::Sixel("no palette".to_owned())),
            HeldId::issued(&images.book),
        );
        image.settle(failed);

        assert_eq!(images.held(), Vec::<u32>::new());
        assert_eq!(images.dropped(), [1], "the one that went out");
        let area = Rect::new(0, 0, 4, 8);
        assert_eq!(drawn(&mut image, area, true), Buffer::empty(area));
        assert_eq!(images.dropped(), Vec::<u32>::new(), "no encoding again");
        image.settle(encode(&images, testing::red(), Size::new(2, 2)));
        assert_eq!(
            drawn(&mut image, area, true),
            Buffer::empty(area),
            "a late encoding is not kept"
        );
    }

    // -----------------------------------------------------------------
    // Kitty image ids
    // -----------------------------------------------------------------

    /// The id of the image the transmission in `buf` sends.
    fn sent_id(buf: &Buffer) -> u32 {
        let command = transmission(buf);
        let id = &command[command.find(",i=").expect("the command names its image") + 3..];
        id[..id.find(',').expect("more keys follow the id")]
            .parse()
            .expect("a numeric id")
    }

    /// The protocol names an image by its id in the transmission and in
    /// every placeholder, the id's low three bytes as the foreground
    /// colour (ratatui-image 13.0.0-rc.4 `protocol/kitty.rs`,
    /// `KittyProtoState::placeholder`).
    #[test]
    fn a_kitty_image_is_sent_under_the_id_its_book_issued() {
        let images = Images::with_ids(Graphics::KITTY, [0x00AB_CDEF]);
        let mut image = images.image(testing::red());

        let buf = drawn(&mut image, Rect::new(0, 0, 2, 2), false);

        assert!(transmission(&buf).contains(",i=11259375,"));
        assert_eq!(placeholder_cells(&buf).len(), 4, "one per cell");
        assert_eq!(
            testing::kitty_ids_on_screen(&buf),
            [0x00AB_CDEF].into(),
            "every placeholder names it"
        );
    }

    /// The terminal draws a Kitty image into the cells its placement
    /// names. They must be the cells asqr fills with placeholders: left to
    /// the terminal, it derives them from its own cell size, which differs
    /// from the one asqr resized the image with after a font size change
    /// or in a second tmux client, and crops the image.
    #[test]
    fn a_kitty_image_is_placed_over_exactly_its_placeholder_cells() {
        let wide: DynamicImage =
            ::image::RgbaImage::from_pixel(160, 90, ::image::Rgba([0, 0, 255, 255])).into();
        let mut image = Images::kitty().image(wide);

        let buf = drawn(&mut image, Rect::new(0, 0, 30, 12), true);

        let placeholders = placeholder_cells(&buf);
        let columns: BTreeSet<u16> = placeholders.iter().map(|&(x, _)| x).collect();
        let rows: BTreeSet<u16> = placeholders.iter().map(|&(_, y)| y).collect();
        assert_eq!(
            (columns.len(), rows.len()),
            (30, 9),
            "scaled to the area's width, 300×169 pixels in cells of 10×20"
        );
        let placement = format!("c={},r={}", columns.len(), rows.len());
        assert!(
            transmission(&buf).contains(&placement),
            "the placement names {placement}"
        );
    }

    // -----------------------------------------------------------------
    // Kitty images the terminal enlarges
    // -----------------------------------------------------------------

    /// A plain picture of `width`×`height` pixels.
    fn picture(width: u32, height: u32) -> DynamicImage {
        ::image::RgbaImage::from_pixel(width, height, ::image::Rgba([0, 0, 255, 255])).into()
    }

    /// The test's cells of 10×20 share the divisors 2, 5 and 10. A picture
    /// enlarged 3.75 times into its 240×240 pixels goes out at half of
    /// them, and the terminal enlarges it by 2 into the same cells.
    #[test]
    fn a_kitty_image_enlarged_by_a_common_divisor_goes_out_that_many_times_smaller() {
        let mut image = Images::kitty().image(picture(64, 64));

        let buf = drawn(&mut image, Rect::new(0, 0, 30, 12), true);

        assert_eq!(sent_size(&buf), (120, 120));
        assert_eq!((sent_key(&buf, "c"), sent_key(&buf, "r")), (24, 12));
    }

    /// Enlarged 37.5 times into 300×160 pixels, the picture allows the
    /// largest divisor of the cells, 10.
    #[test]
    fn a_kitty_image_takes_the_largest_divisor_its_enlargement_allows() {
        let mut image = Images::kitty().image(picture(8, 4));

        let buf = drawn(&mut image, Rect::new(0, 0, 30, 12), true);

        assert_eq!(sent_size(&buf), (30, 16));
    }

    /// A picture that keeps its natural size still fills whole cells:
    /// 4×4 pixels take one cell of 10×20, which asqr fills at half its
    /// pixels for the terminal to enlarge by 2.
    #[test]
    fn a_kitty_image_that_keeps_its_size_is_enlarged_by_the_terminal_where_its_cells_allow() {
        let mut image = Images::kitty().image(picture(4, 4));

        let buf = drawn(&mut image, Rect::new(0, 0, 30, 12), false);

        assert_eq!(sent_size(&buf), (5, 10));
    }

    /// Enlarged 1.875 times, less than any divisor of the cells above 1,
    /// the picture goes out at its cells' pixels, as asqr scales it.
    #[test]
    fn a_kitty_image_enlarged_less_than_any_divisor_goes_out_as_asqr_scales_it() {
        let mut image = Images::kitty().image(picture(160, 90));

        let buf = drawn(&mut image, Rect::new(0, 0, 30, 12), true);

        assert_eq!(sent_size(&buf), (300, 180));
    }

    #[test]
    fn a_shrunk_kitty_image_goes_out_at_its_cells_pixels() {
        let mut image = Images::kitty().image(picture(400, 40));

        let buf = drawn(&mut image, Rect::new(0, 0, 20, 2), false);

        assert_eq!(sent_size(&buf), (200, 20));
    }

    /// Cells of 7×15 share no divisor above 1, so every picture goes out
    /// at its cells' pixels.
    #[test]
    fn cells_without_a_common_divisor_leave_kitty_images_as_asqr_scales_them() {
        let images = Images::counting(Graphics {
            cell: CellSize {
                width: 7,
                height: 15,
            },
            ..Graphics::KITTY
        });
        let mut image = images.image(picture(64, 64));

        let buf = drawn(&mut image, Rect::new(0, 0, 30, 12), true);

        assert_eq!(sent_size(&buf), (182, 180));
    }

    /// The iTerm2 command names the picture's size in pixels, so asqr
    /// sends it at its cells' pixels.
    #[test]
    fn iterm2_images_are_still_scaled_to_their_cells_by_asqr() {
        let images = Images::counting(Graphics {
            protocol: Protocol::Iterm2,
            ..Graphics::KITTY
        });
        let mut image = images.image(picture(64, 64));

        let buf = drawn(&mut image, Rect::new(0, 0, 30, 12), true);

        let written: String = buf.content().iter().map(|cell| cell.symbol()).collect();
        assert!(written.contains("width=240px;height=240px"), "{written:?}");
    }

    /// A Kitty image says where it was drawn: its id, the cells it took,
    /// which are fewer than the area where it keeps its size, and on its
    /// first draw the transmission. Other protocols leave nothing to mend.
    #[test]
    fn only_a_kitty_image_says_where_it_was_drawn() {
        let area = Rect::new(1, 1, 6, 4);
        let mut half_blocks = Images::half_blocks().image(testing::red());
        half_blocks.lay_out(area.as_size(), false);
        assert!(
            half_blocks
                .draw(area, &mut Buffer::empty(Rect::new(0, 0, 8, 6)))
                .is_none()
        );

        let images = Images::with_ids(Graphics::KITTY, [0x2A00_0001]);
        let mut image = images.image(testing::red());
        image.lay_out(area.as_size(), false);
        let mut buf = Buffer::empty(Rect::new(0, 0, 8, 6));
        let first = image.draw(area, &mut buf).expect("a Kitty image");
        let again = image.draw(area, &mut buf).expect("a Kitty image");

        assert_eq!(first.id(), 0x2A00_0001);
        assert_eq!(
            first.area(),
            Rect::new(1, 1, 2, 2),
            "the red picture's 2×2 cells"
        );
        assert!(
            first
                .transmission()
                .is_some_and(|sent| sent.starts_with("\x1b_G") && sent.contains(",i=704643073,")),
            "{:?}",
            first.transmission()
        );
        assert_eq!(again.transmission(), None, "sent once");
    }

    /// An image laid out at another size is encoded again. Under the same
    /// id, Ghostty would blank the picture for the length of the transfer,
    /// so the new encoding gets a new id and the old one goes for
    /// deleting. A body that changes size without changing the image's
    /// keeps the encoding.
    #[test]
    fn a_kitty_image_laid_out_at_another_size_is_sent_under_a_new_id() {
        let images = Images::kitty();
        let mut image = images.image(testing::red());

        let buf = drawn(&mut image, Rect::new(0, 0, 2, 2), true);
        assert_eq!(sent_id(&buf), 1);
        assert_eq!(images.dropped(), Vec::<u32>::new());

        drawn(&mut image, Rect::new(0, 0, 3, 2), true);
        assert_eq!(images.dropped(), Vec::<u32>::new(), "same image size");

        let buf = drawn(&mut image, Rect::new(0, 0, 4, 8), true);
        assert_eq!(sent_id(&buf), 2);
        assert_eq!(images.dropped(), [1]);
        assert_eq!(images.held(), [2]);

        drop(image);
        assert_eq!(images.dropped(), [2]);
    }

    /// An image takes its id when it is first laid out. Every id the book
    /// handed out and has not handed on as deleted, and those it has, are
    /// handed on once, for deleting all before asqr quits.
    #[test]
    fn at_the_end_every_image_is_handed_on_once() {
        let images = Images::with_ids(Graphics::KITTY, [3, 1, 2]);
        let laid_out = || {
            let mut image = images.image(testing::red());
            image.lay_out(Size::new(2, 2), true);
            image
        };
        let kept = [laid_out(), laid_out()];
        drop(laid_out());
        drop(images.image(testing::red()));

        assert_eq!(images.drained(), [2, 1, 3]);
        drop(kept);
        assert_eq!(images.drained(), Vec::<u32>::new(), "handed on once");
        assert_eq!(images.dropped(), Vec::<u32>::new());
    }

    /// Every other protocol carries its picture in the cells or in the
    /// command written there, and takes no id: the book has none to give.
    #[test]
    fn other_protocols_take_no_kitty_id() {
        for protocol in [Protocol::HalfBlocks, Protocol::Sixel, Protocol::Iterm2] {
            let graphics = Graphics {
                protocol,
                ..Graphics::HALF_BLOCKS
            };
            let images = Images::with_ids(graphics, []);
            let mut image = images.image(testing::red());

            image.lay_out(Size::new(2, 2), true);

            let State::Ready {
                encoding: Some(encoding),
                ..
            } = &image.state
            else {
                panic!("{protocol:?}: encoded");
            };
            assert!(
                matches!(
                    (protocol, &encoding.encoded),
                    (Protocol::HalfBlocks, Encoded::Halfblocks(_))
                        | (Protocol::Sixel, Encoded::Sixel(_))
                        | (Protocol::Iterm2, Encoded::ITerm2(_))
                ),
                "{protocol:?}"
            );
        }
    }

    /// A picker that detected `protocol`, with the cells of
    /// `Picker::halfblocks`. ratatui-image lets only a terminal's answer
    /// choose the protocol, or a picker read back from its serialized form.
    fn picker_for(protocol: ProtocolType) -> Picker {
        let mut picker = serde_json::to_value(Picker::halfblocks()).expect("a picker serializes");
        picker["protocol_type"] =
            serde_json::to_value(protocol).expect("a protocol type serializes");
        serde_json::from_value(picker).expect("a picker reads its own form")
    }

    /// asqr takes the facts it builds protocols from out of ratatui-image's
    /// picker, and builds the Kitty protocol as the picker does where the
    /// divisor is 1, as for the red picture in its 2×2 cells, so the
    /// transmission is the same but for the id. A `Picker` takes the
    /// compression capability only from the terminal's answer to its
    /// query, so this compares the transmission without compression.
    #[test]
    fn asqr_s_protocols_are_built_from_what_ratatui_image_s_picker_found() {
        assert_eq!(
            Graphics::from_picker(&Picker::halfblocks(), &[]),
            Graphics::HALF_BLOCKS
        );
        let picker = picker_for(ProtocolType::Kitty);
        assert_eq!(Graphics::from_picker(&picker, &[]), Graphics::KITTY);
        assert!(
            Graphics::from_picker(&picker, &[Capability::KittyCompression]).kitty_compression,
            "the terminal said it inflates"
        );
        for (theirs, ours) in [
            (ProtocolType::Sixel, Protocol::Sixel),
            (ProtocolType::Iterm2, Protocol::Iterm2),
        ] {
            assert_eq!(
                Graphics::from_picker(&picker_for(theirs), &[]).protocol,
                ours
            );
        }

        let area = Rect::new(0, 0, 2, 2);
        let without_id = |buf: &Buffer| {
            let command = transmission(buf);
            let id = command.find("i=").expect("the command names its image");
            let after = id + command[id..].find(',').expect("more keys follow the id");
            format!("{}{}", &command[..id], &command[after + 1..])
        };
        let mut ours = Images::new(Graphics::from_picker(&picker, &[])).image(testing::red());
        let theirs = picker
            .new_protocol(testing::red(), area.as_size(), Resize::Fit(None))
            .expect("a red picture encodes");
        let mut buf = Buffer::empty(area);
        ratatui_image::Image::new(&theirs).render(area, &mut buf);

        assert_eq!(without_id(&drawn(&mut ours, area, false)), without_id(&buf));
    }
}
