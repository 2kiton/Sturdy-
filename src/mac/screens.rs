//! Finds which display something is on.

use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;

use crate::logic::pet::{Area, Point};

/// The usable part of the display that contains `point`, without the menu bar
/// and Dock. If no display contains it, this uses the main one.
pub fn area_at(point: Point, mtm: MainThreadMarker) -> Area {
    let screens = NSScreen::screens(mtm);
    let screen = screens
        .iter()
        .find(|screen| {
            let frame = screen.frame();
            let x = point.x - frame.origin.x;
            let y = point.y - frame.origin.y;
            (0.0..=frame.size.width).contains(&x) && (0.0..=frame.size.height).contains(&y)
        })
        // The first display is the one with coordinates starting at (0, 0).
        .or_else(|| screens.firstObject());

    match screen {
        Some(screen) => {
            let frame = screen.visibleFrame();
            Area {
                x: frame.origin.x,
                y: frame.origin.y,
                width: frame.size.width,
                height: frame.size.height,
            }
        }
        // A Mac can briefly have no display, such as while one is unplugged.
        // The pet is placed properly once macOS reports the new one.
        None => Area {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        },
    }
}
