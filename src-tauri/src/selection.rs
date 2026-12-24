//! Geometry helpers: cursor position and clamping into the work area.

use crate::platform::geometry::work_area;
pub use crate::platform::geometry::cursor_pos;

pub fn clamp_near_cursor(x: i32, y: i32, width: i32, height: i32) -> (i32, i32) {
    let mut px = x + 16;
    let mut py = y + 16;
    if let Some((left, top, right, bottom)) = work_area(x, y) {
        if px + width > right {
            px = (x - width - 16).max(left);
        }
        if py + height > bottom {
            py = (y - height - 16).max(top);
        }
        px = px.clamp(left, (right - width).max(left));
        py = py.clamp(top, (bottom - height).max(top));
    }
    (px, py)
}

pub fn clamp_into_work(x: i32, y: i32, width: i32, height: i32) -> (i32, i32) {
    let Some((left, top, right, bottom)) = work_area(x, y) else {
        return (x, y);
    };
    (
        x.clamp(left, (right - width).max(left)),
        y.clamp(top, (bottom - height).max(top)),
    )
}
