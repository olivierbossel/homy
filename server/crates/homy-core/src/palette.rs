//! The colors of calendars and address books, and the icons of spaces, that members choose from.
//! They are names; each client maps a color to a hue and an icon to a drawing.

use crate::{Error, Result};

/// The colors a calendar or an address book may have.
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

/// SQL for the color of a space's default calendar or address book, where `s` is the space and
/// `table` holds them: Family's and a member's own always look the same, and a shared space's takes
/// the color the fewest of the household have.
pub fn default_color_sql(table: &str) -> String {
    // Those two last: their calendars may not be made yet.
    let (kept, free): (Vec<&str>, Vec<&str>) = COLORS
        .iter()
        .partition(|c| matches!(**c, "blue" | "violet"));
    let colors = [free, kept].concat().join("', '");
    format!(
        "CASE s.kind WHEN 'family' THEN 'blue' WHEN 'personal' THEN 'violet' ELSE
             (SELECT c.name FROM unnest(ARRAY['{colors}']) WITH ORDINALITY AS c(name, rank)
              ORDER BY (SELECT count(*) FROM {table} t
                        WHERE t.household_id = s.household_id AND t.color = c.name), c.rank
              LIMIT 1) END"
    )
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
