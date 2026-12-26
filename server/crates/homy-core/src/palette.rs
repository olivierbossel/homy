//! The colors and icons members choose from: spaces, calendars and address books share the colors.
//! They are names; each client maps a color to a hue and an icon to a drawing.

use crate::{Error, Result};

/// The colors a space, a calendar or an address book may have.
pub const COLORS: &[&str] = &[
    "violet", "blue", "teal", "green", "amber", "orange", "red", "pink",
];

/// The icons a space may have.
pub const SPACE_ICONS: &[&str] = &[
    "users",
    "group",
    "lock",
    "home",
    "heart",
    "gift",
    "baby",
    "plane",
    "briefcase",
    "paw",
    "book",
    "star",
];

fn known<'a>(list: &[&'a str], what: &str, value: &str) -> Result<&'a str> {
    list.iter()
        .find(|k| **k == value)
        .copied()
        .ok_or_else(|| Error::validation(format!("unknown {what}: {value}")))
}

pub fn check_color(c: &str) -> Result<&'static str> {
    known(COLORS, "color", c)
}

pub fn check_space_icon(i: &str) -> Result<&'static str> {
    known(SPACE_ICONS, "icon", i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_names() {
        assert!(check_color("teal").is_ok() && check_color("chartreuse").is_err());
        assert!(check_space_icon("paw").is_ok() && check_space_icon("skull").is_err());
    }
}
