//! Cursor position and monitor work area, in global points (top-left origin).

use dispatch2::run_on_main;
use objc2_app_kit::NSScreen;
use objc2_core_graphics::CGEvent;
use objc2_foundation::NSRect;

pub fn cursor_pos() -> Result<(i32, i32), String> {
    let event = CGEvent::new(None).ok_or("无法读取光标位置。")?;
    let point = CGEvent::location(Some(&event));
    Ok((point.x.round() as i32, point.y.round() as i32))
}

/// Visible area (without menu bar and Dock) of the display containing a point,
/// or of the nearest one.
pub fn work_area(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    let screens: Vec<(Area, Area)> = run_on_main(|mtm| {
        let screens = NSScreen::screens(mtm);
        let primary_height = screens
            .iter()
            .next()
            .map(|screen| screen.frame().size.height)
            .unwrap_or(0.0);
        screens
            .iter()
            .map(|screen| {
                (
                    flip(screen.frame(), primary_height),
                    flip(screen.visibleFrame(), primary_height),
                )
            })
            .collect()
    });
    nearest(&screens, x, y)
}

type Area = (i32, i32, i32, i32);

/// AppKit rectangles have their origin at the bottom left of the primary display.
fn flip(rect: NSRect, primary_height: f64) -> Area {
    let top = primary_height - (rect.origin.y + rect.size.height);
    (
        rect.origin.x.round() as i32,
        top.round() as i32,
        (rect.origin.x + rect.size.width).round() as i32,
        (top + rect.size.height).round() as i32,
    )
}

fn nearest(screens: &[(Area, Area)], x: i32, y: i32) -> Option<Area> {
    let distance = |(left, top, right, bottom): Area| {
        let dx = (left - x).max(x - (right - 1)).max(0) as i64;
        let dy = (top - y).max(y - (bottom - 1)).max(0) as i64;
        dx * dx + dy * dy
    };
    screens
        .iter()
        .min_by_key(|(frame, _)| distance(*frame))
        .map(|(_, visible)| *visible)
}

pub fn to_position(x: i32, y: i32) -> tauri::Position {
    tauri::LogicalPosition::new(x as f64, y as f64).into()
}

/// Window size in the unit used by `cursor_pos` and `work_area`.
pub fn window_size(size: tauri::PhysicalSize<u32>, scale: f64) -> (i32, i32) {
    let size = size.to_logical::<f64>(scale);
    (size.width.round() as i32, size.height.round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::{NSPoint, NSSize};

    #[test]
    fn flip_converts_a_display_above_the_primary_one() {
        // 1440x900 primary, 1920x1080 display placed above it.
        let above = NSRect::new(NSPoint::new(0.0, 900.0), NSSize::new(1920.0, 1080.0));
        assert_eq!(flip(above, 900.0), (0, -1080, 1920, 0));
        // Menu bar of 25pt and Dock of 70pt cut from the primary display.
        let visible = NSRect::new(NSPoint::new(0.0, 70.0), NSSize::new(1440.0, 805.0));
        assert_eq!(flip(visible, 900.0), (0, 25, 1440, 830));
    }

    #[test]
    fn nearest_picks_the_display_containing_the_point() {
        let left = ((0, 0, 1440, 900), (0, 25, 1440, 830));
        let right = ((1440, 0, 3360, 1080), (1440, 25, 3360, 1080));
        assert_eq!(nearest(&[left, right], 100, 100), Some(left.1));
        assert_eq!(nearest(&[left, right], 1440, 500), Some(right.1));
        assert_eq!(nearest(&[left, right], 700, 1000), Some(left.1));
        assert_eq!(nearest(&[], 0, 0), None);
    }
}
