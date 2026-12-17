//! The speech bubble that floats above the pet.
//!
//! It is a separate window because it changes size with the words, and so that
//! clicks always pass through it.

use std::cell::Cell;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSFont, NSFontWeightSemibold, NSPanel, NSTextField, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};

use crate::logic::pet::{Area, PET_SIZE, Point};
use crate::mac::overlay;

// All sizes are in points.
const FONT_SIZE: f64 = 12.0;
/// Space between the words and the edge of the bubble.
const PADDING_X: f64 = 10.0;
const PADDING_Y: f64 = 7.0;
const CORNER_RADIUS: f64 = 6.0;
const BORDER_WIDTH: f64 = 2.0;
/// The little triangle that points at the pet.
const TAIL_HEIGHT: f64 = 7.0;
const TAIL_HALF_WIDTH: f64 = 6.0;

pub struct SpeechBubble {
    panel: Retained<NSPanel>,
    view: Retained<BubbleView>,
    label: Retained<NSTextField>,
    /// What it says now. `None` means it is hidden.
    text: Cell<Option<&'static str>>,
}

impl SpeechBubble {
    /// Creates the bubble, hidden.
    pub fn new(mtm: MainThreadMarker) -> Self {
        let label = NSTextField::labelWithString(ns_string!(""), mtm);
        // SAFETY: a constant provided by macOS.
        let weight = unsafe { NSFontWeightSemibold };
        label.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(
            FONT_SIZE, weight,
        )));
        // The bubble is always white, so the words must be dark even in dark
        // mode.
        label.setTextColor(Some(&ink()));

        let view = BubbleView::new(mtm);
        view.addSubview(&label);
        let panel = overlay::new(&view, mtm);
        panel.setIgnoresMouseEvents(true);

        Self {
            panel,
            view,
            label,
            text: Cell::new(None),
        }
    }

    pub fn hide(&self) {
        if self.text.take().is_some() {
            self.panel.orderOut(None);
        }
    }

    /// Shows, hides or moves the bubble.
    ///
    /// `pet` is the pet's bottom-left corner. `area` is the display it is on,
    /// which the bubble stays inside.
    pub fn update(&self, text: Option<&'static str>, pet: Point, area: Area) {
        let Some(text) = text else {
            return self.hide();
        };
        let changed = self.text.replace(Some(text)) != Some(text);
        if changed {
            self.label.setStringValue(&NSString::from_str(text));
            self.label.sizeToFit();
        }

        let words = self.label.frame().size;
        let size = NSSize::new(
            words.width + 2.0 * PADDING_X,
            words.height + 2.0 * PADDING_Y + TAIL_HEIGHT,
        );
        let place = place(size, pet, area);

        self.panel
            .setFrame_display(NSRect::new(place.origin, size), false);
        if self.view.ivars().replace(place.tail) != place.tail || changed {
            // The tail takes up space at the bottom, or at the top if the
            // bubble is under the pet.
            let y = if place.tail.points_down {
                PADDING_Y + TAIL_HEIGHT
            } else {
                PADDING_Y
            };
            self.label.setFrameOrigin(NSPoint::new(PADDING_X, y));
            self.view.setNeedsDisplay(true);
        }
        if changed {
            self.panel.orderFrontRegardless();
        }
    }
}

/// Where the tail is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tail {
    /// Distance from the left of the bubble.
    x: f64,
    /// False when the bubble is under the pet, so the tail is on top.
    points_down: bool,
}

struct Place {
    origin: NSPoint,
    tail: Tail,
}

/// Works out where a bubble of this size should go.
fn place(size: NSSize, pet: Point, area: Area) -> Place {
    let pet_middle = pet.x + PET_SIZE / 2.0;

    // Centred on the pet, but moved sideways if that would leave the screen.
    let furthest_right = (area.x + area.width - size.width).max(area.x);
    let x = (pet_middle - size.width / 2.0).clamp(area.x, furthest_right);

    // Above the pet, or below it if there is no room.
    let above = pet.y + PET_SIZE;
    let points_down = above + size.height <= area.y + area.height;
    let y = if points_down {
        above
    } else {
        pet.y - size.height
    };

    // The tail still points at the pet, but stays clear of the round corners.
    let margin = CORNER_RADIUS + TAIL_HALF_WIDTH;
    let tail = Tail {
        x: (pet_middle - x).clamp(margin, (size.width - margin).max(margin)),
        points_down,
    };
    Place {
        origin: NSPoint::new(x, y),
        tail,
    }
}

/// The dark colour used for the border and words. Matches the goose's outline.
fn ink() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.17, 0.16, 0.2, 1.0)
}

define_class!(
    /// Draws the bubble's shape behind the words.
    // SAFETY: NSView allows subclasses, and this one has no custom clean-up
    // code.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Cell<Tail>]
    struct BubbleView;

    impl BubbleView {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let size = self.bounds().size;
            let tail = self.ivars().get();

            // Lines are drawn centred on their path, so move in by half the
            // border to stop it being cut off at the window's edge.
            let inset = BORDER_WIDTH / 2.0;
            let body_bottom = if tail.points_down { TAIL_HEIGHT } else { 0.0 };
            let body = NSRect::new(
                NSPoint::new(inset, body_bottom + inset),
                NSSize::new(
                    size.width - BORDER_WIDTH,
                    size.height - TAIL_HEIGHT - BORDER_WIDTH,
                ),
            );

            // `base` is the edge the tail grows from, and `tip` its point.
            let (base, tip) = if tail.points_down {
                (TAIL_HEIGHT + inset, inset)
            } else {
                (size.height - TAIL_HEIGHT - inset, size.height - inset)
            };
            let triangle = NSBezierPath::bezierPath();
            triangle.moveToPoint(NSPoint::new(tail.x - TAIL_HALF_WIDTH, base));
            triangle.lineToPoint(NSPoint::new(tail.x, tip));
            triangle.lineToPoint(NSPoint::new(tail.x + TAIL_HALF_WIDTH, base));

            let rectangle = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                body,
                CORNER_RADIUS,
                CORNER_RADIUS,
            );

            ink().setStroke();
            NSColor::whiteColor().setFill();
            for shape in [&rectangle, &triangle] {
                shape.setLineWidth(BORDER_WIDTH);
                shape.fill();
                shape.stroke();
            }

            // The border now runs between the body and the tail. Paint over it
            // so they look like one shape.
            let seam = NSRect::new(
                NSPoint::new(tail.x - TAIL_HALF_WIDTH + BORDER_WIDTH, base - inset),
                NSSize::new(2.0 * (TAIL_HALF_WIDTH - BORDER_WIDTH), BORDER_WIDTH),
            );
            NSBezierPath::fillRect(seam);
        }
    }
);

impl BubbleView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Cell::new(Tail {
            x: 0.0,
            points_down: true,
        }));
        // SAFETY: this is NSView's normal way to be created.
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }
}

// Tests: run with `cargo test`. Not included in the finished app.
#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 800.0,
    };
    const SIZE: NSSize = NSSize::new(200.0, 36.0);

    #[test]
    fn sits_centred_above_the_pet() {
        let place = place(SIZE, Point { x: 400.0, y: 300.0 }, SCREEN);
        assert_eq!(place.origin, NSPoint::new(348.0, 396.0));
        assert_eq!(place.tail.x, 100.0);
        assert!(place.tail.points_down);
    }

    #[test]
    fn stays_on_screen_and_keeps_pointing_at_the_pet() {
        let left = place(SIZE, Point { x: 0.0, y: 300.0 }, SCREEN);
        assert_eq!(left.origin.x, 0.0);
        assert_eq!(left.tail.x, 48.0); // The middle of the pet.

        let right = place(SIZE, Point { x: 904.0, y: 300.0 }, SCREEN);
        assert_eq!(right.origin.x, 800.0);
        assert_eq!(right.tail.x, 152.0);
    }

    #[test]
    fn goes_under_the_pet_at_the_top_of_the_screen() {
        let place = place(SIZE, Point { x: 400.0, y: 704.0 }, SCREEN);
        assert_eq!(place.origin.y, 704.0 - 36.0);
        assert!(!place.tail.points_down);
    }
}
