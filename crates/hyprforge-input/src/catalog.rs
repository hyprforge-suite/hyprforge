//! Every input option Hyprforge can set, with its type, default and the
//! values it accepts.
//!
//! Like the shortcuts dispatcher catalog, this is the single place that
//! claims anything about Hyprland's input surface, and
//! `tests/live_input.rs` checks every claim against a running compositor:
//! a key that doesn't exist, or whose type this file gets wrong, fails
//! there rather than in someone's config.
//!
//! Keys are written in Hyprland's own colon form (`input:touchpad:flip_x`)
//! because that is what `hyprctl getoption` takes, which is how both the
//! live test and [`crate::import`] address them. [`crate::codegen`] turns
//! them back into the nested Lua tables `hl.config` wants.
//!
//! **`input:tablet:*`** waited on a pair editor: four of its nine fields
//! are `vec2` ([`Kind::Vec2`]). Every key, type, default and range is
//! Hyprland 0.56.2's own (`ConfigValues.cpp`), and the live test checks
//! the keys and types against a running compositor the way it does every
//! other — but there is still no drawing tablet here, so what the mapping
//! *does* to one is unverified, and the help text doesn't claim more.

pub use hyprforge_core::hlconfig::{Catalog, Category, Kind, Setting};

pub const CATEGORIES: &[Category] = &[
    Category {
        key: "input",
        label: "Keyboard & pointer",
        help: "Applies to every input device unless a per-device setting overrides it.",
    },
    Category {
        key: "input:touchpad",
        label: "Touchpad",
        help: "Only affects devices Hyprland recognises as touchpads.",
    },
    Category {
        key: "input:touchdevice",
        label: "Touchscreen",
        help: "Touchscreens, including which display they map to.",
    },
    Category {
        key: "input:virtualkeyboard",
        label: "Virtual keyboards",
        help: "On-screen keyboards and input methods that type on your behalf.",
    },
    Category {
        key: "input:tablettool",
        label: "Tablet stylus",
        help: "Stylus buttons and pressure range.",
    },
    Category {
        key: "input:tablet",
        label: "Drawing tablet",
        help: "Which display a drawing tablet maps to, and which part of the tablet it uses.",
    },
];

/// Everything this module claims about Hyprland's input surface.
pub const CATALOG: Catalog = Catalog {
    settings: SETTINGS,
    categories: CATEGORIES,
    unsupported: &[],
};

pub fn get(key: &str) -> Option<&'static Setting> {
    CATALOG.get(key)
}

const FOLLOW_MOUSE: &[(i64, &str)] = &[
    (0, "Off"),
    (1, "On"),
    (2, "Pointer only, click to type"),
    (3, "Pointer and typing apart"),
];

const FOCUS_ON_CLOSE: &[(i64, &str)] = &[
    (0, "Next window in line"),
    (1, "Window under the cursor"),
    (2, "Most recently used window"),
];

const FLOAT_SWITCH: &[(i64, &str)] = &[
    (0, "Never"),
    (1, "On tiled/floating switches"),
    (2, "Also on float-to-float switches"),
];

const OFF_WINDOW_AXIS: &[(i64, &str)] = &[
    (0, "Ignore them"),
    (1, "Send out-of-bounds coordinates"),
    (2, "Fake the closest point inside the window"),
    (3, "Warp the cursor inside the window"),
];

const DISCRETE_SCROLL: &[(i64, &str)] = &[
    (0, "Off"),
    (1, "Non-standard events only"),
    (2, "All scroll wheel events"),
];

const DRAG_LOCK: &[(i64, &str)] = &[
    (0, "Off"),
    (1, "On, with a timeout"),
    (2, "On, sticky"),
];

const DRAG_3FG: &[(i64, &str)] = &[
    (0, "Off"),
    (1, "Three fingers"),
    (2, "Four fingers"),
];

const SHARE_STATES: &[(i64, &str)] = &[
    (0, "No"),
    (1, "Yes"),
    (2, "Yes, unless an input method is active"),
];

const ERASER_MODE: &[(i64, &str)] = &[
    (0, "The tool's own hardware behaviour"),
    (1, "Send a button event instead"),
];

/// The transform values are the monitor ones; only the four rotations are
/// offered because the flipped variants need a preview to pick correctly
/// and mis-setting one leaves a touchscreen unusable in a way that is hard
/// to attribute.
const TOUCH_TRANSFORM: &[(i64, &str)] = &[
    (0, "None"),
    (1, "90° clockwise"),
    (2, "180°"),
    (3, "270° clockwise"),
];

pub const SETTINGS: &[Setting] = &[
    // ---- input ----
    Setting {
        key: "input:kb_layout",
        label: "Keyboard layout",
        help: "XKB layout name, e.g. \"us\". Comma-separate several to switch between them.",
        kind: Kind::Text { default: "us" },
    },
    Setting {
        key: "input:kb_variant",
        label: "Layout variant",
        help: "XKB variant, e.g. \"dvorak\". One per layout, comma-separated, blanks allowed.",
        kind: Kind::Text { default: "" },
    },
    Setting {
        key: "input:kb_model",
        label: "Keyboard model",
        help: "XKB model name. Rarely needed; leave empty unless a key doesn't work.",
        kind: Kind::Text { default: "" },
    },
    Setting {
        key: "input:kb_options",
        label: "Layout options",
        help: "XKB options, e.g. \"grp:alt_shift_toggle\" to switch layouts, \"caps:escape\" to remap Caps Lock.",
        kind: Kind::Text { default: "" },
    },
    Setting {
        key: "input:kb_rules",
        label: "Layout rules",
        help: "XKB rules file. Almost always left empty.",
        kind: Kind::Text { default: "" },
    },
    Setting {
        key: "input:kb_file",
        label: "Custom keymap file",
        help: "Path to your own .xkb file, replacing the settings above entirely.",
        kind: Kind::Text { default: "" },
    },
    Setting {
        key: "input:numlock_by_default",
        label: "Num Lock on at startup",
        help: "Turns Num Lock on when Hyprland starts.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:resolve_binds_by_sym",
        label: "Match shortcuts by symbol",
        help: "With several layouts, match shortcuts against the symbol you actually type rather than always the first layout.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:repeat_rate",
        label: "Repeat speed",
        help: "Repeats per second while a key is held.",
        kind: Kind::Int { default: 25, min: Some(1), max: Some(200) },
    },
    Setting {
        key: "input:repeat_delay",
        label: "Repeat delay",
        help: "Milliseconds a key must be held before it starts repeating.",
        kind: Kind::Int { default: 600, min: Some(1), max: Some(2000) },
    },
    Setting {
        key: "input:sensitivity",
        label: "Pointer speed",
        help: "Mouse speed, from -1.0 (slowest) to 1.0 (fastest). 0 leaves the device as-is.",
        kind: Kind::Float { default: 0.0, min: Some(-1.0), max: Some(1.0) },
    },
    Setting {
        key: "input:accel_profile",
        label: "Acceleration",
        help: "How pointer speed grows with how fast you move. Default leaves it to each device.",
        // A closed set since Hyprland 0.57, which refuses "" outright
        // ("bad value \"\""). Default is "" here and is never written —
        // see `hlconfig::codegen`. `custom` is not offered: it needs a step
        // and a list of points this row has no way to take.
        kind: Kind::TextEnum { default: "", choices: &["", "adaptive", "flat"] },
    },
    Setting {
        key: "input:force_no_accel",
        label: "Bypass pointer processing",
        help: "Sends the rawest possible pointer signal, overriding the settings above. Can desynchronise the cursor; not recommended.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:rotation",
        label: "Pointer rotation",
        help: "Rotates pointer movement, in degrees clockwise (0–359).",
        kind: Kind::Int { default: 0, min: Some(0), max: Some(359) },
    },
    Setting {
        key: "input:left_handed",
        label: "Swap left and right buttons",
        help: "Swaps the left and right mouse buttons.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:natural_scroll",
        label: "Natural scrolling",
        help: "Scrolling moves the content rather than the scrollbar. Touchpads have their own setting.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:scroll_factor",
        label: "Scroll speed",
        help: "Multiplier for scroll movement on external mice.",
        kind: Kind::Float { default: 1.0, min: Some(0.0), max: Some(20.0) },
    },
    Setting {
        key: "input:scroll_method",
        label: "Scroll method",
        help: "How scrolling is produced on devices without a wheel. Empty uses the device default.",
        kind: Kind::TextEnum {
            default: "",
            choices: &["", "2fg", "edge", "on_button_down", "no_scroll"],
        },
    },
    Setting {
        key: "input:scroll_button",
        label: "Scroll button",
        help: "Which button scrolls while held, when Scroll method is \"While holding a button\". 0 uses the device default.",
        kind: Kind::Int { default: 0, min: Some(0), max: Some(300) },
    },
    Setting {
        key: "input:scroll_button_lock",
        label: "Scroll button latches",
        help: "Press and release the scroll button to lock it on, instead of holding it.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:scroll_points",
        label: "Custom scroll curve",
        help: "\"<step> <points...>\" scroll curve. Only used when the acceleration profile is \"custom\".",
        kind: Kind::Text { default: "" },
    },
    Setting {
        key: "input:follow_mouse",
        label: "Focus follows the pointer",
        help: "Whether moving the cursor over a window focuses it.",
        kind: Kind::IntEnum { default: 1, choices: FOLLOW_MOUSE },
    },
    Setting {
        key: "input:follow_mouse_shrink",
        label: "Focus dead zone",
        help: "Shrinks unfocused windows' focus hitbox by this many pixels, creating a dead zone in the gaps. Only with focus-follows-mouse on.",
        kind: Kind::Int { default: 0, min: Some(0), max: Some(300) },
    },
    Setting {
        key: "input:follow_mouse_threshold",
        label: "Focus movement threshold",
        help: "How far the cursor must travel before the window under it takes focus. Only with focus-follows-mouse on.",
        kind: Kind::Float { default: 0.0, min: Some(0.0), max: Some(500.0) },
    },
    Setting {
        key: "input:mouse_refocus",
        label: "Refocus without crossing a border",
        help: "When off, focus only follows the mouse when it actually crosses a window boundary.",
        kind: Kind::Bool { default: true },
    },
    Setting {
        key: "input:focus_on_close",
        label: "Focus after closing a window",
        help: "Which window takes focus when the focused one closes.",
        kind: Kind::IntEnum { default: 0, choices: FOCUS_ON_CLOSE },
    },
    Setting {
        key: "input:float_switch_override_focus",
        label: "Refocus on float/tile switch",
        help: "Whether focus jumps to the window under the cursor when a window changes between tiled and floating.",
        kind: Kind::IntEnum { default: 1, choices: FLOAT_SWITCH },
    },
    Setting {
        key: "input:special_fallthrough",
        label: "See through empty special workspaces",
        help: "A special workspace holding only floating windows no longer blocks focusing the regular ones behind it.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:off_window_axis_events",
        label: "Scrolling outside a window",
        help: "What to do with scroll events landing in the gap or border around the focused window.",
        kind: Kind::IntEnum { default: 1, choices: OFF_WINDOW_AXIS },
    },
    Setting {
        key: "input:emulate_discrete_scroll",
        label: "Emulate stepped scrolling",
        help: "Turns smooth high-resolution scrolling into discrete steps for apps that expect them.",
        kind: Kind::IntEnum { default: 1, choices: DISCRETE_SCROLL },
    },
    // ---- input:touchpad ----
    Setting {
        key: "input:touchpad:tap_to_click",
        label: "Tap to click",
        help: "Tapping with one, two or three fingers sends left, right and middle click.",
        kind: Kind::Bool { default: true },
    },
    Setting {
        key: "input:touchpad:natural_scroll",
        label: "Natural scrolling",
        help: "Two-finger scrolling moves the content rather than the scrollbar.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:touchpad:disable_while_typing",
        label: "Ignore the touchpad while typing",
        help: "Ignores the touchpad briefly after a keystroke, so your palm doesn't move the cursor.",
        kind: Kind::Bool { default: true },
    },
    Setting {
        key: "input:touchpad:scroll_factor",
        label: "Scroll speed",
        help: "Multiplier for how far a two-finger scroll moves.",
        kind: Kind::Float { default: 1.0, min: Some(0.0), max: Some(20.0) },
    },
    Setting {
        key: "input:touchpad:tap_and_drag",
        label: "Tap and drag",
        help: "Tap then hold to start dragging without pressing the pad down.",
        kind: Kind::Bool { default: true },
    },
    Setting {
        key: "input:touchpad:drag_lock",
        label: "Drag lock",
        help: "Lifting your finger mid-drag doesn't drop what you're dragging.",
        kind: Kind::IntEnum { default: 0, choices: DRAG_LOCK },
    },
    Setting {
        key: "input:touchpad:drag_3fg",
        label: "Drag with several fingers",
        help: "Drag with three or four fingers instead of holding a click.",
        kind: Kind::IntEnum { default: 0, choices: DRAG_3FG },
    },
    Setting {
        key: "input:touchpad:clickfinger_behavior",
        label: "Right-click with two fingers",
        help: "One, two or three fingers pressing down send left, right and middle click, ignoring where on the pad you press.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:touchpad:middle_button_emulation",
        label: "Middle-click by pressing both buttons",
        help: "Pressing left and right together counts as a middle click.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:touchpad:tap_button_map",
        label: "Tap button order",
        help: "\"lrm\" maps two-finger tap to right click, \"lmr\" to middle click.",
        kind: Kind::TextEnum { default: "", choices: &["", "lrm", "lmr"] },
    },
    Setting {
        key: "input:touchpad:flip_x",
        label: "Invert horizontally",
        help: "Reverses left/right touchpad movement.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:touchpad:flip_y",
        label: "Invert vertically",
        help: "Reverses up/down touchpad movement.",
        kind: Kind::Bool { default: false },
    },
    // ---- input:touchdevice ----
    Setting {
        key: "input:touchdevice:enabled",
        label: "Use the touchscreen",
        help: "Turn off to ignore touch input entirely.",
        kind: Kind::Bool { default: true },
    },
    Setting {
        key: "input:touchdevice:output",
        label: "Screen it controls",
        help: "Which display touches land on. Empty stops auto-detection; leave as-is to let Hyprland choose.",
        kind: Kind::Text { default: "" },
    },
    Setting {
        key: "input:touchdevice:transform",
        label: "Touch rotation",
        help: "Rotates touch coordinates to match a rotated screen.",
        kind: Kind::IntEnum { default: 0, choices: TOUCH_TRANSFORM },
    },
    // ---- input:virtualkeyboard ----
    Setting {
        key: "input:virtualkeyboard:share_states",
        label: "Share key and modifier state",
        help: "Whether an on-screen keyboard shares held keys and modifiers with your physical one.",
        kind: Kind::IntEnum { default: 2, choices: SHARE_STATES },
    },
    Setting {
        key: "input:virtualkeyboard:release_pressed_on_close",
        label: "Release keys when closed",
        help: "Releases anything a virtual keyboard was holding down when it disappears, so a key can't stick.",
        kind: Kind::Bool { default: false },
    },
    // ---- input:tablettool ----
    Setting {
        key: "input:tablettool:eraser_button_mode",
        label: "Eraser button",
        help: "Whether the stylus eraser erases, or sends a button press you can bind.",
        kind: Kind::IntEnum { default: 0, choices: ERASER_MODE },
    },
    Setting {
        key: "input:tablettool:eraser_button_override",
        label: "Eraser button code",
        help: "Which button the eraser sends, when it's set to send one. 0 uses the default.",
        kind: Kind::Int { default: 0, min: Some(0), max: Some(0x2ff) },
    },
    Setting {
        key: "input:tablettool:pressure_range_min",
        label: "Minimum pressure",
        help: "Lowest pressure the stylus reports, 0.0–1.0. Negative uses the tool's own minimum.",
        kind: Kind::Float { default: -1.0, min: Some(-1.0), max: Some(1.0) },
    },
    Setting {
        key: "input:tablettool:pressure_range_max",
        label: "Maximum pressure",
        help: "Highest pressure the stylus reports, 0.0–1.0. Negative uses the tool's own maximum.",
        kind: Kind::Float { default: -1.0, min: Some(-1.0), max: Some(1.0) },
    },
    // ---- input:tablet ----
    // Ranges are Hyprland's own `vec2Range`s, so a value it would refuse —
    // taking the generated file with it — is refused here first.
    Setting {
        key: "input:tablet:output",
        label: "Screen it controls",
        help: "Which display the tablet maps to, by name. Empty maps it across every display.",
        kind: Kind::Text { default: "" },
    },
    Setting {
        key: "input:tablet:transform",
        label: "Tablet rotation",
        help: "Rotates the tablet's input, for a tablet used turned on the desk.",
        kind: Kind::IntEnum { default: 0, choices: TOUCH_TRANSFORM },
    },
    Setting {
        key: "input:tablet:left_handed",
        label: "Left-handed",
        help: "Turns the tablet's input half a turn, for a tablet used upside down.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:tablet:relative_input",
        label: "Move like a mouse",
        help: "The stylus moves the pointer from where it is, rather than to the spot it touches.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:tablet:region_position",
        label: "Mapped area position",
        help: "Where the area the tablet maps to starts, in pixels from the display's corner. 0, 0 with a size of 0, 0 is the whole display.",
        kind: Kind::Vec2 { default: (0.0, 0.0), min: (-20000.0, -20000.0), max: (20000.0, 20000.0) },
    },
    Setting {
        key: "input:tablet:absolute_region_position",
        label: "Position across all displays",
        help: "Measure the mapped area's position across the whole desktop instead of from the mapped display.",
        kind: Kind::Bool { default: false },
    },
    Setting {
        key: "input:tablet:region_size",
        label: "Mapped area size",
        help: "How big the area the tablet maps to is, in pixels. 0, 0 is the whole display.",
        kind: Kind::Vec2 { default: (0.0, 0.0), min: (-100.0, -100.0), max: (4000.0, 4000.0) },
    },
    Setting {
        key: "input:tablet:active_area_size",
        label: "Part of the tablet used",
        help: "How much of the tablet's surface is used, in millimetres. 0, 0 is all of it.",
        kind: Kind::Vec2 { default: (0.0, 0.0), min: (0.0, 0.0), max: (500.0, 500.0) },
    },
    Setting {
        key: "input:tablet:active_area_position",
        label: "Tablet area start",
        help: "Where the part of the tablet that's used starts, in millimetres from its corner.",
        kind: Kind::Vec2 { default: (0.0, 0.0), min: (0.0, 0.0), max: (500.0, 500.0) },
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn keys_are_unique() {
        let mut seen = HashSet::new();
        for s in SETTINGS {
            assert!(seen.insert(s.key), "duplicate catalog key: {}", s.key);
        }
    }

    #[test]
    fn every_setting_belongs_to_a_declared_category() {
        for s in SETTINGS {
            assert!(
                CATALOG.category(s.category()).is_some(),
                "{} is in undeclared category {}",
                s.key,
                s.category()
            );
        }
    }

    /// An empty category would render as a heading with nothing under it.
    #[test]
    fn every_category_has_settings() {
        for c in CATEGORIES {
            assert!(
                CATALOG.in_category(c.key).next().is_some(),
                "category {} has no settings",
                c.key
            );
        }
    }

    /// A default outside its own declared range would make the editor open
    /// showing a value it then refuses to save.
    #[test]
    fn defaults_sit_inside_their_declared_range() {
        for s in SETTINGS {
            match s.kind {
                Kind::Int { default, min, max } => {
                    assert!(min.is_none_or(|m| default >= m), "{}", s.key);
                    assert!(max.is_none_or(|m| default <= m), "{}", s.key);
                }
                Kind::Float { default, min, max } => {
                    assert!(min.is_none_or(|m| default >= m), "{}", s.key);
                    assert!(max.is_none_or(|m| default <= m), "{}", s.key);
                }
                Kind::IntEnum { default, choices } => {
                    assert!(choices.iter().any(|(v, _)| *v == default), "{}", s.key);
                }
                Kind::TextEnum { default, choices } => {
                    assert!(choices.contains(&default), "{}", s.key);
                }
                _ => {}
            }
        }
    }

    #[test]
    fn category_and_leaf_split_the_key() {
        let s = get("input:touchpad:flip_x").unwrap();
        assert_eq!(s.category(), "input:touchpad");
        assert_eq!(s.leaf(), "flip_x");
        let top = get("input:kb_layout").unwrap();
        assert_eq!(top.category(), "input");
        assert_eq!(top.leaf(), "kb_layout");
    }

    /// Labels are read by people who have never heard of Hyprland or XKB, so
    /// none may show a config name: no `&`, `:`, `_` or "XKB".
    #[test]
    fn no_input_label_uses_an_ampersand_a_colon_an_underscore_or_a_config_name() {
        for s in SETTINGS {
            for bad in ['&', ':', '_'] {
                assert!(!s.label.contains(bad), "{}: label {:?} has {:?}", s.key, s.label, bad);
            }
            assert!(!s.label.contains("XKB"), "{}: {:?}", s.key, s.label);
        }
    }

    /// The words `.forge/settings/design-devices.json` gives the rows it names.
    /// A label drifting back to a config-ish word fails here, not on a screen.
    #[test]
    fn the_rows_the_design_names_use_its_words() {
        for (key, label) in [
            ("input:sensitivity", "Pointer speed"),
            ("input:touchpad:tap_to_click", "Tap to click"),
            ("input:touchpad:disable_while_typing", "Ignore the touchpad while typing"),
            ("input:touchpad:clickfinger_behavior", "Right-click with two fingers"),
            ("input:left_handed", "Swap left and right buttons"),
            ("input:repeat_delay", "Repeat delay"),
            ("input:repeat_rate", "Repeat speed"),
            ("input:accel_profile", "Acceleration"),
            ("input:follow_mouse", "Focus follows the pointer"),
            ("input:touchpad:drag_3fg", "Drag with several fingers"),
            ("input:touchpad:middle_button_emulation", "Middle-click by pressing both buttons"),
            ("input:touchdevice:enabled", "Use the touchscreen"),
            ("input:touchdevice:output", "Screen it controls"),
            ("input:tablet:output", "Screen it controls"),
            ("input:tablet:active_area_size", "Part of the tablet used"),
        ] {
            assert_eq!(get(key).unwrap().label, label, "{key}");
        }
    }
}
