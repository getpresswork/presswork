use iced::Pixels;
use iced::widget::text::LineHeight;

/// These are whole pixels. The relative height of iced gives 15.6 pixels for a line,
/// and then the rows of a list do not have equal distances.
pub const CAPTION: LineHeight = LineHeight::Absolute(Pixels(14.0));
pub const BODY: LineHeight = LineHeight::Absolute(Pixels(BODY_PIXELS));
pub const BODY_PIXELS: f32 = 16.0;
pub const LARGE: LineHeight = LineHeight::Absolute(Pixels(LARGE_PIXELS));
pub const LARGE_PIXELS: f32 = 20.0;
pub const TITLE: LineHeight = LineHeight::Absolute(Pixels(24.0));
