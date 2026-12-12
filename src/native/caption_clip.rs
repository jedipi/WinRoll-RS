use super::*;
use windows_sys::core::BOOL;

type Clip = [i32; 4];
type ClipJob = (
    Option<Clip>,
    thread::JoinHandle<(bool, Option<FrameOverride>)>,
);

#[derive(Clone, Copy)]
enum FrameOverride {
    RenderingDisabled,
    BorderHidden(u32),
}

impl FrameOverride {
    fn restore(self, hwnd: HWND) -> bool {
        match self {
            Self::RenderingDisabled => set_frame_policy(hwnd, DWMNCRP_USEWINDOWSTYLE),
            Self::BorderHidden(color) => set_border_color(hwnd, color),
        }
    }
}

#[derive(Default)]
pub(super) struct CaptionClip {
    owned: Option<Clip>,
    frame_override: Option<FrameOverride>,
    pending: Option<ClipJob>,
}

impl CaptionClip {
    pub(super) fn is_active(&self) -> bool {
        self.owned.is_some() || self.frame_override.is_some() || self.pending.is_some()
    }

    pub(super) fn is_pending(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(_, job)| !job.is_finished())
    }

    fn finish(&mut self) -> Option<(Option<Clip>, bool)> {
        if self.is_pending() {
            return None;
        }
        let (requested, job) = self.pending.take()?;
        let (success, frame_override) = job.join().unwrap_or((false, self.frame_override));
        self.frame_override = frame_override;
        if success {
            self.owned = requested;
        }
        Some((requested, success))
    }

    pub(super) fn change(
        &mut self,
        target: Target,
        marker: usize,
        property: &[u16],
        desired: Option<Clip>,
        suppress_frame: bool,
    ) -> Option<bool> {
        if self.pending.is_some() {
            let (previous, success) = self.finish()?;
            if previous == desired && !success {
                return Some(false);
            }
        }
        let hwnd = target.hwnd as HWND;
        if !(desired.is_none() && self.frame_override.is_some())
            && let Some(success) = clip_status(hwnd, self.owned, desired)
        {
            if success {
                self.owned = desired;
            }
            return Some(success);
        }

        // SetWindowRgn waits for the target's window procedure, including on clear.
        let owned = self.owned;
        let mut frame_override = self.frame_override;
        let property = property.to_owned();
        let Ok(job) = thread::Builder::new().spawn(move || unsafe {
            let hwnd = target.hwnd as HWND;
            let owns =
                || same_target(target) && GetPropW(hwnd, property.as_ptr()) as usize == marker;
            if !owns() {
                return (false, frame_override);
            }
            let status = clip_status(hwnd, owned, desired);
            if desired.is_none() {
                if status != Some(true) && (!owns() || SetWindowRgn(hwnd, null_mut(), 1) == 0) {
                    return (false, frame_override);
                }
                if frame_override.is_some_and(|frame| owns() && frame.restore(hwnd)) {
                    frame_override = None;
                }
                return (frame_override.is_none(), frame_override);
            }
            if let Some(done) = status {
                return (done, frame_override);
            }
            let [x, y, right, bottom] = desired.unwrap();
            let region = CreateRectRgn(x, y, right, bottom);
            if region.is_null() {
                return (false, frame_override);
            }
            // Firefox's client-drawn caption survives disabling the DWM frame, which
            // would otherwise outline and shadow the browser's full minimum height.
            if suppress_frame && frame_override.is_none() {
                if !owns() || !set_frame_policy(hwnd, DWMNCRP_DISABLED) {
                    DeleteObject(region);
                    return (false, None);
                }
                frame_override = Some(FrameOverride::RenderingDisabled);
                // Firefox asynchronously installs its own region for the new frame.
                // Apply our clip once that update has arrived.
                let deadline = Instant::now() + Duration::from_millis(150);
                let mut region_bounds = RECT::default();
                while owns()
                    && GetWindowRgnBox(hwnd, &mut region_bounds) == 0
                    && Instant::now() < deadline
                {
                    thread::sleep(Duration::from_millis(2));
                }
            }
            if !owns() || SetWindowRgn(hwnd, region, 1) == 0 {
                DeleteObject(region);
                if owned.is_none()
                    && frame_override.is_some_and(|frame| owns() && frame.restore(hwnd))
                {
                    frame_override = None;
                }
                return (false, frame_override);
            }
            // Keep the Windows-drawn title and buttons on Firefox's separate title bar.
            if !suppress_frame
                && owned.is_none()
                && is_firefox_window(hwnd)
                && rect(hwnd)
                    .is_some_and(|outer| client_top(hwnd).is_some_and(|top| top > outer.top))
                && owns()
            {
                let color = border_color(hwnd);
                if color != DWMWA_COLOR_NONE && set_border_color(hwnd, DWMWA_COLOR_NONE) {
                    frame_override = Some(FrameOverride::BorderHidden(color));
                }
            }
            // On success Windows owns the region, even if the target changes it again.
            (
                owns() && clip_status(hwnd, desired, desired) == Some(true),
                frame_override,
            )
        }) else {
            return Some(false);
        };
        self.pending = Some((desired, job));
        let deadline = Instant::now() + Duration::from_millis(25);
        while self.is_pending() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(1));
        }
        self.finish().map(|(_, success)| success)
    }
}

fn is_firefox_window(hwnd: HWND) -> bool {
    let mut class = [0; 32];
    let length = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
    length > 0
        && class[..length as usize]
            .iter()
            .copied()
            .eq("MozillaWindowClass".encode_utf16())
}

fn client_top(hwnd: HWND) -> Option<i32> {
    let mut client = POINT::default();
    (unsafe { ClientToScreen(hwnd, &mut client) } != 0).then_some(client.y)
}

pub(super) fn firefox_frame_insets(hwnd: HWND, outer: RECT) -> Option<(i32, i32)> {
    let mut rendering: BOOL = 0;
    let mut visible = RECT::default();
    let mut border = 0i32;
    let custom_frame = unsafe {
        is_firefox_window(hwnd)
            && client_top(hwnd) == Some(outer.top)
            && DwmGetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_ENABLED as u32,
                (&mut rendering as *mut BOOL).cast(),
                size_of::<BOOL>() as u32,
            ) >= 0
            && rendering != 0
            && DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut visible as *mut RECT).cast(),
                size_of::<RECT>() as u32,
            ) >= 0
    };
    if custom_frame {
        unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_VISIBLE_FRAME_BORDER_THICKNESS as u32,
                (&mut border as *mut i32).cast(),
                size_of::<i32>() as u32,
            );
        }
    }
    (custom_frame
        && visible.left >= outer.left
        && visible.right <= outer.right
        && visible.right - visible.left > 2 * border)
        .then(|| {
            (
                visible.left - outer.left + border,
                outer.right - visible.right + border,
            )
        })
}

fn set_frame_policy(hwnd: HWND, policy: DWMNCRENDERINGPOLICY) -> bool {
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY as u32,
            (&policy as *const DWMNCRENDERINGPOLICY).cast(),
            size_of::<DWMNCRENDERINGPOLICY>() as u32,
        ) >= 0
    }
}

fn border_color(hwnd: HWND) -> u32 {
    let mut color = DWMWA_COLOR_DEFAULT;
    if unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&mut color as *mut u32).cast(),
            size_of::<u32>() as u32,
        )
    } < 0
    {
        // Some Windows versions expose the border color only through the setter.
        return DWMWA_COLOR_DEFAULT;
    }
    color
}

fn set_border_color(hwnd: HWND, color: u32) -> bool {
    (unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&color as *const u32).cast(),
            size_of::<u32>() as u32,
        )
    }) >= 0
}

// None requests a region change. Never replace a shape installed by the application.
fn clip_status(hwnd: HWND, owned: Option<Clip>, desired: Option<Clip>) -> Option<bool> {
    if owned.is_none() && desired.is_none() {
        return Some(true);
    }
    let mut region = RECT::default();
    let kind = unsafe { GetWindowRgnBox(hwnd, &mut region) };
    let matches_owned = kind == SIMPLEREGION && owned == Some(bounds(region));
    if desired.is_none() {
        return (!matches_owned).then_some(true);
    }
    if kind == 0 {
        return None;
    }
    if !matches_owned {
        return Some(false);
    }
    (owned == desired).then_some(true)
}
