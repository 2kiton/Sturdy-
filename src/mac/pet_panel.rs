//! The small floating window that shows the pet's picture.
//!
//! It draws what it is told to and reports mouse clicks. `pet_controller.rs`
//! decides what happens. The picture itself comes from `pet_image.rs`.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSEvent, NSPanel, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSTimer};

use crate::logic::pet::{Facing, PET_SIZE, Pose};
use crate::mac::pet_image::PetPicture;
use crate::mac::ticker::Ticker;
use crate::mac::{clock, overlay};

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
        self.view.start_animation();
    }

    pub fn hide(&self) {
        self.panel.orderOut(None);
        // Hidden pictures don't need to move.
        self.view.ivars().animation.replace(None);
    }

    /// Changes the picture.
    pub fn set_picture(&self, picture: PetPicture) {
        self.view.ivars().picture.replace(picture);
        self.view.setNeedsDisplay(true);
        if self.panel.isVisible() {
            self.view.start_animation();
        }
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
    picture: RefCell<PetPicture>,
    /// Which way the pet faces. The picture is flipped when it faces the
    /// other way.
    facing: Cell<Facing>,
    on_mouse: Box<dyn Fn(MouseAction)>,
    /// Moves an animated GIF on to its next frame. Only exists while the
    /// pet is shown with one.
    animation: RefCell<Option<Ticker>>,
    /// When the GIF started playing, from `clock.rs`.
    animation_start: Cell<Duration>,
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
            let picture = state.picture.borrow();
            picture.draw(self.bounds(), state.facing.get() != picture.faces);
        }

        /// Called by the animation ticker: moves a GIF on when it is time.
        #[unsafe(method(nextFrame:))]
        fn next_frame(&self, _timer: &NSTimer) {
            let playing_for = clock::now().saturating_sub(self.ivars().animation_start.get());
            if self.ivars().picture.borrow().show_frame_at(playing_for.as_secs_f64()) {
                self.setNeedsDisplay(true);
            }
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
            picture: RefCell::new(PetPicture::default()),
            facing: Cell::new(Facing::Left),
            on_mouse,
            animation: RefCell::new(None),
            animation_start: Cell::new(Duration::ZERO),
        });
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(PET_SIZE, PET_SIZE));
        // SAFETY: this is NSView's normal way to be created.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    /// Plays the picture from the start if it is an animated GIF, and
    /// otherwise makes sure nothing is ticking.
    fn start_animation(&self) {
        let state = self.ivars();
        let interval = state.picture.borrow().frame_interval();
        let ticker = interval.map(|interval| {
            state.animation_start.set(clock::now());
            // SAFETY: `nextFrame:` is defined above and accepts an NSTimer.
            unsafe { Ticker::start(self, sel!(nextFrame:), interval) }
        });
        state.animation.replace(ticker);
    }
}
