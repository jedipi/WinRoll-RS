use super::*;
use windows_sys::core::BOOL;

type Clip = [i32; 4];
type ClipJob = (Option<Clip>, thread::JoinHandle<(bool, bool)>);

#[derive(Default)]
pub(super) struct CaptionClip {
    owned: Option<Clip>,
    frame_disabled: bool,
    pending: Option<ClipJob>,
}

impl CaptionClip {
    pub(super) fn is_active(&self) -> bool {
        self.owned.is_some() || self.frame_disabled || self.pending.is_some()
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
        let (success, frame_disabled) = job.join().unwrap_or((false, self.frame_disabled));
        self.frame_disabled = frame_disabled;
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
        if !(desired.is_none() && self.frame_disabled)
            && let Some(success) = clip_status(hwnd, self.owned, desired)
        {
            if success {
                self.owned = desired;
            }
            return Some(success);
        }

        // SetWindowRgn waits for the target's window procedure, including on clear.
        let owned = self.owned;
        let mut frame_disabled = self.frame_disabled;
        let property = property.to_owned();
        let Ok(job) = thread::Builder::new().spawn(move || unsafe {
            let hwnd = target.hwnd as HWND;
            let owns =
                || same_target(target) && GetPropW(hwnd, property.as_ptr()) as usize == marker;
            if !owns() {
                return (false, frame_disabled);
            }
            let status = clip_status(hwnd, owned, desired);
            if desired.is_none() {
                if status != Some(true) && (!owns() || SetWindowRgn(hwnd, null_mut(), 1) == 0) {
                    return (false, frame_disabled);
                }
                if frame_disabled && owns() && set_frame_policy(hwnd, DWMNCRP_USEWINDOWSTYLE) {
                    frame_disabled = false;
                }
                return (!frame_disabled, frame_disabled);
            }
            if let Some(done) = status {
                return (done, frame_disabled);
            }
            let [x, y, right, bottom] = desired.unwrap();
            let region = CreateRectRgn(x, y, right, bottom);
            if region.is_null() {
                return (false, frame_disabled);
            }
            // Firefox's client-drawn caption survives disabling the DWM frame, which
            // would otherwise outline and shadow the browser's full minimum height.
            if suppress_frame && !frame_disabled {
                if !owns() || !set_frame_policy(hwnd, DWMNCRP_DISABLED) {
                    DeleteObject(region);
                    return (false, false);
                }
                frame_disabled = true;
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
                if frame_disabled && owned.is_none() && owns() {
                    frame_disabled = !set_frame_policy(hwnd, DWMNCRP_USEWINDOWSTYLE);
                }
                return (false, frame_disabled);
            }
            // On success Windows owns the region, even if the target changes it again.
            (
                owns() && clip_status(hwnd, desired, desired) == Some(true),
                frame_disabled,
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

pub(super) fn firefox_frame_insets(hwnd: HWND, outer: RECT) -> Option<(i32, i32)> {
    let mut class = [0; 32];
    let mut client = POINT::default();
    let mut rendering: BOOL = 0;
    let mut visible = RECT::default();
    let mut border = 0i32;
    let custom_frame = unsafe {
        let length = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        length > 0
            && class[..length as usize]
                .iter()
                .copied()
                .eq("MozillaWindowClass".encode_utf16())
            && ClientToScreen(hwnd, &mut client) != 0
            && outer.top == client.y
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
