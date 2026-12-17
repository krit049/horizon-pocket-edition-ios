//! Controllers on iPhone and iPad: Apple's GameController framework, which pairs and reads every pad iOS
//! supports (DualSense, DualShock 4, Xbox, MFi), and the other UIKit services the game needs. The game's
//! libraries forbid `unsafe`, so the Objective-C calls live here and the game sees plain values. GameController keeps its state current on the main thread's run
//! loop, which is the one winit runs, so reading a pad is reading properties: no event queue to drain.
//! Elsewhere the functions report no controllers.

pub mod voice;

/// One controller iOS has paired.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Controller {
    /// The vendor's name for it, when it gives one.
    pub name: Option<String>,
    /// iOS's product category: "DualSense", "DualShock 4", "Xbox One", "Switch Pro Controller"...
    pub category: String,
    /// It has the full gamepad profile (two sticks, four face buttons, shoulders and triggers).
    pub gamepad: bool,
}

/// The active pad's inputs: sticks -1..1 with up positive, triggers 0..1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub category: String,
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub left_shoulder: bool,
    pub right_shoulder: bool,
    /// The left one of the middle buttons (View, Share, Create, minus); not every pad has it.
    pub options: bool,
    /// The right one (Menu, Options, plus).
    pub menu: bool,
    pub left_stick_button: bool,
    pub right_stick_button: bool,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    pub left_stick: [f32; 2],
    pub right_stick: [f32; 2],
    pub triggers: [f32; 2],
}

/// Horizon PE: the game's sound beside other apps' (audio_session.rs).
pub mod audio_session;

#[cfg(target_os = "ios")]
mod ios {
    use super::{Controller, Snapshot};
    use objc2_game_controller::{
        GCController, GCControllerButtonInput, GCDevice, GCExtendedGamepad,
    };

    pub fn controllers() -> Vec<Controller> {
        // SAFETY: class and property reads of GameController objects, which iOS keeps alive while listed.
        unsafe {
            GCController::controllers()
                .iter()
                .map(|c| Controller {
                    name: c.vendorName().map(|n| n.to_string()),
                    category: c.productCategory().to_string(),
                    gamepad: c.extendedGamepad().is_some(),
                })
                .collect()
        }
    }

    fn pressed(button: Option<objc2::rc::Retained<GCControllerButtonInput>>) -> bool {
        // SAFETY: a property read of a live button.
        button.is_some_and(|b| unsafe { b.isPressed() })
    }

    pub fn active() -> Option<Snapshot> {
        // SAFETY: as above; every object is retained for the length of the read.
        unsafe {
            let gamepad = |c: &GCController| c.extendedGamepad().is_some();
            let controller = GCController::current()
                .filter(|c| gamepad(c))
                .or_else(|| GCController::controllers().iter().find(|c| gamepad(c)))?;
            let pad: objc2::rc::Retained<GCExtendedGamepad> = controller.extendedGamepad()?;
            let dpad = pad.dpad();
            let (left, right) = (pad.leftThumbstick(), pad.rightThumbstick());
            Some(Snapshot {
                category: controller.productCategory().to_string(),
                a: pressed(Some(pad.buttonA())),
                b: pressed(Some(pad.buttonB())),
                x: pressed(Some(pad.buttonX())),
                y: pressed(Some(pad.buttonY())),
                left_shoulder: pressed(Some(pad.leftShoulder())),
                right_shoulder: pressed(Some(pad.rightShoulder())),
                options: pressed(pad.buttonOptions()),
                menu: pressed(Some(pad.buttonMenu())),
                left_stick_button: pressed(pad.leftThumbstickButton()),
                right_stick_button: pressed(pad.rightThumbstickButton()),
                dpad_up: pressed(Some(dpad.up())),
                dpad_down: pressed(Some(dpad.down())),
                dpad_left: pressed(Some(dpad.left())),
                dpad_right: pressed(Some(dpad.right())),
                left_stick: [left.xAxis().value(), left.yAxis().value()],
                right_stick: [right.xAxis().value(), right.yAxis().value()],
                triggers: [pad.leftTrigger().value(), pad.rightTrigger().value()],
            })
        }
    }
}

/// Every controller iOS has paired.
pub fn controllers() -> Vec<Controller> {
    #[cfg(target_os = "ios")]
    return ios::controllers();
    #[cfg(not(target_os = "ios"))]
    Vec::new()
}

/// The pad that drives the game, read now: the one iOS last saw used, else the first with a full gamepad
/// profile. `None` when no such pad is connected.
pub fn active() -> Option<Snapshot> {
    #[cfg(target_os = "ios")]
    return ios::active();
    #[cfg(not(target_os = "ios"))]
    None
}

/// Whether an external keyboard is currently attached (main-thread UIKit input use only).
pub fn keyboard_connected() -> bool {
    #[cfg(target_os = "ios")]
    // SAFETY: a read-only GameController class property, on the game's main thread.
    return unsafe { objc2_game_controller::GCKeyboard::coalescedKeyboard().is_some() };
    #[cfg(not(target_os = "ios"))]
    false
}

/// Whether a hardware mouse is currently attached (main-thread UIKit input use only).
pub fn mouse_connected() -> bool {
    #[cfg(target_os = "ios")]
    // SAFETY: a read-only GameController class property, on the game's main thread.
    return unsafe { !objc2_game_controller::GCMouse::mice().is_empty() };
    #[cfg(not(target_os = "ios"))]
    false
}

/// Read iPadOS/iOS text when a game edit shortcut explicitly requests paste.
/// `None` means the caller is not on UIKit's main thread; no pasteboard access is attempted.
pub fn clipboard_text() -> Option<String> {
    #[cfg(target_os = "ios")]
    {
        let _main = objc2::MainThreadMarker::new()?;
        let board = objc2_ui_kit::UIPasteboard::generalPasteboard();
        // SAFETY: UIKit is accessed on its main thread and the retained NSString
        // is converted to owned text before returning to the caller.
        Some(unsafe { board.string() }.map_or_else(String::new, |s| s.to_string()))
    }
    #[cfg(not(target_os = "ios"))]
    None
}

// ---- haptic feedback ----

// `initWithStyle:` is deprecated from iOS 17.5 in favour of a view-bound generator; the app supports
// iOS 15, where only it exists.

/// A light tap — button presses.
#[allow(deprecated)]
pub fn haptic_light() {
    #[cfg(target_os = "ios")]
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        use objc2_ui_kit::{UIImpactFeedbackGenerator, UIImpactFeedbackStyle};
        let feedback =
            UIImpactFeedbackGenerator::initWithStyle(mtm.alloc(), UIImpactFeedbackStyle::Light);
        feedback.impactOccurred();
    }
}

/// A medium tap — toggle activations.
#[allow(deprecated)]
pub fn haptic_medium() {
    #[cfg(target_os = "ios")]
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        use objc2_ui_kit::{UIImpactFeedbackGenerator, UIImpactFeedbackStyle};
        let feedback =
            UIImpactFeedbackGenerator::initWithStyle(mtm.alloc(), UIImpactFeedbackStyle::Medium);
        feedback.impactOccurred();
    }
}

/// A rigid tap — joystick forward lock engaging.
#[allow(deprecated)]
pub fn haptic_rigid() {
    #[cfg(target_os = "ios")]
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        use objc2_ui_kit::{UIImpactFeedbackGenerator, UIImpactFeedbackStyle};
        let feedback =
            UIImpactFeedbackGenerator::initWithStyle(mtm.alloc(), UIImpactFeedbackStyle::Rigid);
        feedback.impactOccurred();
    }
}

/// A selection tick — hotbar slide.
pub fn haptic_selection() {
    #[cfg(target_os = "ios")]
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        use objc2_ui_kit::UISelectionFeedbackGenerator;
        let feedback = UISelectionFeedbackGenerator::new(mtm);
        feedback.selectionChanged();
    }
}

/// Write text copied by the game to the iOS system pasteboard. False off UIKit's main thread.
pub fn set_clipboard_text(text: &str) -> bool {
    #[cfg(target_os = "ios")]
    if let Some(_main) = objc2::MainThreadMarker::new() {
        let board = objc2_ui_kit::UIPasteboard::generalPasteboard();
        let text = objc2_foundation::NSString::from_str(text);
        // SAFETY: main-thread UIKit access; the string stays alive throughout
        // the call and UIPasteboard copies its value.
        unsafe { board.setString(Some(&text)) };
        return true;
    }
    let _ = text;
    false
}

// ---- the rest of UIKit the game needs: the screen, the keyboard, URLs, Photos, motion, Keychain ----

#[cfg(target_os = "ios")]
mod uikit {
    use objc2::{
        MainThreadMarker, class,
        encode::{Encode, Encoding},
        msg_send,
        rc::Retained,
        runtime::AnyObject,
    };
    use objc2_foundation::NSString;
    use std::ffi::c_void;

    mod picker;
    pub use picker::{export, notice, pick, presenting, share};

    // Full CoreGraphics layouts, though only some fields are read.
    #[allow(dead_code)]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: f64,
        y: f64,
    }
    // SAFETY: CoreGraphics' CGPoint, two CGFloats (doubles on every 64-bit Apple target).
    unsafe impl Encode for Point {
        const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    }
    #[allow(dead_code)]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Size {
        width: f64,
        height: f64,
    }
    // SAFETY: CoreGraphics' CGSize.
    unsafe impl Encode for Size {
        const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        origin: Point,
        size: Size,
    }
    // SAFETY: CoreGraphics' CGRect, a CGPoint then a CGSize.
    unsafe impl Encode for Rect {
        const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]);
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RotationRate {
        x: f64,
        y: f64,
        z: f64,
    }
    // SAFETY: CoreMotion's CMRotationRate, an anonymous struct of three doubles.
    unsafe impl Encode for RotationRate {
        const ENCODING: Encoding =
            Encoding::Struct("?", &[f64::ENCODING, f64::ENCODING, f64::ENCODING]);
    }

    fn application() -> Option<Retained<AnyObject>> {
        MainThreadMarker::new()?;
        // SAFETY: a UIKit class property, on the main thread.
        unsafe { msg_send![class!(UIApplication), sharedApplication] }
    }

    fn key_window() -> Option<Retained<AnyObject>> {
        let app = application()?;
        // SAFETY: a property of the live application object, on the main thread.
        unsafe { msg_send![&*app, keyWindow] }
    }

    /// winit's view: the key window's root view controller's view.
    fn root_view() -> Option<Retained<AnyObject>> {
        let window = key_window()?;
        // SAFETY: properties of the live key window and its controller, on the main thread.
        unsafe {
            let controller: Option<Retained<AnyObject>> = msg_send![&*window, rootViewController];
            let controller = controller?;
            msg_send![&*controller, view]
        }
    }

    /// `CAFrameRateRange`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FrameRateRange {
        minimum: f32,
        maximum: f32,
        preferred: f32,
    }

    // SAFETY: the layout of `CAFrameRateRange`: three `float`s.
    unsafe impl Encode for FrameRateRange {
        const ENCODING: Encoding = Encoding::Struct(
            "CAFrameRateRange",
            &[f32::ENCODING, f32::ENCODING, f32::ENCODING],
        );
    }

    #[link(name = "Foundation", kind = "framework")]
    unsafe extern "C" {
        static NSRunLoopCommonModes: *mut AnyObject;
    }

    thread_local! {
        /// The display link `request_high_frame_rate` made and the screen's highest rate:
        /// `prefer_frame_rate` asks it for another, `display_frame_rate` reads its own.
        static LINK: std::cell::RefCell<Option<(Retained<AnyObject>, f32)>> =
            const { std::cell::RefCell::new(None) };
    }

    /// Asks Core Animation for the screen's highest frame rate, once, for the whole run: a
    /// display link whose preferred frame rate range is the screen's maximum. Without one in
    /// the app an iPhone with a 120 Hz screen shows it at 60 whatever the game draws
    /// (`CADisableMinimumFrameDurationOnPhone` in the Info.plist only allows more). The rate
    /// asked for, or `None` when it was asked before or could not be.
    pub fn request_high_frame_rate() -> Option<i64> {
        static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        MainThreadMarker::new()?;
        if ASKED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        // SAFETY: UIKit's, Core Animation's and Foundation's documented methods with the
        // argument types they take, on the main thread; a nil result ends the call before it
        // is used. The link and its target live for the whole run (the run loop keeps the
        // link, the link its target). Any object answers `hash`: the link only needs a target
        // that takes its call.
        unsafe {
            let screen: Option<Retained<AnyObject>> = msg_send![class!(UIScreen), mainScreen];
            let screen = screen?;
            let max: isize = msg_send![&*screen, maximumFramesPerSecond];
            let target: Option<Retained<AnyObject>> = msg_send![class!(NSObject), new];
            let target = target?;
            let link: Option<Retained<AnyObject>> = msg_send![
                class!(CADisplayLink),
                displayLinkWithTarget: &*target,
                selector: objc2::sel!(hash)
            ];
            let link = link?;
            let rate = max.max(60) as f32;
            let range = FrameRateRange {
                minimum: 60.0_f32.min(rate),
                maximum: rate,
                preferred: rate,
            };
            let _: () = msg_send![&*link, setPreferredFrameRateRange: range];
            let run_loop: Option<Retained<AnyObject>> = msg_send![class!(NSRunLoop), mainRunLoop];
            let run_loop = run_loop?;
            let _: () = msg_send![&*link, addToRunLoop: &*run_loop, forMode: NSRunLoopCommonModes];
            LINK.with(|slot| *slot.borrow_mut() = Some((link, rate)));
            Some(max.max(60) as i64)
        }
    }

    /// Asks the display link for `rate` frames a second instead, the screen's highest at
    /// most: a ProMotion screen refreshes at it, or at the nearest rate above it that it has.
    /// False before `request_high_frame_rate` made the link, or off the main thread.
    pub fn prefer_frame_rate(rate: f32) -> bool {
        if MainThreadMarker::new().is_none() || !rate.is_finite() {
            return false;
        }
        LINK.with(|slot| {
            let slot = slot.borrow();
            let Some((link, max)) = slot.as_ref() else {
                return false;
            };
            let rate = rate.clamp(1.0, *max);
            // Never below the rate: the cap is a most, and a screen slower than it would be
            // a lower cap.
            let range = FrameRateRange {
                minimum: rate,
                maximum: *max,
                preferred: rate,
            };
            // SAFETY: the live display link's documented setter with the struct it takes, on
            // the main thread.
            unsafe {
                let _: () = msg_send![&**link, setPreferredFrameRateRange: range];
            }
            true
        })
    }

    /// The display link's rate as it runs, frames a second: the time from its last refresh to
    /// its next. `None` before it has run once, without one, or off the main thread.
    pub fn display_frame_rate() -> Option<f64> {
        MainThreadMarker::new()?;
        LINK.with(|slot| {
            let slot = slot.borrow();
            let (link, _) = slot.as_ref()?;
            // SAFETY: a `CFTimeInterval` property of the live display link, on the main thread.
            let at: f64 = unsafe { msg_send![&**link, timestamp] };
            // SAFETY: as above.
            let next: f64 = unsafe { msg_send![&**link, targetTimestamp] };
            let period = next - at;
            (period > 0.001 && period < 1.0).then(|| 1.0 / period)
        })
    }

    pub fn screen_scale() -> Option<f64> {
        MainThreadMarker::new()?;
        // SAFETY: UIScreen class and property reads, on the main thread.
        unsafe {
            let screen: Option<Retained<AnyObject>> = msg_send![class!(UIScreen), mainScreen];
            let screen = screen?;
            let scale: f64 = msg_send![&*screen, scale];
            Some(scale)
        }
    }

    pub fn interface_rotation() -> Option<i32> {
        let window = key_window()?;
        // SAFETY: properties of the live key window and its scene, on the main thread.
        unsafe {
            let scene: Option<Retained<AnyObject>> = msg_send![&*window, windowScene];
            let scene = scene?;
            let orientation: isize = msg_send![&*scene, interfaceOrientation];
            Some(match orientation {
                3 => 1, // landscape right: the top of the device to the left
                2 => 2, // portrait upside down
                4 => 3, // landscape left
                _ => 0,
            })
        }
    }

    /// `UIEdgeInsets`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct EdgeInsets {
        top: f64,
        left: f64,
        bottom: f64,
        right: f64,
    }
    // SAFETY: UIKit's UIEdgeInsets, four CGFloats: top, left, bottom, right.
    unsafe impl Encode for EdgeInsets {
        const ENCODING: Encoding = Encoding::Struct(
            "UIEdgeInsets",
            &[f64::ENCODING, f64::ENCODING, f64::ENCODING, f64::ENCODING],
        );
    }

    pub fn view_insets(housing_only: bool) -> Option<[u32; 4]> {
        let view = root_view()?;
        // SAFETY: properties of the live view, on the main thread.
        let (insets, scale) = unsafe {
            let insets: EdgeInsets = msg_send![&*view, safeAreaInsets];
            let scale: f64 = msg_send![&*view, contentScaleFactor];
            (insets, scale)
        };
        let pixels = |points: f64| (points.max(0.0) * scale).round() as u32;
        let edges = [
                pixels(insets.left),
                pixels(insets.top),
                pixels(insets.right),
                pixels(insets.bottom),
        ];
        if !housing_only { return Some(edges); }
        Some(super::housing_insets(
            edges,
            interface_rotation().unwrap_or(0),
            pixels(HOUSING_POINTS),
        ))
    }

    /// A top inset this tall or taller is a sensor housing (the notch, the Dynamic Island): a
    /// status bar alone is 20 to 24 points.
    const HOUSING_POINTS: f64 = 30.0;

    pub fn keyboard_top() -> Option<u32> {
        let view = root_view()?;
        // SAFETY: properties of the live view and of its keyboard layout guide (iOS 15+).
        unsafe {
            let guide: Option<Retained<AnyObject>> = msg_send![&*view, keyboardLayoutGuide];
            let guide = guide?;
            let frame: Rect = msg_send![&*guide, layoutFrame];
            let bounds: Rect = msg_send![&*view, bounds];
            let scale: f64 = msg_send![&*view, contentScaleFactor];
            // Closed (or floating), the guide is only the bottom safe-area inset.
            if frame.size.height < 60.0 || frame.origin.y >= bounds.size.height {
                return None;
            }
            Some((frame.origin.y.max(0.0) * scale).round() as u32)
        }
    }

    pub fn open_url(url: &str) -> bool {
        let Some(app) = application() else {
            return false;
        };
        let text = NSString::from_str(url);
        // SAFETY: main-thread UIKit calls with live objects; openURL accepts a nil completion.
        unsafe {
            let url: Option<Retained<AnyObject>> = msg_send![class!(NSURL), URLWithString: &*text];
            let Some(url) = url else {
                return false;
            };
            let options: Option<Retained<AnyObject>> = msg_send![class!(NSDictionary), dictionary];
            let Some(options) = options else {
                return false;
            };
            let completion: *const c_void = std::ptr::null();
            let _: () = msg_send![
                &*app,
                openURL: &*url,
                options: &*options,
                completionHandler: completion
            ];
        }
        true
    }

    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" {
        fn UIImageWriteToSavedPhotosAlbum(
            image: *const c_void,
            target: *const c_void,
            selector: *const c_void,
            context: *mut c_void,
        );
    }

    pub fn save_to_photos(path: &str) -> bool {
        if MainThreadMarker::new().is_none() {
            return false;
        }
        let path = NSString::from_str(path);
        // SAFETY: main thread; UIKit retains the image until it has been written.
        unsafe {
            let image: Option<Retained<AnyObject>> =
                msg_send![class!(UIImage), imageWithContentsOfFile: &*path];
            let Some(image) = image else {
                return false;
            };
            UIImageWriteToSavedPhotosAlbum(
                Retained::as_ptr(&image).cast(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
            );
        }
        true
    }

    pub fn power() -> Option<(bool, isize)> {
        // SAFETY: NSProcessInfo is thread-safe; plain property reads.
        unsafe {
            let info: Option<Retained<AnyObject>> = msg_send![class!(NSProcessInfo), processInfo];
            let info = info?;
            let low: bool = msg_send![&*info, isLowPowerModeEnabled];
            // Horizon PE (NoThermal): the game reads the device as cool always, so it never
            // draws fewer frames or leaves the clouds out when the device is hot.
            let _thermal: isize = msg_send![&*info, thermalState];
            Some((low, 0))
        }
    }

    #[link(name = "CoreMotion", kind = "framework")]
    unsafe extern "C" {}

    thread_local! {
        static MOTION: std::cell::RefCell<Option<Retained<AnyObject>>> =
            const { std::cell::RefCell::new(None) };
    }

    pub fn gyro_start() -> bool {
        MOTION.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_some() {
                return true;
            }
            // SAFETY: one CMMotionManager, created, configured and read on this thread.
            unsafe {
                let manager: Option<Retained<AnyObject>> = msg_send![class!(CMMotionManager), new];
                let Some(manager) = manager else {
                    return false;
                };
                let available: bool = msg_send![&*manager, isGyroAvailable];
                if !available {
                    return false;
                }
                let _: () = msg_send![&*manager, setGyroUpdateInterval: 0.01f64];
                let _: () = msg_send![&*manager, startGyroUpdates];
                *slot = Some(manager);
            }
            true
        })
    }

    pub fn gyro_stop() {
        if let Some(manager) = MOTION.with(|slot| slot.borrow_mut().take()) {
            // SAFETY: the manager this thread started.
            let _: () = unsafe { msg_send![&*manager, stopGyroUpdates] };
        }
    }

    pub fn gyro_sample() -> Option<([f32; 3], f64)> {
        MOTION.with(|slot| {
            let slot = slot.borrow();
            let manager = slot.as_ref()?;
            // SAFETY: property reads of the live manager and its latest sample.
            unsafe {
                let data: Option<Retained<AnyObject>> = msg_send![&**manager, gyroData];
                let data = data?;
                let rate: RotationRate = msg_send![&*data, rotationRate];
                let time: f64 = msg_send![&*data, timestamp];
                Some(([rate.x as f32, rate.y as f32, rate.z as f32], time))
            }
        })
    }

    /// How far the software keyboard covers the game view from the bottom, in its pixels; `None`
    /// while it is closed or floating.
    pub fn keyboard_height() -> Option<u32> {
        let view = root_view()?;
        // SAFETY: properties of the live view and of its keyboard layout guide (iOS 15+).
        unsafe {
            let guide: Option<Retained<AnyObject>> = msg_send![&*view, keyboardLayoutGuide];
            let guide = guide?;
            let frame: Rect = msg_send![&*guide, layoutFrame];
            let bounds: Rect = msg_send![&*view, bounds];
            let scale: f64 = msg_send![&*view, contentScaleFactor];
            if frame.size.height < 60.0 || frame.origin.y >= bounds.size.height {
                return None;
            }
            let covered = bounds.size.height - frame.origin.y.max(0.0);
            Some((covered * scale).round() as u32)
        }
    }

    pub fn physical_memory() -> Option<u64> {
        // SAFETY: NSProcessInfo is thread-safe; a plain property read.
        unsafe {
            let info: Option<Retained<AnyObject>> = msg_send![class!(NSProcessInfo), processInfo];
            let info = info?;
            let bytes: u64 = msg_send![&*info, physicalMemory];
            Some(bytes)
        }
    }

    /// `struct malloc_statistics_t` (malloc/malloc.h), every field.
    #[allow(dead_code)]
    #[repr(C)]
    #[derive(Default)]
    struct MallocStatistics {
        blocks_in_use: u32,
        size_in_use: usize,
        max_size_in_use: usize,
        size_allocated: usize,
    }

    unsafe extern "C" {
        fn malloc_zone_statistics(zone: *mut c_void, stats: *mut MallocStatistics);
        fn os_proc_available_memory() -> usize;
    }

    pub fn heap_in_use() -> u64 {
        let mut stats = MallocStatistics::default();
        // SAFETY: a null zone sums every zone into the struct passed.
        unsafe { malloc_zone_statistics(std::ptr::null_mut(), &mut stats) };
        stats.size_in_use as u64
    }

    pub fn available_memory() -> u64 {
        // SAFETY: takes nothing (iOS 13+).
        unsafe { os_proc_available_memory() as u64 }
    }

    unsafe extern "C" {
        static _dispatch_source_type_memorypressure: u8;
        fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut c_void;
        fn dispatch_source_create(
            type_: *const c_void,
            handle: usize,
            mask: usize,
            queue: *mut c_void,
        ) -> *mut c_void;
        fn dispatch_set_context(object: *mut c_void, context: *mut c_void);
        fn dispatch_source_set_event_handler_f(
            source: *mut c_void,
            handler: extern "C" fn(*mut c_void),
        );
        fn dispatch_source_get_data(source: *mut c_void) -> usize;
        fn dispatch_resume(object: *mut c_void);
    }

    /// The last memory-pressure event: 0 normal (or unwatched), 1 warning, 2 critical.
    static PRESSURE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    static PRESSURE_WATCH: std::sync::Once = std::sync::Once::new();

    extern "C" fn pressure_event(context: *mut c_void) {
        // SAFETY: the context is the source this module created; reading its data is the
        // handler's purpose. 0x02 is WARN, 0x04 CRITICAL, anything else normal.
        let data = unsafe { dispatch_source_get_data(context) };
        let level = if data & 0x04 != 0 {
            2
        } else if data & 0x02 != 0 {
            1
        } else {
            0
        };
        PRESSURE.store(level, std::sync::atomic::Ordering::Relaxed);
    }

    /// Watches the system's memory pressure on a queue of its own (libdispatch's memory
    /// pressure source): unlike the event loop's warnings, its handler runs while the main
    /// thread hitches. Once a process; the source lives as long as it.
    pub fn watch_memory_pressure() {
        PRESSURE_WATCH.call_once(|| {
            // SAFETY: the global queue outlives the process; a null source is left
            // unwatched; the source is leaked on purpose and the handler only stores a byte.
            unsafe {
                let queue = dispatch_get_global_queue(0, 0);
                let source = dispatch_source_create(
                    std::ptr::addr_of!(_dispatch_source_type_memorypressure).cast::<c_void>(),
                    0,
                    0x07,
                    queue,
                );
                if source.is_null() {
                    return;
                }
                dispatch_set_context(source, source);
                dispatch_source_set_event_handler_f(source, pressure_event);
                dispatch_resume(source);
            }
        });
    }

    /// The watched pressure: 0 normal, 1 warning, 2 critical.
    pub fn memory_pressure() -> u8 {
        PRESSURE.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn app_version() -> Option<String> {
        let key = NSString::from_str("CFBundleShortVersionString");
        // SAFETY: NSBundle is thread-safe; the Info.plist's value is an NSString.
        unsafe {
            let bundle: Option<Retained<AnyObject>> = msg_send![class!(NSBundle), mainBundle];
            let bundle = bundle?;
            let version: Option<Retained<NSString>> =
                msg_send![&*bundle, objectForInfoDictionaryKey: &*key];
            version.map(|v| v.to_string())
        }
    }

    thread_local! {
        /// Background time asked for, by the reason it was asked for (the main thread's: every
        /// call ends up there).
        static TASKS: std::cell::RefCell<Vec<(String, usize)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    /// `UIBackgroundTaskInvalid`.
    const NO_TASK: usize = 0;

    /// Runs `work` on the main thread, soon (GCD's main queue): UIKit's calls are the main
    /// thread's, and the game's threads ask for background time and give it back too.
    fn on_main(work: Box<dyn FnOnce() + Send>) {
        unsafe extern "C" {
            static _dispatch_main_q: u8;
            fn dispatch_async_f(
                queue: *const c_void,
                context: *mut c_void,
                work: extern "C" fn(*mut c_void),
            );
        }
        extern "C" fn run(context: *mut c_void) {
            // SAFETY: the box `on_main` leaked for this one call.
            let work = unsafe { Box::from_raw(context.cast::<Box<dyn FnOnce() + Send>>()) };
            work();
        }
        let context = Box::into_raw(Box::new(work)).cast::<c_void>();
        // SAFETY: the main queue lives as long as the process; `run` takes the box back once.
        unsafe {
            dispatch_async_f(
                std::ptr::addr_of!(_dispatch_main_q).cast::<c_void>(),
                context,
                run,
            )
        };
    }

    /// Gives the background time asked for as `reason` back, if it is still held.
    fn end_task(app: &AnyObject, reason: &str) {
        let held = TASKS.with(|t| t.borrow().iter().position(|(r, _)| r == reason));
        if let Some(at) = held {
            let (_, task) = TASKS.with(|t| t.borrow_mut().remove(at));
            // SAFETY: a task this app began and has not ended, on the main thread.
            let _: () = unsafe { msg_send![app, endBackgroundTask: task] };
        }
    }

    pub fn background_task(reason: &str, on: bool) {
        let Some(app) = application() else {
            // Another thread: the main thread does it. Ending the time from the thread that
            // finished the work never reached UIKit before, and iOS ends an app whose time
            // runs out unreturned.
            let reason = reason.to_owned();
            on_main(Box::new(move || background_task(&reason, on)));
            return;
        };
        let held = TASKS.with(|t| t.borrow().iter().any(|(r, _)| r == reason));
        match (on, held) {
            (true, false) => {
                // When the time runs out (the sign-in or the upload took longer than iOS
                // gives): give it back, so iOS suspends the game instead of ending it.
                let expired = reason.to_owned();
                let handler = block2::RcBlock::new(move || {
                    if let Some(app) = application() {
                        log::warn!("Horizon: the background time for {expired} ran out");
                        end_task(&app, &expired);
                    }
                });
                // SAFETY: main-thread UIKit call; UIKit copies the handler.
                let task: usize = unsafe {
                    msg_send![&*app, beginBackgroundTaskWithExpirationHandler: &*handler]
                };
                if task != NO_TASK {
                    TASKS.with(|t| t.borrow_mut().push((reason.to_owned(), task)));
                }
            }
            (false, true) => end_task(&app, reason),
            _ => {}
        }
    }

    type CfRef = *const c_void;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFBooleanTrue: CfRef;
        static kCFTypeDictionaryKeyCallBacks: u8;
        static kCFTypeDictionaryValueCallBacks: u8;
        fn CFDictionaryCreate(
            allocator: CfRef,
            keys: *const CfRef,
            values: *const CfRef,
            count: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> CfRef;
        fn CFDataCreate(allocator: CfRef, bytes: *const u8, length: isize) -> CfRef;
        fn CFDataGetBytePtr(data: CfRef) -> *const u8;
        fn CFDataGetLength(data: CfRef) -> isize;
        fn CFStringCreateWithBytes(
            allocator: CfRef,
            bytes: *const u8,
            length: isize,
            encoding: u32,
            external: u8,
        ) -> CfRef;
        fn CFRelease(object: CfRef);
    }

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        static kSecClass: CfRef;
        static kSecClassGenericPassword: CfRef;
        static kSecAttrService: CfRef;
        static kSecAttrAccount: CfRef;
        static kSecAttrAccessible: CfRef;
        static kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly: CfRef;
        static kSecValueData: CfRef;
        static kSecReturnData: CfRef;
        static kSecMatchLimit: CfRef;
        static kSecMatchLimitOne: CfRef;
        fn SecItemCopyMatching(query: CfRef, result: *mut CfRef) -> i32;
        fn SecItemAdd(attributes: CfRef, result: *mut CfRef) -> i32;
        fn SecItemUpdate(query: CfRef, attributes: CfRef) -> i32;
        fn SecItemDelete(query: CfRef) -> i32;
    }

    const NOT_FOUND: i32 = -25300;
    const UTF8: u32 = 0x0800_0100;

    /// A CoreFoundation object this code created, released when dropped.
    struct Owned(CfRef);
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: created by a CF Create function, released once.
                unsafe { CFRelease(self.0) }
            }
        }
    }

    fn string(text: &str) -> Owned {
        // SAFETY: `text` is valid UTF-8 for its length; CoreFoundation copies it.
        Owned(unsafe {
            CFStringCreateWithBytes(
                std::ptr::null(),
                text.as_ptr(),
                text.len() as isize,
                UTF8,
                0,
            )
        })
    }

    fn dictionary(pairs: &[(CfRef, CfRef)]) -> Owned {
        let keys: Vec<CfRef> = pairs.iter().map(|p| p.0).collect();
        let values: Vec<CfRef> = pairs.iter().map(|p| p.1).collect();
        // SAFETY: both arrays hold `pairs.len()` live CF objects, which the CFType callbacks retain.
        Owned(unsafe {
            CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                values.as_ptr(),
                pairs.len() as isize,
                (&raw const kCFTypeDictionaryKeyCallBacks).cast(),
                (&raw const kCFTypeDictionaryValueCallBacks).cast(),
            )
        })
    }

    pub fn keychain_get(service: &str, account: &str) -> Result<Option<Vec<u8>>, i32> {
        let (service, account) = (string(service), string(account));
        // SAFETY: the query holds live CF objects; a match is a CFData this code then owns.
        unsafe {
            let query = dictionary(&[
                (kSecClass, kSecClassGenericPassword),
                (kSecAttrService, service.0),
                (kSecAttrAccount, account.0),
                (kSecReturnData, kCFBooleanTrue),
                (kSecMatchLimit, kSecMatchLimitOne),
            ]);
            let mut result: CfRef = std::ptr::null();
            match SecItemCopyMatching(query.0, &mut result) {
                0 => {
                    let data = Owned(result);
                    let length = CFDataGetLength(data.0).max(0) as usize;
                    if length == 0 {
                        return Ok(Some(Vec::new()));
                    }
                    Ok(Some(
                        std::slice::from_raw_parts(CFDataGetBytePtr(data.0), length).to_vec(),
                    ))
                }
                NOT_FOUND => Ok(None),
                status => Err(status),
            }
        }
    }

    pub fn keychain_set(service: &str, account: &str, secret: &[u8]) -> Result<(), i32> {
        let (service, account) = (string(service), string(account));
        // SAFETY: every dictionary holds live CF objects; Security copies what it keeps.
        unsafe {
            let data = Owned(CFDataCreate(
                std::ptr::null(),
                secret.as_ptr(),
                secret.len() as isize,
            ));
            let query = dictionary(&[
                (kSecClass, kSecClassGenericPassword),
                (kSecAttrService, service.0),
                (kSecAttrAccount, account.0),
            ]);
            let update = dictionary(&[
                (kSecValueData, data.0),
                (
                    kSecAttrAccessible,
                    kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
                ),
            ]);
            match SecItemUpdate(query.0, update.0) {
                0 => Ok(()),
                NOT_FOUND => {
                    let item = dictionary(&[
                        (kSecClass, kSecClassGenericPassword),
                        (kSecAttrService, service.0),
                        (kSecAttrAccount, account.0),
                        (kSecValueData, data.0),
                        (
                            kSecAttrAccessible,
                            kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
                        ),
                    ]);
                    match SecItemAdd(item.0, std::ptr::null_mut()) {
                        0 => Ok(()),
                        status => Err(status),
                    }
                }
                status => Err(status),
            }
        }
    }

    pub fn keychain_delete(service: &str, account: &str) -> Result<(), i32> {
        let (service, account) = (string(service), string(account));
        // SAFETY: the query holds live CF objects.
        unsafe {
            let query = dictionary(&[
                (kSecClass, kSecClassGenericPassword),
                (kSecAttrService, service.0),
                (kSecAttrAccount, account.0),
            ]);
            match SecItemDelete(query.0) {
                0 | NOT_FOUND => Ok(()),
                status => Err(status),
            }
        }
    }
}

/// Asks iOS, once, to show the game at the screen's highest frame rate (120 on a ProMotion
/// screen): the rate asked for, or `None` when it was asked before, off the main thread or iOS.
pub fn request_high_frame_rate() -> Option<i64> {
    #[cfg(target_os = "ios")]
    return uikit::request_high_frame_rate();
    #[cfg(not(target_os = "ios"))]
    None
}

/// Asks iOS to show the game at `rate` frames a second (the screen's highest at most), once
/// `request_high_frame_rate` has asked for the highest: false before that, off the main thread
/// or iOS.
pub fn prefer_frame_rate(rate: f32) -> bool {
    #[cfg(target_os = "ios")]
    return uikit::prefer_frame_rate(rate);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = rate;
        false
    }
}

/// The rate iOS shows the game at now, frames a second: `None` before it is known, off the
/// main thread or iOS.
pub fn display_frame_rate() -> Option<f64> {
    #[cfg(target_os = "ios")]
    return uikit::display_frame_rate();
    #[cfg(not(target_os = "ios"))]
    None
}

/// UIKit's screen scale: points to pixels at full resolution. `None` off the main thread or iOS.
pub fn screen_scale() -> Option<f64> {
    #[cfg(target_os = "ios")]
    return uikit::screen_scale();
    #[cfg(not(target_os = "ios"))]
    None
}

/// The interface's rotation from portrait, as Android's `Display.getRotation` counts it (0..3).
pub fn interface_rotation() -> i32 {
    #[cfg(target_os = "ios")]
    return uikit::interface_rotation().unwrap_or(0);
    #[cfg(not(target_os = "ios"))]
    0
}

/// Of UIKit's safe-area `insets` (left, top, right, bottom, in pixels), the one the sensor
/// housing makes, as Android's camera cutout is the only inset Starling's controls keep out of:
/// the edge the top of the device is at (`rotation`, as [`interface_rotation`]). UIKit insets
/// both long edges alike in landscape and adds the home bar's strip, which the game hides; an
/// inset under `housing` (a status bar's) is none.
pub fn housing_insets(insets: [u32; 4], rotation: i32, housing: u32) -> [u32; 4] {
    // Left, top, right, bottom: where the top of the device is at each rotation.
    let side = match rotation {
        1 => 0,
        3 => 2,
        2 => 3,
        _ => 1,
    };
    let mut out = [0; 4];
    if insets[side] >= housing {
        out[side] = insets[side];
    }
    out
}

/// How far the sensor housing (the notch, the Dynamic Island) reaches into the game's view from
/// each edge, in pixels: left, top, right, bottom ([`housing_insets`]). All 0 without one, off
/// the main thread and off iOS.
pub fn safe_insets() -> [u32; 4] {
    #[cfg(target_os = "ios")]
    return uikit::view_insets(true).unwrap_or_default();
    #[cfg(not(target_os = "ios"))]
    [0; 4]
}

/// Full UIKit safe area, including both rounded corners and the home indicator.
#[cfg(target_os = "ios")]
pub fn overlay_insets() -> [u32; 4] {
    uikit::view_insets(false).unwrap_or_default()
}

/// The software keyboard's top edge in the game view's pixels, or `None` while it is closed.
pub fn keyboard_top() -> Option<u32> {
    #[cfg(target_os = "ios")]
    return uikit::keyboard_top();
    #[cfg(not(target_os = "ios"))]
    None
}

/// Open `url` in the app iOS chooses for it (Safari for a web page, Files for `shareddocuments:`).
pub fn open_url(url: &str) -> bool {
    #[cfg(target_os = "ios")]
    return uikit::open_url(url);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = url;
        false
    }
}

/// Add the image at `path` to the photo library (asking for permission the first time).
pub fn save_to_photos(path: &str) -> bool {
    #[cfg(target_os = "ios")]
    return uikit::save_to_photos(path);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = path;
        false
    }
}

/// Low Power Mode and `NSProcessInfo.thermalState` (0 nominal to 3 critical).
pub fn power() -> Option<(bool, isize)> {
    #[cfg(target_os = "ios")]
    return uikit::power();
    #[cfg(not(target_os = "ios"))]
    None
}

/// Start CoreMotion's gyroscope; false when the device has none.
pub fn gyro_start() -> bool {
    #[cfg(target_os = "ios")]
    return uikit::gyro_start();
    #[cfg(not(target_os = "ios"))]
    false
}

pub fn gyro_stop() {
    #[cfg(target_os = "ios")]
    uikit::gyro_stop();
}

/// The latest rotation rate (rad/s, device axes) and its timestamp in seconds.
pub fn gyro_sample() -> Option<([f32; 3], f64)> {
    #[cfg(target_os = "ios")]
    return uikit::gyro_sample();
    #[cfg(not(target_os = "ios"))]
    None
}

/// A generic password item in the Keychain, readable on this device after its first unlock.
/// Errors are Security's OSStatus codes.
pub fn keychain_get(service: &str, account: &str) -> Result<Option<Vec<u8>>, i32> {
    #[cfg(target_os = "ios")]
    return uikit::keychain_get(service, account);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = (service, account);
        Err(-4)
    }
}

pub fn keychain_set(service: &str, account: &str, secret: &[u8]) -> Result<(), i32> {
    #[cfg(target_os = "ios")]
    return uikit::keychain_set(service, account, secret);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = (service, account, secret);
        Err(-4)
    }
}

pub fn keychain_delete(service: &str, account: &str) -> Result<(), i32> {
    #[cfg(target_os = "ios")]
    return uikit::keychain_delete(service, account);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = (service, account);
        Err(-4)
    }
}

/// How far the software keyboard covers the game view from the bottom, in its pixels: 0 while it
/// is closed or floating.
pub fn keyboard_height() -> u32 {
    #[cfg(target_os = "ios")]
    return uikit::keyboard_height().unwrap_or(0);
    #[cfg(not(target_os = "ios"))]
    0
}

/// The device's memory, in bytes.
pub fn physical_memory() -> Option<u64> {
    #[cfg(target_os = "ios")]
    return uikit::physical_memory();
    #[cfg(not(target_os = "ios"))]
    None
}

/// Bytes the system allocator holds for the app (every malloc zone), as Android's mallinfo.
pub fn heap_in_use() -> Option<u64> {
    #[cfg(target_os = "ios")]
    return Some(uikit::heap_in_use());
    #[cfg(not(target_os = "ios"))]
    None
}

/// How much more memory the app may take before iOS ends it (`os_proc_available_memory`).
pub fn available_memory() -> Option<u64> {
    #[cfg(target_os = "ios")]
    return Some(uikit::available_memory());
    #[cfg(not(target_os = "ios"))]
    None
}

/// Starts the memory-pressure watch (iOS): the system grades its memory NORMAL, WARN and
/// CRITICAL on a queue of its own. Elsewhere there is nothing to start.
pub fn watch_memory_pressure() {
    #[cfg(target_os = "ios")]
    uikit::watch_memory_pressure();
}

/// The watched pressure: 0 normal, 1 warning, 2 critical. Elsewhere always 0.
pub fn memory_pressure() -> u8 {
    #[cfg(target_os = "ios")]
    return uikit::memory_pressure();
    #[cfg(not(target_os = "ios"))]
    0
}

/// The app's version, its Info.plist's `CFBundleShortVersionString`.
pub fn app_version() -> Option<String> {
    #[cfg(target_os = "ios")]
    return uikit::app_version();
    #[cfg(not(target_os = "ios"))]
    None
}

/// Ask for background time while `reason` holds (a download, a save), or give it back: iOS
/// suspends an app soon after it leaves the screen, and ends it once that time runs out.
pub fn background_task(reason: &str, on: bool) {
    #[cfg(target_os = "ios")]
    uikit::background_task(reason, on);
    #[cfg(not(target_os = "ios"))]
    let _ = (reason, on);
}

/// What to ask Files' picker for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Any files, several at once (iOS copies them into the app).
    Files,
    /// One folder, read where it is.
    Folder,
}

/// What a pick hands over: the paths, readable while it runs, on a thread of its own so a large
/// folder copies without holding the screen. Cancelled, the list is empty.
pub type Picked = Box<dyn FnOnce(Vec<std::path::PathBuf>) + Send>;

/// Files' picker for `kind`. False when none could open (off the main thread, without a window,
/// or with one open already).
pub fn pick(kind: Pick, picked: Picked) -> bool {
    #[cfg(target_os = "ios")]
    return uikit::pick(kind, picked);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = (kind, picked);
        false
    }
}

/// The share sheet for the file at `path`: the apps that take it, and Save to Files. False when
/// it could not open.
pub fn share(path: &std::path::Path) -> bool {
    #[cfg(target_os = "ios")]
    return uikit::share(path);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = path;
        false
    }
}

/// Files' sheet to save copies of `paths` in a folder the player picks. False when it could not
/// open.
pub fn export(paths: &[std::path::PathBuf]) -> bool {
    #[cfg(target_os = "ios")]
    return uikit::export(paths);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = paths;
        false
    }
}

/// UIKit's alert with one button, over whatever shows. False when it could not open (and off
/// iOS).
pub fn notice(title: &str, message: &str, button: &str) -> bool {
    #[cfg(target_os = "ios")]
    return uikit::notice(title, message, button);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = (title, message, button);
        false
    }
}

/// Whether anything (a notice, a sheet) shows over the game's view.
pub fn presenting() -> bool {
    #[cfg(target_os = "ios")]
    return uikit::presenting();
    #[cfg(not(target_os = "ios"))]
    false
}

#[cfg(test)]
mod tests {
    use super::housing_insets;

    #[test]
    fn only_the_housing_edge_is_an_inset() {
        // An iPhone held with the top of the device to the left: UIKit insets both long edges
        // and the home bar's strip; only the housing's edge counts.
        assert_eq!(housing_insets([177, 0, 177, 63], 1, 90), [177, 0, 0, 0]);
        assert_eq!(housing_insets([177, 0, 177, 63], 3, 90), [0, 0, 177, 0]);
        // Upright: the top.
        assert_eq!(housing_insets([0, 177, 0, 102], 0, 90), [0, 177, 0, 0]);
        // An iPad: its status bar is no housing.
        assert_eq!(housing_insets([0, 48, 0, 40], 1, 60), [0; 4]);
        assert_eq!(housing_insets([0, 48, 0, 40], 0, 60), [0; 4]);
    }
}

#[cfg(target_os = "ios")]
pub mod pocket {
    use std::ffi::{CString, c_char};
    unsafe extern "C" {
        fn hp_provider(endpoint: *const c_char, model: *const c_char, anthropic: i32, saved: i32, vi: i32,
            save: unsafe extern "C" fn(*const c_char, *const c_char, *const c_char, i32) -> i32) -> i32;
        fn hp_track(token: u64, gain: f32);
        fn hp_cursor(x: f32, y: f32, size: f32, hx: f32, hy: f32) -> i32;
        fn hp_process_time() -> f64;
        fn hp_metrics(out: *mut u64);
        fn hp_cores() -> i32;
        fn hp_pack_transfer(delta: i32);
        fn hp_system_version(out: *mut c_char, len: usize);
        fn hp_machine(out: *mut c_char, len: usize);
        fn hp_stats(data: *mut u8, poll: i32) -> i32;
        fn hp_set_cursor_import(callback: unsafe extern "C" fn(*const c_char, *const c_char) -> i32);
        fn hp_ui(action: i32, path: *const c_char) -> i32;
    }
    type CursorImport = fn(&std::path::Path, &std::path::Path) -> bool;
    static IMPORT: std::sync::OnceLock<CursorImport> = std::sync::OnceLock::new();
    pub fn install_cursor_import(import: CursorImport) {
        unsafe extern "C" fn copy(src: *const c_char, dst: *const c_char) -> i32 {
            if src.is_null() || dst.is_null() { return 0; }
            std::panic::catch_unwind(|| {
                // SAFETY: both NSStrings live throughout this synchronous call.
                let [a,b] = [src,dst].map(|p| unsafe { std::ffi::CStr::from_ptr(p) }.to_str().ok());
                match (IMPORT.get(), a, b) {
                    (Some(f), Some(a), Some(b)) => i32::from(f(a.as_ref(), b.as_ref())),
                    _ => 0,
                }
            }).unwrap_or(0)
        }
        let _ = IMPORT.set(import);
        // SAFETY: static function, registered on the main thread before UIKit opens.
        unsafe { hp_set_cursor_import(copy); }
    }
    type ProviderSave = fn(&str, &str, &str, i32) -> i32;
    static SAVE: std::sync::OnceLock<ProviderSave> = std::sync::OnceLock::new();
    unsafe extern "C" fn save_provider(a:*const c_char,b:*const c_char,c:*const c_char,mode:i32)->i32 {
        if a.is_null() || b.is_null() || c.is_null() { return 0; }
        std::panic::catch_unwind(|| {
            // SAFETY: UIKit keeps the three NSString UTF8 buffers alive during this call.
            let values = [a,b,c].map(|p| unsafe { std::ffi::CStr::from_ptr(p) }.to_str().unwrap_or(""));
            SAVE.get().map_or(0, |save| save(values[0],values[1],values[2],mode))
        }).unwrap_or(0)
    }
    pub fn provider(url:&str, model:&str, anthropic:bool, saved:bool, vi:bool, save:ProviderSave)->bool {
        let (Ok(url),Ok(model))=(CString::new(url),CString::new(model)) else { return false; };
        SAVE.get_or_init(|| save);
        // SAFETY: hp_provider copies strings synchronously and retains only a static callback.
        unsafe { hp_provider(url.as_ptr(),model.as_ptr(),anthropic as i32,saved as i32,vi as i32,save_provider)!=0 }
    }
    pub fn track(token: u64, gain: f32) {
        // SAFETY: numeric identity only, never used as a pointer.
        unsafe { hp_track(token, gain) }
    }
    pub fn cursor(x: f32, y: f32, size: f32, hotspot: [u8; 2]) -> bool {
        let [a,b] = hotspot.map(|v| f32::from(v.min(100))/100.0);
        // SAFETY: UIKit is guarded by a main-thread check; all arguments are values.
        unsafe { hp_cursor(x, y, size, a, b) != 0 }
    }
    pub fn process_sample() -> (f64, i32) {
        // SAFETY: both native calls return scalar snapshots and take no pointers.
        unsafe { (hp_process_time(), hp_cores()) }
    }
    pub fn pack_transfer(start: bool) {
        // SAFETY: only a scalar crosses FFI; UIKit work is dispatched to the main thread.
        unsafe { hp_pack_transfer(if start { 1 } else { -1 }) };
    }
    pub fn system_version() -> &'static str {
        static OS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        OS.get_or_init(|| {
            let mut buf = [0u8; 64];
            // SAFETY: called from launcher UI; native copy is bounded by buf.len().
            unsafe { hp_system_version(buf.as_mut_ptr().cast(), buf.len()) };
            String::from_utf8_lossy(&buf).trim_end_matches('\0').to_owned()
        })
    }
    pub fn hardware() -> &'static str {
        static INFO: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        INFO.get_or_init(|| {
            let mut buf = [0u8; 128];
            // SAFETY: hp_machine bounds the copy to the supplied writable buffer.
            unsafe { hp_machine(buf.as_mut_ptr().cast(), buf.len()) };
            let id = std::str::from_utf8(&buf[..buf.iter().position(|b| *b == 0).unwrap_or(buf.len())]).unwrap_or("?");
            let model = match id {
                "iPhone9,1" | "iPhone9,3" => "7 · A10", "iPhone9,2" | "iPhone9,4" => "7 Plus · A10",
                "iPhone10,1" | "iPhone10,4" => "8 · A11", "iPhone10,2" | "iPhone10,5" => "8 Plus · A11",
                "iPhone10,3" | "iPhone10,6" => "X · A11", "iPhone11,2" => "XS · A12",
                "iPhone11,4" | "iPhone11,6" => "XS Max · A12 Bionic", "iPhone11,8" => "XR · A12",
                "iPhone12,1" => "11 · A13", "iPhone12,3" => "11 Pro · A13", "iPhone12,5" => "11 Pro Max · A13",
                "iPhone12,8" => "SE 2 · A13", "iPhone13,1" => "12 mini · A14", "iPhone13,2" => "12 · A14",
                "iPhone13,3" => "12 Pro · A14", "iPhone13,4" => "12 Pro Max · A14",
                "iPhone14,2" => "13 Pro · A15", "iPhone14,3" => "13 Pro Max · A15", "iPhone14,4" => "13 mini · A15",
                "iPhone14,5" => "13 · A15", "iPhone14,6" => "SE 3 · A15", "iPhone14,7" => "14 · A15",
                "iPhone14,8" => "14 Plus · A15", "iPhone15,2" => "14 Pro · A16", "iPhone15,3" => "14 Pro Max · A16",
                "iPhone15,4" => "15 · A16", "iPhone15,5" => "15 Plus · A16", "iPhone16,1" => "15 Pro · A17 Pro",
                "iPhone16,2" => "15 Pro Max · A17 Pro", "iPhone17,1" => "16 Pro · A18 Pro", "iPhone17,2" => "16 Pro Max · A18 Pro",
                "iPhone17,3" => "16 · A18", "iPhone17,4" => "16 Plus · A18", "iPhone17,5" => "16e · A18",
                "iPhone18,1" => "17 Pro · A19 Pro", "iPhone18,2" => "17 Pro Max · A19 Pro", "iPhone18,3" => "17 · A19",
                "iPhone18,4" => "Air · A19 Pro", "iPhone18,5" => "17e · A19",
                _ => return id.to_owned(),
            };
            format!("iPhone {model} ({id})")
        })
    }
    pub fn metal_metrics() -> [u64; 5] {
        let mut values = [u64::MAX; 5];
        // SAFETY: hp_metrics writes at most five uint64_t values synchronously.
        unsafe { hp_metrics(values.as_mut_ptr()) };
        values
    }
    pub fn stats(data: &mut [u8; 50], poll: bool) -> bool {
        // SAFETY: hp_stats copies exactly 50 bytes synchronously on the main thread.
        unsafe { hp_stats(data.as_mut_ptr(), i32::from(poll)) != 0 }
    }
    pub fn ui(action: i32, path: Option<&std::path::Path>) -> i32 {
        let path = path.and_then(|p| CString::new(p.as_os_str().as_encoded_bytes()).ok());
        // SAFETY: the C string lives through the call and is copied before returning.
        unsafe { hp_ui(action, path.as_ref().map_or(std::ptr::null(), |p| p.as_ptr())) }
    }
}

/// Experimental, bundled interpreter only. No user JAR entry points.
#[cfg(target_os = "ios")]
pub fn jvm_probe(start: bool) -> i32 {
    #[cfg(not(starling_jvm))]
    { let _ = start; -5 }
    #[cfg(starling_jvm)]
    {
        use std::sync::atomic::{AtomicI32, Ordering};
        static STATE: AtomicI32 = AtomicI32::new(0);
        if start && STATE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            if available_memory().is_none_or(|n| n < 1024 << 20) {
                STATE.store(0, Ordering::Release);
                return -6;
            }
            if std::thread::Builder::new().name("Java probe".into()).stack_size(4 << 20).spawn(|| {
                unsafe extern "C" { fn hp_probe_jvm() -> i32; }
                // SAFETY: one process-wide invocation on a dedicated thread.
                let result = unsafe { hp_probe_jvm() };
                log::info!("JVM probe result: {result}");
                STATE.store(result, Ordering::Release);
            }).is_err() { STATE.store(-7, Ordering::Release); }
        }
        STATE.load(Ordering::Acquire)
    }
}
