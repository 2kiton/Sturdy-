//! The small floating window that shows the pet's picture.
//!
//! It draws what it is told to and reports mouse clicks. `pet_controller.rs`
//! decides what happens.

use std::cell::Cell;

use objc2::rc::Retained;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAffineTransformNSAppKitAdditions, NSCompositingOperation, NSEvent, NSGraphicsContext,
    NSImage, NSImageInterpolation, NSPanel, NSView,
};
use objc2_foundation::{NSAffineTransform, NSData, NSPoint, NSRect, NSSize};

use crate::logic::pet::{Facing, PET_SIZE, Pose};
use crate::mac::overlay;

/// The default pet. The picture is stored inside the app itself.
static GOOSE: &[u8] = include_bytes!("../../assets/goose.png");

/// Something the user did to the pet with the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAction {
    Pressed,
    Dragged,
    Released,
}

pub struct PetPanel {
    panel: Retained<NSPanel>,
    view: Retained<PetView>,
}

impl PetPanel {
    /// Creates the window, hidden. `on_mouse` is called when the user presses,
    /// drags or releases the pet.
    pub fn new(on_mouse: impl Fn(MouseAction) + 'static, mtm: MainThreadMarker) -> Self {
        let view = PetView::new(Box::new(on_mouse), mtm);
        let panel = overlay::new(&view, mtm);
        Self { panel, view }
    }

    pub fn show(&self) {
        // "Regardless" shows it even while another app is in front.
        self.panel.orderFrontRegardless();
    }

    pub fn hide(&self) {
        self.panel.orderOut(None);
    }

    /// Moves the window to match the pet, and turns the picture around if it
    /// now faces the other way.
    pub fn set_pose(&self, pose: Pose) {
        self.panel
            .setFrameOrigin(NSPoint::new(pose.position.x, pose.position.y));
        if self.view.ivars().facing.replace(pose.facing) != pose.facing {
            self.view.setNeedsDisplay(true);
        }
    }
}

struct PetViewState {
    image: Option<Retained<NSImage>>,
    facing: Cell<Facing>,
    on_mouse: Box<dyn Fn(MouseAction)>,
}

define_class!(
    /// The contents of the window: the picture, which can be clicked.
    // SAFETY: NSView allows subclasses, and this one has no custom clean-up
    // code.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = PetViewState]
    struct PetView;

    // These replace NSView's own methods, so macOS calls them for us.
    impl PetView {
        /// Draws the picture. Only called when it changes: moving the window
        /// doesn't need it to be drawn again.
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let state = self.ivars();
            let (Some(image), Some(context)) =
                (&state.image, NSGraphicsContext::currentContext())
            else {
                return;
            };
            // Keeps the pixels crisp instead of blurring them when enlarged.
            context.setImageInterpolation(NSImageInterpolation::None);

            // The picture faces left. To face right, flip it: stretching by -1
            // mirrors it to the other side of 0, so move it back first.
            if state.facing.get() == Facing::Right {
                let mirror = NSAffineTransform::transform();
                mirror.translateXBy_yBy(PET_SIZE, 0.0);
                mirror.scaleXBy_yBy(-1.0, 1.0);
                mirror.concat();
            }
            image.drawInRect_fromRect_operation_fraction(
                self.bounds(),
                NSRect::ZERO, // Zero means the whole picture.
                NSCompositingOperation::SourceOver,
                1.0,
            );
        }

        /// Lets the pet be grabbed while another app is in front. Normally the
        /// first click on a window only brings its app forward.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {
            (self.ivars().on_mouse)(MouseAction::Pressed);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _event: &NSEvent) {
            (self.ivars().on_mouse)(MouseAction::Dragged);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            (self.ivars().on_mouse)(MouseAction::Released);
        }
    }
);

impl PetView {
    fn new(on_mouse: Box<dyn Fn(MouseAction)>, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PetViewState {
            image: NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(GOOSE)),
            facing: Cell::new(Facing::Left),
            on_mouse,
        });
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(PET_SIZE, PET_SIZE));
        // SAFETY: this is NSView's normal way to be created.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}
