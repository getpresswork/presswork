use std::cell::Cell;

thread_local! {
    static SCALE: Cell<f32> = const { Cell::new(1.0) };
}

pub fn set_scale(scale: f32) {
    SCALE.set(scale);
}

#[must_use]
pub fn scale() -> f32 {
    SCALE.get()
}
