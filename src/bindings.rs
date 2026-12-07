//! Configurable mouse gestures.
//!
//! Every action owns one gesture — a mouse button, a click count and an optional
//! modifier key — or is disabled. The window part a gesture targets is fixed by the
//! program (rolling only makes sense on a title bar), so a gesture only chooses *how*
//! an action is triggered. The hook resolves an incoming click against this table and
//! the hit-tested window part.

/// Mouse button that can trigger a gesture. Encoded values are persisted; never reuse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Right = 1,
    Middle = 2,
    Back = 3,
    Forward = 4,
}

impl Button {
    pub const ALL: [Button; 4] = [Button::Right, Button::Middle, Button::Back, Button::Forward];
    pub const DISABLED_LABEL: &str = "Disabled";

    pub fn from_code(code: u32) -> Option<Button> {
        Button::ALL
            .into_iter()
            .find(|button| *button as u32 == code)
    }

    /// Position in the gesture table's Button dropdown; 0 is "Disabled".
    pub fn index(self) -> usize {
        Button::ALL
            .iter()
            .position(|button| *button as u32 == self as u32)
            .unwrap_or(0)
            + 1
    }

    pub fn from_index(index: usize) -> Option<Button> {
        index
            .checked_sub(1)
            .and_then(|index| Button::ALL.get(index))
            .copied()
    }

    /// Bit in the hook's "swallow the matching button-up" mask.
    pub fn suppress_bit(self) -> u32 {
        1 << (self as u32 - 1)
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Button::Right => "Right",
            Button::Middle => "Middle",
            Button::Back => "Back (X1)",
            Button::Forward => "Forward (X2)",
        }
    }
}

/// How many clicks complete the gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Single = 1,
    Double = 2,
}

impl Click {
    pub const ALL: [Click; 2] = [Click::Single, Click::Double];

    pub fn from_code(code: u32) -> Option<Click> {
        Click::ALL.into_iter().find(|click| *click as u32 == code)
    }

    pub fn index(self) -> usize {
        (self as u32 - 1) as usize
    }

    pub fn from_index(index: usize) -> Option<Click> {
        Click::ALL.get(index).copied()
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Click::Single => "Single click",
            Click::Double => "Double click",
        }
    }
}

/// Keyboard key held during the click. One key at most, so a gesture can never be
/// confused with a chord another application may own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    None = 0,
    Ctrl = 1,
    Shift = 2,
    Alt = 3,
    Win = 4,
}

impl Modifier {
    pub const ALL: [Modifier; 5] = [
        Modifier::None,
        Modifier::Ctrl,
        Modifier::Shift,
        Modifier::Alt,
        Modifier::Win,
    ];

    pub fn from_code(code: u32) -> Option<Modifier> {
        Modifier::ALL
            .into_iter()
            .find(|modifier| *modifier as u32 == code)
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Modifier> {
        Modifier::ALL.get(index).copied()
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Modifier::None => "None",
            Modifier::Ctrl => "Ctrl",
            Modifier::Shift => "Shift",
            Modifier::Alt => "Alt",
            Modifier::Win => "Win",
        }
    }
}

/// Window part a gesture lands on. Fixed per action; the hook hit-tests the click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Caption,
    Close,
    Minimize,
}

impl Target {
    pub fn label_key(self) -> &'static str {
        match self {
            Target::Caption => "the title bar",
            Target::Close => "the Close button",
            Target::Minimize => "the Minimize button",
        }
    }
}

/// Everything WinRoll RS can do with a gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Roll,
    Transparency,
    Topmost,
    SendToBack,
    MinimizeToTray,
}

impl Action {
    pub const ALL: [Action; 5] = [
        Action::Roll,
        Action::Transparency,
        Action::Topmost,
        Action::SendToBack,
        Action::MinimizeToTray,
    ];

    pub fn index(self) -> usize {
        Action::ALL
            .iter()
            .position(|action| *action as u32 == self as u32)
            .unwrap_or(0)
    }

    /// Registry value name under `HKCU\Software\WinRoll RS`. Persisted; never rename.
    pub fn registry_name(self) -> &'static str {
        match self {
            Action::Roll => "BindRoll",
            Action::Transparency => "BindTransparency",
            Action::Topmost => "BindTopmost",
            Action::SendToBack => "BindSendToBack",
            Action::MinimizeToTray => "BindMinimizeToTray",
        }
    }

    pub fn target(self) -> Target {
        match self {
            Action::Roll | Action::Transparency => Target::Caption,
            Action::Topmost | Action::SendToBack => Target::Close,
            Action::MinimizeToTray => Target::Minimize,
        }
    }

    /// The classic WinRoll interaction, kept as the out-of-the-box behaviour.
    pub const fn default_gesture(self) -> Gesture {
        let button = match self {
            Action::Roll | Action::SendToBack => Button::Right,
            Action::Transparency | Action::Topmost | Action::MinimizeToTray => Button::Middle,
        };
        Gesture {
            button,
            click: Click::Single,
            modifier: Modifier::None,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Action::Roll => "Roll up / roll down",
            Action::Transparency => "Transparency",
            Action::Topmost => "Always on top",
            Action::SendToBack => "Send to back",
            Action::MinimizeToTray => "Minimize to tray",
        }
    }
}

/// One trigger combination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gesture {
    pub button: Button,
    pub click: Click,
    pub modifier: Modifier,
}

impl Gesture {
    /// `button | click << 8 | modifier << 16`; zero is reserved for "disabled".
    pub fn encode(self) -> u32 {
        self.button as u32 | (self.click as u32) << 8 | (self.modifier as u32) << 16
    }

    pub fn decode(value: u32) -> Option<Gesture> {
        let gesture = Gesture {
            button: Button::from_code(value & 0xff)?,
            click: Click::from_code((value >> 8) & 0xff)?,
            modifier: Modifier::from_code((value >> 16) & 0xff)?,
        };
        (gesture.encode() == value).then_some(gesture)
    }
}

/// An action's binding; `None` disables the action.
pub type Binding = Option<Gesture>;

/// Persisted form of a binding: the encoded gesture, or zero when disabled.
pub fn encode_binding(binding: Binding) -> u32 {
    binding.map_or(0, Gesture::encode)
}

/// Decodes a persisted binding. Returns `None` for values that are not a valid
/// encoding, so a corrupted setting is reported instead of silently ignored.
pub fn decode_binding(value: u32) -> Option<Binding> {
    if value == 0 {
        Some(None)
    } else {
        Gesture::decode(value).map(Some)
    }
}

/// The complete gesture table shared between the hook and the settings window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bindings {
    gestures: [Binding; Action::ALL.len()],
    /// Milliseconds a first click waits for a second one before it counts as single.
    pub interval: u32,
}

impl Bindings {
    /// Used when the Windows double-click speed is unavailable or out of range.
    pub const DEFAULT_INTERVAL: u32 = 300;
    pub const MIN_INTERVAL: u32 = 100;
    pub const MAX_INTERVAL: u32 = 1000;

    pub const fn defaults() -> Bindings {
        Bindings {
            gestures: [
                Some(Action::Roll.default_gesture()),
                Some(Action::Transparency.default_gesture()),
                Some(Action::Topmost.default_gesture()),
                Some(Action::SendToBack.default_gesture()),
                Some(Action::MinimizeToTray.default_gesture()),
            ],
            interval: Bindings::DEFAULT_INTERVAL,
        }
    }

    pub fn get(&self, action: Action) -> Binding {
        self.gestures[action.index()]
    }

    pub fn set(&mut self, action: Action, binding: Binding) {
        self.gestures[action.index()] = binding;
    }

    /// Replaces the legacy "ignore middle mouse button" option: the three actions the
    /// middle button used to trigger are switched off.
    pub fn disable_middle_actions(&mut self) {
        for action in [
            Action::Transparency,
            Action::Topmost,
            Action::MinimizeToTray,
        ] {
            self.set(action, None);
        }
    }

    /// The other action, if any, that `action`'s current gesture would collide with.
    /// Two actions collide when they share a window part and a gesture, because the
    /// hook could not tell their triggers apart. Actions on different window parts
    /// never collide: the hit test decides.
    pub fn conflict(&self, action: Action) -> Option<Action> {
        let gesture = self.get(action)?;
        Action::ALL.into_iter().find(|other| {
            *other != action
                && other.target() == action.target()
                && self.get(*other) == Some(gesture)
        })
    }

    /// Every colliding pair, each reported once.
    pub fn conflicts(&self) -> Vec<(Action, Action)> {
        let mut pairs = Vec::new();
        for (index, first) in Action::ALL.into_iter().enumerate() {
            for second in Action::ALL.into_iter().skip(index + 1) {
                if first.target() == second.target()
                    && self.get(first).is_some()
                    && self.get(first) == self.get(second)
                {
                    pairs.push((first, second));
                }
            }
        }
        pairs
    }

    /// Action triggered by a click with these properties on this window part.
    pub fn resolve(
        &self,
        button: Button,
        modifier: Modifier,
        click: Click,
        target: Target,
    ) -> Option<Action> {
        let gesture = Gesture {
            button,
            click,
            modifier,
        };
        Action::ALL
            .into_iter()
            .find(|action| action.target() == target && self.get(*action) == Some(gesture))
    }

    /// Whether any action listens to this button with this modifier at all, so the
    /// hook can skip hit-testing clicks nobody is interested in.
    pub fn uses(&self, button: Button, modifier: Modifier) -> bool {
        self.gestures
            .iter()
            .flatten()
            .any(|gesture| gesture.button == button && gesture.modifier == modifier)
    }

    /// Whether any gesture needs a double click; such gestures delay single clicks.
    pub fn any_double(&self) -> bool {
        self.gestures
            .iter()
            .flatten()
            .any(|gesture| gesture.click == Click::Double)
    }
}

/// Accepts the persisted double-click interval.
pub fn validate_interval(ms: u32) -> Option<u32> {
    (Bindings::MIN_INTERVAL..=Bindings::MAX_INTERVAL)
        .contains(&ms)
        .then_some(ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gesture(button: Button, click: Click, modifier: Modifier) -> Binding {
        Some(Gesture {
            button,
            click,
            modifier,
        })
    }

    #[test]
    fn gesture_encoding_round_trips_and_rejects_unknown_values() {
        for button in Button::ALL {
            for click in Click::ALL {
                for modifier in Modifier::ALL {
                    let original = Gesture {
                        button,
                        click,
                        modifier,
                    };
                    assert_eq!(Gesture::decode(original.encode()), Some(original));
                }
            }
        }
        // Zero is the disabled sentinel, not a gesture; stray bits and unknown codes fail.
        for invalid in [
            0,
            0x100,       // no button
            0x0200,      // no button, no click
            4,           // no click
            5,           // unknown button
            1 | 3 << 8,  // unknown click
            1 << 16 | 5, // unknown modifier
            1 << 24,     // stray high bits
            u32::MAX,
        ] {
            assert_eq!(Gesture::decode(invalid), None, "{invalid:#x}");
        }
        assert_ne!(
            gesture(Button::Right, Click::Single, Modifier::None)
                .unwrap()
                .encode(),
            gesture(Button::Right, Click::Double, Modifier::None)
                .unwrap()
                .encode()
        );
    }

    #[test]
    fn binding_encoding_keeps_disabled_as_zero() {
        assert_eq!(encode_binding(None), 0);
        assert_eq!(decode_binding(0), Some(None));
        for value in [0x01_01_01, 0x02_02_04] {
            assert_eq!(decode_binding(value).map(encode_binding), Some(value));
        }
        assert_eq!(decode_binding(3), None);
        assert_eq!(decode_binding(u32::MAX), None);
    }

    #[test]
    fn dropdown_indices_round_trip() {
        assert_eq!(Button::from_index(0), None);
        assert_eq!(Button::from_index(Button::ALL.len() + 1), None);
        for button in Button::ALL {
            assert_eq!(Button::from_index(button.index()), Some(button));
        }
        for click in Click::ALL {
            assert_eq!(Click::from_index(click.index()), Some(click));
        }
        for modifier in Modifier::ALL {
            assert_eq!(Modifier::from_index(modifier.index()), Some(modifier));
        }
        assert_eq!(Click::from_index(2), None);
        assert_eq!(Modifier::from_index(5), None);
    }

    #[test]
    fn defaults_reproduce_the_classic_bindings() {
        let defaults = Bindings::defaults();
        assert_eq!(defaults.interval, Bindings::DEFAULT_INTERVAL);
        assert_eq!(
            defaults.get(Action::Roll),
            gesture(Button::Right, Click::Single, Modifier::None)
        );
        assert_eq!(
            defaults.get(Action::Transparency),
            gesture(Button::Middle, Click::Single, Modifier::None)
        );
        assert_eq!(
            defaults.get(Action::Topmost),
            gesture(Button::Middle, Click::Single, Modifier::None)
        );
        assert_eq!(
            defaults.get(Action::SendToBack),
            gesture(Button::Right, Click::Single, Modifier::None)
        );
        assert_eq!(
            defaults.get(Action::MinimizeToTray),
            gesture(Button::Middle, Click::Single, Modifier::None)
        );
        assert!(defaults.conflicts().is_empty());
        assert!(!defaults.any_double());
    }

    #[test]
    fn resolve_uses_the_hit_target_to_tell_actions_apart() {
        let bindings = Bindings::defaults();
        let single =
            |button, target| bindings.resolve(button, Modifier::None, Click::Single, target);
        assert_eq!(single(Button::Right, Target::Caption), Some(Action::Roll));
        assert_eq!(
            single(Button::Middle, Target::Caption),
            Some(Action::Transparency)
        );
        assert_eq!(single(Button::Middle, Target::Close), Some(Action::Topmost));
        assert_eq!(
            single(Button::Right, Target::Close),
            Some(Action::SendToBack)
        );
        assert_eq!(
            single(Button::Middle, Target::Minimize),
            Some(Action::MinimizeToTray)
        );
        // Right-clicking the Minimize button, extra buttons, modifiers and double
        // clicks trigger nothing by default.
        assert_eq!(single(Button::Right, Target::Minimize), None);
        assert_eq!(single(Button::Back, Target::Caption), None);
        assert_eq!(single(Button::Forward, Target::Close), None);
        assert_eq!(
            bindings.resolve(
                Button::Right,
                Modifier::Ctrl,
                Click::Single,
                Target::Caption
            ),
            None
        );
        assert_eq!(
            bindings.resolve(
                Button::Right,
                Modifier::None,
                Click::Double,
                Target::Caption
            ),
            None
        );
    }

    #[test]
    fn resolve_follows_user_bindings() {
        let mut bindings = Bindings::defaults();
        // "Double right-click rolls; transparency is off."
        bindings.set(
            Action::Roll,
            gesture(Button::Right, Click::Double, Modifier::None),
        );
        bindings.set(Action::Transparency, None);
        let right = |click| bindings.resolve(Button::Right, Modifier::None, click, Target::Caption);
        assert_eq!(right(Click::Double), Some(Action::Roll));
        assert_eq!(right(Click::Single), None);
        assert_eq!(
            bindings.resolve(
                Button::Middle,
                Modifier::None,
                Click::Single,
                Target::Caption
            ),
            None
        );
        assert!(bindings.any_double());
        // "A custom button with a modifier rolls."
        bindings.set(
            Action::Roll,
            gesture(Button::Forward, Click::Single, Modifier::Ctrl),
        );
        assert_eq!(
            bindings.resolve(
                Button::Forward,
                Modifier::Ctrl,
                Click::Single,
                Target::Caption
            ),
            Some(Action::Roll)
        );
        assert_eq!(
            bindings.resolve(
                Button::Forward,
                Modifier::None,
                Click::Single,
                Target::Caption
            ),
            None
        );
        assert!(!bindings.any_double());
    }

    #[test]
    fn conflicts_are_detected_per_window_part() {
        let mut bindings = Bindings::defaults();
        assert_eq!(bindings.conflict(Action::Roll), None);
        // Roll on the middle button collides with transparency on the same title bar...
        bindings.set(
            Action::Roll,
            gesture(Button::Middle, Click::Single, Modifier::None),
        );
        assert_eq!(bindings.conflict(Action::Roll), Some(Action::Transparency));
        assert_eq!(bindings.conflict(Action::Transparency), Some(Action::Roll));
        assert_eq!(
            bindings.conflicts(),
            vec![(Action::Roll, Action::Transparency)]
        );
        // ...until transparency is disabled.
        bindings.set(Action::Transparency, None);
        assert!(bindings.conflicts().is_empty());
        // The same gesture on different window parts is the classic, collision-free
        // setup: Roll and Send to back both use a right-click.
        let defaults = Bindings::defaults();
        assert_eq!(defaults.get(Action::Roll), defaults.get(Action::SendToBack));
        assert_eq!(defaults.conflict(Action::SendToBack), None);
        // Different click counts or modifiers are different gestures.
        let mut bindings = Bindings::defaults();
        bindings.set(
            Action::Transparency,
            gesture(Button::Right, Click::Double, Modifier::None),
        );
        assert!(bindings.conflicts().is_empty());
        bindings.set(
            Action::Transparency,
            gesture(Button::Right, Click::Single, Modifier::Ctrl),
        );
        assert!(bindings.conflicts().is_empty());
    }

    #[test]
    fn uses_narrows_which_clicks_need_a_hit_test() {
        let bindings = Bindings::defaults();
        assert!(bindings.uses(Button::Right, Modifier::None));
        assert!(bindings.uses(Button::Middle, Modifier::None));
        assert!(!bindings.uses(Button::Right, Modifier::Ctrl));
        assert!(!bindings.uses(Button::Back, Modifier::None));
        let mut bindings = Bindings::defaults();
        bindings.set(
            Action::Roll,
            gesture(Button::Back, Click::Single, Modifier::Shift),
        );
        assert!(bindings.uses(Button::Back, Modifier::Shift));
        assert!(!bindings.uses(Button::Back, Modifier::None));
    }

    #[test]
    fn disabling_the_middle_actions_replaces_the_legacy_option() {
        let mut bindings = Bindings::defaults();
        bindings.disable_middle_actions();
        assert_eq!(bindings.get(Action::Transparency), None);
        assert_eq!(bindings.get(Action::Topmost), None);
        assert_eq!(bindings.get(Action::MinimizeToTray), None);
        assert_eq!(
            bindings.get(Action::Roll),
            gesture(Button::Right, Click::Single, Modifier::None)
        );
        assert!(!bindings.uses(Button::Middle, Modifier::None));
    }

    #[test]
    fn suppress_bits_are_distinct() {
        let mut bits = 0;
        for button in Button::ALL {
            assert_eq!(bits & button.suppress_bit(), 0);
            bits |= button.suppress_bit();
        }
        assert_eq!(bits, 0b1111);
    }

    #[test]
    fn interval_has_a_sane_range() {
        assert_eq!(validate_interval(Bindings::DEFAULT_INTERVAL), Some(300));
        assert_eq!(validate_interval(Bindings::MIN_INTERVAL), Some(100));
        assert_eq!(validate_interval(Bindings::MAX_INTERVAL), Some(1000));
        assert_eq!(validate_interval(Bindings::MIN_INTERVAL - 1), None);
        assert_eq!(validate_interval(Bindings::MAX_INTERVAL + 1), None);
        assert_eq!(validate_interval(0), None);
    }
}
