//! The Settings window: timer lengths, sound, the pet, and the list of
//! apps it chases.
//!
//! Every change counts as soon as it is made, as is usual on macOS, so there
//! is no Save button. This file keeps its own copy of the settings. After
//! each change it hands the whole copy to `app.rs`, which saves it to the
//! file and puts it into effect.
//!
//! Adding apps uses `app_picker.rs`. The pet's picture is checked and copied
//! by `pet_image.rs`, and previewed in a `picture_well.rs` box.

use std::cell::{OnceCell, RefCell};
use std::path::PathBuf;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSButton, NSColor, NSControlStateValueOff,
    NSControlStateValueOn, NSFont, NSLayoutAttribute, NSMenu, NSMenuItem, NSPopUpButton,
    NSStackView, NSStackViewGravity, NSStepper, NSTextAlignment, NSTextField,
    NSUserInterfaceLayoutOrientation, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    NSArray, NSEdgeInsets, NSObject, NSPoint, NSRect, NSSize, NSString, ns_string,
};

use crate::logic::pet::Facing;
use crate::logic::settings::{
    AddAppError, ChaseApps, MAX_MINUTES, MAX_SESSIONS, Settings, is_protected,
};
use crate::mac::app_picker::{self, Candidate};
use crate::mac::pet_image::{self, FILE_TYPES, PetPicture};
use crate::mac::picture_well::{PictureWell, WELL_SIZE};

// Sizes are in points.
const CONTENT_WIDTH: f64 = 400.0;
const PADDING: f64 = 20.0;
/// The width of the names on the left, so the boxes line up.
const LABEL_WIDTH: f64 = 120.0;
const NUMBER_WIDTH: f64 = 50.0;
const SECTION_SPACING: f64 = 18.0;

/// The number boxes, top to bottom: their label, the word after the box,
/// and the biggest value allowed. Each one's position in this list is its
/// "tag", which tells the shared click handler which one was changed.
const NUMBERS: [(&str, &str, u32); 4] = [
    ("Focus", "minutes", MAX_MINUTES),
    ("Short break", "minutes", MAX_MINUTES),
    ("Long break", "minutes", MAX_MINUTES),
    ("Long break after", "focus sessions", MAX_SESSIONS),
];

/// The setting behind each entry of `NUMBERS`.
fn number_setting(settings: &mut Settings, tag: usize) -> &mut u32 {
    match tag {
        0 => &mut settings.focus_minutes,
        1 => &mut settings.short_break_minutes,
        2 => &mut settings.long_break_minutes,
        _ => &mut settings.sessions_before_long_break,
    }
}

/// The choices in the "Chase apps" menu, in order.
const CHASE_CHOICES: [(&str, ChaseApps); 2] = [
    ("During focus sessions", ChaseApps::DuringFocus),
    ("Whenever the pet is out", ChaseApps::Always),
];

/// The choices in the "Picture faces" menu, in order.
const FACE_CHOICES: [(&str, Facing); 2] = [("Left", Facing::Left), ("Right", Facing::Right)];

const PICTURE_HINT: &str = "Drop a PNG, JPEG, WebP or GIF on the box, or choose one. \
    Pictures with see-through backgrounds look best.";

const WARNING: &str = "When the pet reaches one of these apps, it quits it. If the app \
    hasn't closed 1.5 seconds later, it is force-quit, and unsaved work in it can be \
    lost. Apps that aren't listed, like web browsers, are left alone.";

pub struct SettingsState {
    settings: RefCell<Settings>,
    /// Told about every change. Set by `app.rs`.
    on_change: Box<dyn Fn(&Settings)>,
    /// Set straight after creation, as the controls need to refer back to
    /// this object to send it their clicks.
    window: OnceCell<Retained<NSWindow>>,
    controls: OnceCell<Controls>,
    /// The apps offered by the "Add App…" menu last time it opened, so a
    /// click on one of them can be matched to its ID.
    offered: RefCell<Vec<Candidate>>,
}

/// The controls whose values are read or set.
struct Controls {
    numbers: Vec<(Retained<NSTextField>, Retained<NSStepper>)>,
    auto_start: Retained<NSButton>,
    sound: Retained<NSButton>,
    show_pet: Retained<NSButton>,
    chase_apps: Retained<NSPopUpButton>,
    picture_well: Retained<PictureWell>,
    pet_faces: Retained<NSPopUpButton>,
    /// One row per hostile app. Rebuilt whenever the list changes.
    app_list: Retained<NSStackView>,
    add_button: Retained<NSButton>,
}

define_class!(
    // SAFETY: NSObject has no special rules for subclasses, and this type
    // has no custom clean-up code.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = SettingsState]
    pub struct SettingsWindow;

    // Clicks and typing. The names in `method(...)` are how the controls
    // below refer to them.
    impl SettingsWindow {
        /// Something was typed into a number box.
        #[unsafe(method(numberTyped:))]
        fn number_typed(&self, sender: &NSTextField) {
            let tag = sender.tag() as usize;
            // Half-typed or invalid text is ignored until it is a number.
            if let Ok(value) = sender.stringValue().to_string().trim().parse::<u32>() {
                self.set_number(tag, value);
            }
        }

        /// One of the little up/down arrows next to a number box.
        #[unsafe(method(stepperClicked:))]
        fn stepper_clicked(&self, sender: &NSStepper) {
            let tag = sender.tag() as usize;
            let value = u32::try_from(sender.integerValue()).unwrap_or(1);
            self.set_number(tag, value);
            self.controls().numbers[tag]
                .0
                .setStringValue(&NSString::from_str(&value.to_string()));
        }

        /// A tick box or the "Chase apps" menu changed.
        #[unsafe(method(optionChanged:))]
        fn option_changed(&self, _sender: Option<&AnyObject>) {
            let controls = self.controls();
            let chase = CHASE_CHOICES
                .get(controls.chase_apps.indexOfSelectedItem() as usize)
                .map_or(ChaseApps::DuringFocus, |(_, choice)| *choice);
            let faces = FACE_CHOICES
                .get(controls.pet_faces.indexOfSelectedItem() as usize)
                .map_or(Facing::Left, |(_, choice)| *choice);
            self.change(|settings| {
                settings.auto_start = is_ticked(&controls.auto_start);
                settings.sound = is_ticked(&controls.sound);
                settings.show_pet = is_ticked(&controls.show_pet);
                settings.chase_apps = chase;
                settings.pet_faces = faces;
            });
        }

        #[unsafe(method(choosePicture:))]
        fn choose_picture(&self, _sender: Option<&AnyObject>) {
            if let Some(path) = choose_picture_file(self.mtm()) {
                self.use_picture(path);
            }
        }

        /// Goes back to the built-in pet, facing the way it was drawn.
        #[unsafe(method(useDefault:))]
        fn use_default(&self, _sender: Option<&AnyObject>) {
            self.change(|settings| {
                settings.pet_picture = None;
                settings.pet_faces = Facing::Left;
            });
            pet_image::remove_unused(None);
            self.fill_in();
        }

        /// The tick box next to an app: chase it or not.
        #[unsafe(method(toggleApp:))]
        fn toggle_app(&self, sender: &NSButton) {
            let index = sender.tag() as usize;
            self.change(|settings| {
                if let Some(app) = settings.hostile_apps.get_mut(index) {
                    app.enabled = is_ticked(sender);
                }
            });
        }

        #[unsafe(method(removeApp:))]
        fn remove_app(&self, sender: &NSButton) {
            let index = sender.tag() as usize;
            self.change(|settings| {
                if index < settings.hostile_apps.len() {
                    settings.hostile_apps.remove(index);
                }
            });
            self.rebuild_app_list();
        }

        /// Opens a menu of the running apps, plus a way to pick one from a file.
        #[unsafe(method(showAddMenu:))]
        fn show_add_menu(&self, _sender: Option<&AnyObject>) {
            let mtm = self.mtm();
            let offered = {
                let settings = self.ivars().settings.borrow();
                // Apps that are listed already, or protected, aren't offered.
                app_picker::running_apps(|id| settings.is_listed(id) || is_protected(id))
            };

            let menu = NSMenu::new(mtm);
            if offered.is_empty() {
                // With no action, macOS greys the item out.
                menu.addItem(&menu_item("No other apps are open", None, self, 0, mtm));
            }
            for (index, app) in offered.iter().enumerate() {
                let action = Some(sel!(addRunningApp:));
                menu.addItem(&menu_item(&app.name, action, self, index, mtm));
            }
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            let choose = Some(sel!(chooseAppFile:));
            menu.addItem(&menu_item("Choose from Applications…", choose, self, 0, mtm));
            self.ivars().offered.replace(offered);

            // Drop the menu down from just under the button.
            let button = &self.controls().add_button;
            let below = NSPoint::new(0.0, button.bounds().size.height + 4.0);
            menu.popUpMenuPositioningItem_atLocation_inView(None, below, Some(button));
        }

        /// An app was picked from the "Add App…" menu.
        #[unsafe(method(addRunningApp:))]
        fn add_running_app(&self, sender: &NSMenuItem) {
            let picked = self.ivars().offered.take().into_iter().nth(sender.tag() as usize);
            if let Some(app) = picked {
                self.add_app(app);
            }
        }

        #[unsafe(method(chooseAppFile:))]
        fn choose_app_file(&self, _sender: Option<&AnyObject>) {
            if let Some(app) = app_picker::choose_app_file(self.mtm()) {
                self.add_app(app);
            }
        }
    }
);

impl SettingsWindow {
    /// Builds the window without showing it. `on_change` receives the new
    /// settings after every change.
    pub fn new(
        settings: Settings,
        on_change: impl Fn(&Settings) + 'static,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(SettingsState {
            settings: RefCell::new(settings),
            on_change: Box::new(on_change),
            window: OnceCell::new(),
            controls: OnceCell::new(),
            offered: RefCell::new(Vec::new()),
        });
        // SAFETY: calls NSObject's normal `init`.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        this.build();
        this
    }

    /// Shows the window in front, filled in with the current settings.
    pub fn show(&self) {
        self.fill_in();
        self.rebuild_app_list();
        self.window().makeKeyAndOrderFront(None);
        NSApplication::sharedApplication(self.mtm()).activate();
    }

    // ----- Building the window -----

    fn build(&self) {
        let mtm = self.mtm();
        let target: &AnyObject = self.as_ref();

        // --- Timer ---
        // Where each section starts in `rows`, to add space before it.
        let mut sections = Vec::new();
        let mut rows: Vec<Retained<NSView>> = vec![heading("Timer", mtm)];
        let mut numbers = Vec::new();
        for (tag, (name, unit, max)) in NUMBERS.iter().enumerate() {
            let field = NSTextField::textFieldWithString(ns_string!(""), mtm);
            field.setAlignment(NSTextAlignment::Right);
            // Send every keystroke, so nothing is lost if the window is
            // closed while typing.
            field.setContinuous(true);
            connect(&field, sel!(numberTyped:), target);
            field.setTag(tag as isize);
            fixed_width(&field, NUMBER_WIDTH);

            let stepper = NSStepper::new(mtm);
            stepper.setMinValue(1.0);
            stepper.setMaxValue(f64::from(*max));
            stepper.setValueWraps(false);
            connect(&stepper, sel!(stepperClicked:), target);
            stepper.setTag(tag as isize);

            rows.push(labelled_row(
                name,
                &[&field, &stepper, &label(unit, mtm)],
                mtm,
            ));
            numbers.push((field, stepper));
        }
        let auto_start = checkbox("Start the next phase automatically", target, mtm);
        let sound = checkbox("Play a sound when a phase ends", target, mtm);
        rows.push(indented(&auto_start, mtm));
        rows.push(indented(&sound, mtm));

        // --- Pet ---
        sections.push(rows.len());
        rows.push(heading("Pet", mtm));
        let show_pet = checkbox("Show the pet", target, mtm);
        rows.push(indented(&show_pet, mtm));
        let chase_apps = NSPopUpButton::new(mtm);
        for (title, _) in CHASE_CHOICES {
            chase_apps.addItemWithTitle(&NSString::from_str(title));
        }
        connect(&chase_apps, sel!(optionChanged:), target);
        rows.push(labelled_row("Chase apps", &[&chase_apps], mtm));

        // The box holds a `Weak` link back, as this object owns the box.
        let this = Weak::new(self);
        let on_drop = move |path| {
            if let Some(this) = this.load() {
                this.use_picture(path);
            }
        };
        let picture_well = PictureWell::new(PetPicture::default(), on_drop, mtm);
        fixed_width(&picture_well, WELL_SIZE);
        picture_well
            .heightAnchor()
            .constraintEqualToConstant(WELL_SIZE)
            .setActive(true);
        let picture_buttons = column(
            &[
                as_view(&button("Choose…", sel!(choosePicture:), target, mtm)),
                as_view(&button("Use Default", sel!(useDefault:), target, mtm)),
            ],
            4.0,
            mtm,
        );
        rows.push(labelled_row(
            "Picture",
            &[&picture_well, &picture_buttons],
            mtm,
        ));
        let hint = NSTextField::wrappingLabelWithString(&NSString::from_str(PICTURE_HINT), mtm);
        small_print(&hint);
        rows.push(indented(&hint, mtm));
        let pet_faces = NSPopUpButton::new(mtm);
        for (title, _) in FACE_CHOICES {
            pet_faces.addItemWithTitle(&NSString::from_str(title));
        }
        connect(&pet_faces, sel!(optionChanged:), target);
        rows.push(labelled_row("Picture faces", &[&pet_faces], mtm));

        // --- Distracting apps ---
        sections.push(rows.len());
        rows.push(heading("Distracting apps", mtm));
        let app_list = column(&[], 4.0, mtm);
        rows.push(app_list.clone().into_super());
        let add_button = button("Add App…", sel!(showAddMenu:), target, mtm);
        rows.push(add_button.clone().into_super().into_super());
        let warning = NSTextField::wrappingLabelWithString(&NSString::from_str(WARNING), mtm);
        small_print(&warning);
        warning.setPreferredMaxLayoutWidth(CONTENT_WIDTH);
        rows.push(warning.into_super().into_super());

        // --- Put it together ---
        let views: Vec<&NSView> = rows.iter().map(|view| &**view).collect();
        let content = column(&views, 8.0, mtm);
        // Extra space before each section except the first.
        for start in sections {
            content.setCustomSpacing_afterView(SECTION_SPACING, &rows[start - 1]);
        }
        content.setEdgeInsets(NSEdgeInsets {
            top: PADDING,
            left: PADDING,
            bottom: PADDING,
            right: PADDING,
        });
        fixed_width(&content, CONTENT_WIDTH + 2.0 * PADDING);

        let window = empty_window(mtm);
        window.setContentView(Some(&content));
        window.center();
        let _ = self.ivars().window.set(window);
        let _ = self.ivars().controls.set(Controls {
            numbers,
            auto_start,
            sound,
            show_pet,
            chase_apps,
            picture_well,
            pet_faces,
            app_list,
            add_button,
        });
    }

    /// Makes every control show the current settings.
    fn fill_in(&self) {
        let controls = self.controls();
        let mut settings = self.ivars().settings.borrow().clone();
        for (tag, (field, stepper)) in controls.numbers.iter().enumerate() {
            // Shown within the limits, as a 0 typed into the file means 1.
            let value = (*number_setting(&mut settings, tag)).clamp(1, NUMBERS[tag].2);
            field.setStringValue(&NSString::from_str(&value.to_string()));
            stepper.setIntegerValue(value as isize);
        }
        tick(&controls.auto_start, settings.auto_start);
        tick(&controls.sound, settings.sound);
        tick(&controls.show_pet, settings.show_pet);
        let chase = CHASE_CHOICES
            .iter()
            .position(|(_, choice)| *choice == settings.chase_apps)
            .unwrap_or(0);
        controls.chase_apps.selectItemAtIndex(chase as isize);
        let faces = FACE_CHOICES
            .iter()
            .position(|(_, choice)| *choice == settings.pet_faces)
            .unwrap_or(0);
        controls.pet_faces.selectItemAtIndex(faces as isize);
        controls
            .picture_well
            .set_picture(PetPicture::load(&settings));
    }

    /// Replaces the rows of the app list to match the settings, then makes
    /// the window fit them.
    fn rebuild_app_list(&self) {
        let mtm = self.mtm();
        let target: &AnyObject = self.as_ref();
        let list = &self.controls().app_list;
        for row in list.arrangedSubviews() {
            row.removeFromSuperview();
        }

        let settings = self.ivars().settings.borrow();
        if settings.hostile_apps.is_empty() {
            list.addArrangedSubview(&label("No apps yet. The pet leaves everything alone.", mtm));
        }
        for (index, app) in settings.hostile_apps.iter().enumerate() {
            let enabled = checkbox(&app.name, target, mtm);
            // SAFETY: `toggleApp:` is defined above and accepts a button.
            unsafe { enabled.setAction(Some(sel!(toggleApp:))) };
            enabled.setTag(index as isize);
            enabled.setToolTip(Some(&NSString::from_str(&app.bundle_id)));
            tick(&enabled, app.enabled);

            let remove = button("Remove", sel!(removeApp:), target, mtm);
            remove.setTag(index as isize);

            // The name sits on the left and Remove on the right-hand edge.
            let row = NSStackView::new(mtm);
            row.addView_inGravity(&enabled, NSStackViewGravity::Leading);
            row.addView_inGravity(&remove, NSStackViewGravity::Trailing);
            fixed_width(&row, CONTENT_WIDTH);
            list.addArrangedSubview(&row);
        }
        drop(settings);
        self.fit_window();
    }

    /// Resizes the window to its contents, keeping its top edge in place.
    fn fit_window(&self) {
        let window = self.window();
        let Some(content) = window.contentView() else {
            return;
        };
        let frame = window.frame();
        let top_left = NSPoint::new(frame.origin.x, frame.origin.y + frame.size.height);
        window.setContentSize(content.fittingSize());
        window.setFrameTopLeftPoint(top_left);
    }

    // ----- Changing the settings -----

    /// Changes the settings with `edit`, then passes them on to `app.rs`.
    fn change(&self, edit: impl FnOnce(&mut Settings)) {
        let new = {
            let mut settings = self.ivars().settings.borrow_mut();
            edit(&mut settings);
            settings.clone()
        };
        (self.ivars().on_change)(&new);
    }

    /// Sets one of the numbers, kept within its limits.
    fn set_number(&self, tag: usize, value: u32) {
        let Some((_, _, max)) = NUMBERS.get(tag) else {
            return;
        };
        let value = value.clamp(1, *max);
        self.controls().numbers[tag]
            .1
            .setIntegerValue(value as isize);
        self.change(|settings| *number_setting(settings, tag) = value);
    }

    /// Copies a picture in and makes it the pet, or explains why it can't.
    fn use_picture(&self, path: PathBuf) {
        match pet_image::import(&path) {
            Ok(name) => {
                self.change(|settings| settings.pet_picture = Some(name.clone()));
                // The pet has loaded the new picture by now, so the old copy
                // can go.
                pet_image::remove_unused(Some(&name));
                self.fill_in();
            }
            Err(error) => {
                app_picker::show_problem("That picture can't be used", &error.explain(), self.mtm())
            }
        }
    }

    /// Adds an app to the list, or explains why it can't be.
    fn add_app(&self, app: Candidate) {
        let result = self
            .ivars()
            .settings
            .borrow_mut()
            .add_hostile_app(&app.name, &app.bundle_id);
        match result {
            Ok(()) => {
                self.change(|_| {}); // Already added above; just pass it on.
                self.rebuild_app_list();
            }
            Err(AddAppError::Protected) => app_picker::show_problem(
                &format!("The pet won't chase {}", app.name),
                "It is part of macOS, and closing it could break your desktop.",
                self.mtm(),
            ),
            Err(AddAppError::AlreadyListed) => app_picker::show_problem(
                &format!("{} is already on the list", app.name),
                "Its tick box turns chasing it on and off.",
                self.mtm(),
            ),
        }
    }

    fn window(&self) -> &NSWindow {
        self.ivars().window.get().expect("set in `new`")
    }

    fn controls(&self) -> &Controls {
        self.ivars().controls.get().expect("set in `new`")
    }
}

// ----- Small helpers -----

/// Creates the window, with a title bar and close button only.
fn empty_window(mtm: MainThreadMarker) -> Retained<NSWindow> {
    let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
    let frame = NSRect::new(NSPoint::ZERO, NSSize::new(CONTENT_WIDTH, 400.0));
    // SAFETY: a normal window with valid settings.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            style,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // Keep the window when closed, so it can be reopened. SAFETY:
    // `SettingsWindow` owns it and frees it normally.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(ns_string!("Sturdy+ Settings"));
    window
}

/// A column of views, left-aligned.
fn column(views: &[&NSView], spacing: f64, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack.setSpacing(spacing);
    stack
}

/// A row with a name on the left, lined up with the other rows.
fn labelled_row(name: &str, controls: &[&NSView], mtm: MainThreadMarker) -> Retained<NSView> {
    let name = label(name, mtm);
    fixed_width(&name, LABEL_WIDTH);
    let mut views = vec![as_view(&name)];
    views.extend_from_slice(controls);
    NSStackView::stackViewWithViews(&NSArray::from_slice(&views), mtm).into_super()
}

/// A row that starts where the boxes in `labelled_row` start.
fn indented(view: &NSView, mtm: MainThreadMarker) -> Retained<NSView> {
    let row = NSStackView::stackViewWithViews(&NSArray::from_slice(&[view]), mtm);
    // The gap between views in a row, which `labelled_row` also has after
    // its name.
    let gap = row.spacing();
    row.setEdgeInsets(NSEdgeInsets {
        top: 0.0,
        left: LABEL_WIDTH + gap,
        bottom: 0.0,
        right: 0.0,
    });
    row.into_super()
}

/// A bold section title.
fn heading(text: &str, mtm: MainThreadMarker) -> Retained<NSView> {
    let heading = label(text, mtm);
    heading.setFont(Some(
        &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
    ));
    heading.into_super().into_super()
}

fn label(text: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    NSTextField::labelWithString(&NSString::from_str(text), mtm)
}

/// A tick box that reports to `optionChanged:` unless changed afterwards.
fn checkbox(title: &str, target: &AnyObject, mtm: MainThreadMarker) -> Retained<NSButton> {
    // SAFETY: `target` is a `SettingsWindow`, which has `optionChanged:`.
    unsafe {
        NSButton::checkboxWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(sel!(optionChanged:)),
            mtm,
        )
    }
}

fn button(
    title: &str,
    action: Sel,
    target: &AnyObject,
    mtm: MainThreadMarker,
) -> Retained<NSButton> {
    // SAFETY: `target` is a `SettingsWindow`, which has every action used here.
    unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(action),
            mtm,
        )
    }
}

/// A menu item that calls `action` on `target`. The tag says which one it is.
fn menu_item(
    title: &str,
    action: Option<Sel>,
    target: &AnyObject,
    tag: usize,
    mtm: MainThreadMarker,
) -> Retained<NSMenuItem> {
    // SAFETY: every action used here is defined above and accepts a menu item.
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            action,
            ns_string!(""),
        )
    };
    // SAFETY: as above.
    unsafe { item.setTarget(Some(target)) };
    item.setTag(tag as isize);
    item
}

/// Sends a control's changes to `action` on `target`.
fn connect(control: &objc2_app_kit::NSControl, action: Sel, target: &AnyObject) {
    // SAFETY: `target` is a `SettingsWindow`, which has every action used here.
    unsafe {
        control.setTarget(Some(target));
        control.setAction(Some(action));
    }
}

/// Makes a label small and grey, for notes.
fn small_print(label: &NSTextField) {
    label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    label.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
}

/// Asks the user to pick a picture file. `None` if they cancel.
fn choose_picture_file(mtm: MainThreadMarker) -> Option<PathBuf> {
    let panel = objc2_app_kit::NSOpenPanel::openPanel(mtm);
    panel.setMessage(Some(ns_string!("Choose a picture for the pet")));
    panel.setPrompt(Some(ns_string!("Use Picture")));
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    let types: Vec<_> = FILE_TYPES
        .iter()
        .map(|kind| NSString::from_str(kind))
        .collect();
    // See `app_picker.rs` for why this older way is used.
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&types)));
    if panel.runModal() != objc2_app_kit::NSModalResponseOK {
        return None;
    }
    Some(PathBuf::from(panel.URL()?.path()?.to_string()))
}

fn fixed_width(view: &NSView, width: f64) {
    view.widthAnchor()
        .constraintEqualToConstant(width)
        .setActive(true);
}

fn as_view<T: AsRef<NSView>>(item: &T) -> &NSView {
    item.as_ref()
}

fn is_ticked(checkbox: &NSButton) -> bool {
    checkbox.state() == NSControlStateValueOn
}

fn tick(checkbox: &NSButton, ticked: bool) {
    checkbox.setState(if ticked {
        NSControlStateValueOn
    } else {
        NSControlStateValueOff
    });
}
