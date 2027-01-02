// The size of the window at each zoom, for the desktop: a page takes what the browser gives it.

use eframe::egui::{Context, Pos2, Vec2, ViewportCommand, pos2, vec2};

use super::{MIN_SIZE, controls::MAX_ZOOM};

const TASKBAR: f32 = 48.0; // where a system has one, at a zoom of 1

// Where the window is, in pixels.
#[derive(Clone, Copy, Debug)]
struct Place {
    scale: f32, // of the display
    screen: Option<(Pos2, Vec2)>,
    corner: Option<Pos2>,
    inner: Vec2,
    outer: Vec2,
    // Maximized, on the full screen or snapped to a part of it, which a new size would end.
    held: bool,
}

impl Place {
    // None while the window is minimized or not there.
    fn of(frame: &eframe::Frame) -> Option<Self> {
        let window = frame.winit_window()?;
        let (inner, outer) = (window.inner_size(), window.outer_size());

        if window.is_minimized() == Some(true) || inner.width == 0 || inner.height == 0 {
            return None;
        }

        Some(Self {
            scale: window.scale_factor() as f32,
            screen: window.current_monitor().map(|monitor| {
                let (at, size) = (monitor.position(), monitor.size());

                (pos2(at.x as f32, at.y as f32), vec2(size.width as f32, size.height as f32))
            }),
            corner: window.outer_position().ok().map(|at| pos2(at.x as f32, at.y as f32)),
            inner: vec2(inner.width as f32, inner.height as f32),
            outer: vec2(outer.width as f32, outer.height as f32),
            held: window.is_maximized() || window.fullscreen().is_some() || snapped(frame),
        })
    }

    // The smallest window for the zoom.
    fn smallest(&self, zoom: f32) -> Vec2 {
        (MIN_SIZE * self.scale * zoom).round()
    }

    // The screen's part below which no edge of the window goes.
    fn room(&self) -> Option<Vec2> {
        self.screen.map(|(_, size)| size - vec2(0.0, TASKBAR * self.scale))
    }

    // The largest zoom whose window the screen has room for, in the steps of Zoom In.
    fn screen_limit(&self) -> f32 {
        self.room().map_or(MAX_ZOOM, |room| self.limit(room - (self.outer - self.inner)))
    }

    // How far the user can zoom in: never past what `follow` takes back.
    fn zoom_limit(&self) -> f32 {
        let screen = self.screen_limit();

        if self.held { self.limit(self.inner).min(screen) } else { screen }
    }

    fn limit(&self, room: Vec2) -> f32 {
        let zoom = (room / self.smallest(1.0)).min_elem();

        // A zoom of 1 is there on every screen.
        ((zoom * 10.0 + 0.01).floor() / 10.0).clamp(1.0, MAX_ZOOM)
    }

    // The size of a window that is too small for the zoom, and its corner if it has to move to stay
    // on the screen.
    fn grown(&self, zoom: f32) -> Option<(Vec2, Option<Pos2>)> {
        let smallest = self.smallest(zoom);

        if self.held || (self.inner.x >= smallest.x && self.inner.y >= smallest.y) {
            return None;
        }

        let size = self.inner.max(smallest);
        let corner = self.corner.zip(self.screen).zip(self.room()).and_then(|((corner, (start, _)), room)| {
            let last = start + room - (size + self.outer - self.inner);
            let moved = corner.min(last.max(start));

            (moved != corner).then_some(moved)
        });

        Some((size, corner))
    }
}

// Whether the user snapped the window to a side or a corner of the screen: only then is it not of
// the size it goes back to. Other systems do not tell.
#[cfg(windows)]
fn snapped(frame: &eframe::Frame) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[repr(C)]
    #[derive(Default)]
    struct Placement {
        length: u32,
        flags: u32,
        show: u32,
        minimized: [i32; 2],
        maximized: [i32; 2],
        normal: [i32; 4],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowPlacement(window: isize, placement: *mut Placement) -> i32;
        fn GetWindowRect(window: isize, rect: *mut [i32; 4]) -> i32;
    }

    let Ok(RawWindowHandle::Win32(handle)) = frame.window_handle().map(|handle| handle.as_raw()) else {
        return false;
    };

    let mut placement = Placement {
        length: size_of::<Placement>() as u32,
        ..Default::default()
    };
    let mut rect = [0; 4];

    // SAFETY: the window lives as long as its frame, and both structs outlive the calls.
    let known = unsafe {
        GetWindowPlacement(handle.hwnd.get(), &mut placement) != 0
            && GetWindowRect(handle.hwnd.get(), &mut rect) != 0
    };
    let size = |[left, top, right, bottom]: [i32; 4]| (right - left, bottom - top);

    known && size(placement.normal) != size(rect)
}

#[cfg(not(windows))]
fn snapped(_frame: &eframe::Frame) -> bool {
    false
}

// What the window was last asked for, not to ask a system that refuses in every frame.
#[derive(Default)]
pub struct WindowSize {
    smallest: Option<Vec2>,
    grown: Option<Vec2>,
}

impl WindowSize {
    // Keeps the window large enough for the zoom, and returns how far the user can zoom in.
    pub fn follow(&mut self, ctx: &Context, frame: &eframe::Frame) -> f32 {
        let Some(place) = Place::of(frame) else {
            return MAX_ZOOM;
        };

        // On a screen smaller than the last one.
        if ctx.zoom_factor() > place.screen_limit().max(1.0) + 0.001 {
            ctx.set_zoom_factor(place.screen_limit());
            return place.zoom_limit();
        }

        if !place.held {
            // The commands take points.
            let points = ctx.zoom_factor() * place.scale;
            let smallest = place.smallest(ctx.zoom_factor());

            if self.smallest != Some(smallest) {
                self.smallest = Some(smallest);
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(smallest / points));
            }

            match place.grown(ctx.zoom_factor()) {
                None => self.grown = None,
                Some((size, corner)) if self.grown != Some(smallest) => {
                    self.grown = Some(smallest);

                    if let Some(corner) = corner {
                        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(corner / points));
                    }

                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(size / points));
                }
                Some(_) => {}
            }
        }

        place.zoom_limit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A window of 1180x760 with the frame Windows gives it.
    fn place(screen: Vec2, scale: f32) -> Place {
        let inner = vec2(1180.0, 760.0);

        Place {
            scale,
            screen: Some((pos2(-1920.0, 4.0), screen)),
            corner: Some(pos2(-1900.0, 10.0)),
            inner,
            outer: inner + vec2(16.0, 39.0),
            held: false,
        }
    }

    #[test]
    fn the_zoom_goes_as_far_as_the_screen_has_room_for_its_window() {
        for (screen, scale, expected) in [
            (vec2(1920.0, 1080.0), 1.0, 2.0),
            (vec2(1366.0, 768.0), 1.0, 1.4),
            (vec2(1920.0, 1080.0), 1.5, 1.3),
            (vec2(1920.0, 1080.0), 2.5, 1.0),
            (vec2(3840.0, 2160.0), 1.5, 2.0),
        ] {
            let place = place(screen, scale);
            let limit = place.zoom_limit();

            assert_eq!(limit, expected, "{screen} {scale}");

            let window = place.smallest(limit) + place.outer - place.inner;

            assert!(limit == 1.0 || (window.x <= screen.x && window.y <= screen.y), "{screen} {scale}");
        }
    }

    // It only grows, by what it lacks, and stays on its screen.
    #[test]
    fn a_window_too_small_for_the_zoom_grows() {
        let mut place = place(vec2(1920.0, 1080.0), 1.0);

        assert_eq!(place.grown(1.0), None);
        assert_eq!(place.grown(1.3), None);
        assert_eq!(place.grown(1.4), Some((vec2(1196.0, 760.0), None)));
        assert_eq!(
            place.grown(2.0),
            Some((vec2(1708.0, 960.0), None)),
            "from the top left corner there is room"
        );

        place.corner = Some(pos2(-800.0, 300.0));

        let (size, corner) = place.grown(2.0).unwrap();
        let end = corner.unwrap() + size + place.outer - place.inner;

        assert_eq!(end, pos2(0.0, 1036.0));

        // Too large for the screen, its title bar still is on it.
        place.scale = 2.5;
        assert_eq!(place.grown(1.0).unwrap().1, Some(pos2(-1920.0, 4.0)));
    }

    #[test]
    fn a_maximized_or_snapped_window_keeps_its_size() {
        let mut place = place(vec2(1920.0, 1080.0), 1.0);
        place.held = true;

        assert_eq!(place.grown(2.0), None);
        assert_eq!(place.zoom_limit(), 1.3);

        place.inner = vec2(1920.0, 1017.0);
        assert_eq!(place.zoom_limit(), 2.0);

        // Half of the screen.
        place.inner = vec2(960.0, 1017.0);
        assert_eq!(place.zoom_limit(), 1.1);
    }
}
