//! The tables a `.homy` archive holds, in the order they are imported: each one says how its rows
//! are chosen, what they point to, and what is left out on the way.

use crate::apps::AppId;

/// How the rows of a table are chosen for an export.
#[derive(Debug, Clone, Copy)]
pub enum Pick {
    /// By their space (and, for the `mine` scope, who created them).
    Space,
    /// The children of rows already chosen in another table: `(column, table)`.
    Parent(&'static str, &'static str),
    /// By space, and also the children of chosen parents; the parents of the rows chosen by space
    /// come along (an event the member added to the Family calendar brings the calendar).
    SpaceOrParent(&'static str, &'static str),
    /// The member's own rows: `user_id = me`.
    Mine,
    /// The rows that chosen rows point to (categories).
    Referenced,
}

#[derive(Debug)]
pub struct Table {
    pub name: &'static str,
    /// Its app; rows of apps that are off are still exported and imported.
    pub app: Option<AppId>,
    pub pick: Pick,
    /// Columns pointing to rows of the archive: `(column, table)`. A pointer to a row that is not
    /// in the archive becomes NULL, or skips the row when the column is required.
    pub refs: &'static [(&'static str, &'static str)],
    /// Columns naming a member: they become the importer.
    pub users: &'static [&'static str],
    /// Columns left out: sync state, derived data, links to other members' things.
    pub drop: &'static [&'static str],
    /// File columns, and whether the file is derived (a thumbnail: outside the quota).
    pub files: &'static [(&'static str, bool)],
    /// Values set on import.
    pub set: &'static [(&'static str, Fixed)],
    /// The table has an `id` primary key (link tables don't).
    pub has_id: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum Fixed {
    Bool(bool),
    Text(&'static str),
}

const T: Table = Table {
    name: "",
    app: None,
    pick: Pick::Space,
    refs: &[],
    users: &["created_by"],
    drop: &[],
    files: &[],
    set: &[],
    has_id: true,
};

/// Every exported table, parents before children.
pub const TABLES: &[Table] = &[
    Table {
        name: "categories",
        app: Some(AppId::Money),
        pick: Pick::Referenced,
        users: &[],
        ..T
    },
    Table {
        name: "folders",
        app: Some(AppId::Documents),
        refs: &[("parent_id", "folders")],
        ..T
    },
    Table {
        name: "documents",
        app: Some(AppId::Documents),
        refs: &[("folder_id", "folders"), ("file_id", "files")],
        drop: &[
            "merchant_id",
            "requested_space_id",
            "family_requested_at",
            "search",
        ],
        files: &[("file_id", false)],
        ..T
    },
    Table {
        name: "drive_folders",
        refs: &[("parent_id", "drive_folders")],
        users: &["created_by", "deleted_by"],
        ..T
    },
    Table {
        name: "drive_files",
        refs: &[("folder_id", "drive_folders"), ("file_id", "files")],
        users: &["created_by", "deleted_by"],
        files: &[("file_id", false)],
        ..T
    },
    Table {
        name: "calendars",
        app: Some(AppId::Calendar),
        drop: &["account_id", "remote_id", "synced_at", "sync_error"],
        set: &[
            ("is_default", Fixed::Bool(false)),
            ("read_only", Fixed::Bool(false)),
            ("source", Fixed::Text("local")),
        ],
        ..T
    },
    Table {
        name: "events",
        app: Some(AppId::Calendar),
        pick: Pick::SpaceOrParent("calendar_id", "calendars"),
        refs: &[
            ("calendar_id", "calendars"),
            ("parent_id", "events"),
            ("document_id", "documents"),
        ],
        drop: &["remote_href", "remote_etag"],
        set: &[("remote_dirty", Fixed::Bool(false))],
        ..T
    },
    Table {
        name: "address_books",
        app: Some(AppId::Contacts),
        drop: &["account_id", "remote_id", "synced_at", "sync_error"],
        set: &[
            ("is_default", Fixed::Bool(false)),
            ("read_only", Fixed::Bool(false)),
            ("source", Fixed::Text("local")),
        ],
        ..T
    },
    Table {
        name: "contacts",
        app: Some(AppId::Contacts),
        pick: Pick::SpaceOrParent("address_book_id", "address_books"),
        refs: &[("address_book_id", "address_books")],
        drop: &["user_id", "remote_href", "remote_etag", "remote_dirty"],
        ..T
    },
    Table {
        name: "contact_photos",
        app: Some(AppId::Contacts),
        pick: Pick::Parent("contact_id", "contacts"),
        refs: &[("contact_id", "contacts")],
        users: &[],
        has_id: false,
        ..T
    },
    Table {
        name: "shopping_lists",
        app: Some(AppId::Shopping),
        ..T
    },
    Table {
        name: "shopping_items",
        app: Some(AppId::Shopping),
        pick: Pick::Parent("list_id", "shopping_lists"),
        refs: &[("list_id", "shopping_lists")],
        ..T
    },
    Table {
        name: "todo_lists",
        app: Some(AppId::Todo),
        ..T
    },
    Table {
        name: "todo_sections",
        app: Some(AppId::Todo),
        pick: Pick::Parent("list_id", "todo_lists"),
        refs: &[("list_id", "todo_lists")],
        users: &[],
        ..T
    },
    Table {
        name: "todo_tasks",
        app: Some(AppId::Todo),
        pick: Pick::Parent("list_id", "todo_lists"),
        refs: &[
            ("list_id", "todo_lists"),
            ("section_id", "todo_sections"),
            ("parent_id", "todo_tasks"),
        ],
        // Who they were given to, who did them and who offered a reward are members of the other
        // household.
        drop: &[
            "assignee_id",
            "completed_by",
            "next_id",
            "next_due",
            "reward_minor",
            "reward_prize",
            "reward_by",
        ],
        ..T
    },
    Table {
        name: "todo_attachments",
        app: Some(AppId::Todo),
        pick: Pick::Parent("task_id", "todo_tasks"),
        refs: &[("task_id", "todo_tasks"), ("file_id", "files")],
        files: &[("file_id", false)],
        ..T
    },
    Table {
        name: "todo_comments",
        app: Some(AppId::Todo),
        pick: Pick::Parent("task_id", "todo_tasks"),
        refs: &[("task_id", "todo_tasks")],
        // Nobody else's words become the importer's.
        users: &[],
        drop: &["created_by"],
        ..T
    },
    Table {
        name: "albums",
        app: Some(AppId::Photos),
        refs: &[("parent_id", "albums")],
        ..T
    },
    Table {
        name: "photos",
        app: Some(AppId::Photos),
        refs: &[
            ("file_id", "files"),
            ("thumb_file_id", "files"),
            ("preview_file_id", "files"),
            ("motion_file_id", "files"),
            ("video_file_id", "files"),
            ("home_album_id", "albums"),
        ],
        drop: &[
            "requested_space_id",
            "family_requested_at",
            "embedding",
            "embed_model",
        ],
        files: &[
            ("file_id", false),
            ("motion_file_id", false),
            ("video_file_id", false),
            ("thumb_file_id", true),
            ("preview_file_id", true),
        ],
        ..T
    },
    Table {
        name: "album_photos",
        app: Some(AppId::Photos),
        pick: Pick::Parent("album_id", "albums"),
        refs: &[("album_id", "albums"), ("photo_id", "photos")],
        users: &[],
        has_id: false,
        ..T
    },
    Table {
        name: "photo_tags",
        app: Some(AppId::Photos),
        pick: Pick::Parent("photo_id", "photos"),
        refs: &[("photo_id", "photos")],
        users: &[],
        has_id: false,
        ..T
    },
    Table {
        name: "accounts",
        app: Some(AppId::Money),
        ..T
    },
    Table {
        name: "transactions",
        app: Some(AppId::Money),
        pick: Pick::Parent("account_id", "accounts"),
        refs: &[
            ("account_id", "accounts"),
            ("category_id", "categories"),
            ("document_id", "documents"),
        ],
        users: &[],
        drop: &["merchant_id", "transfer_id"],
        ..T
    },
    Table {
        name: "account_balances",
        app: Some(AppId::Money),
        pick: Pick::Parent("account_id", "accounts"),
        refs: &[
            ("account_id", "accounts"),
            ("source_document_id", "documents"),
        ],
        ..T
    },
    Table {
        name: "money_goals",
        app: Some(AppId::Money),
        refs: &[("account_id", "accounts")],
        ..T
    },
    Table {
        name: "invoices",
        app: Some(AppId::Money),
        refs: &[
            ("document_id", "documents"),
            ("paid_transaction_id", "transactions"),
        ],
        users: &["created_by", "paid_by"],
        drop: &["merchant_id"],
        ..T
    },
    Table {
        name: "subscriptions",
        app: Some(AppId::Money),
        refs: &[("document_id", "documents"), ("category_id", "categories")],
        drop: &["merchant_id"],
        ..T
    },
    // One budget per space (0105): monthly amounts, one-month amounts and planned costs.
    Table {
        name: "budgets",
        app: Some(AppId::Money),
        refs: &[("category_id", "categories")],
        ..T
    },
    Table {
        name: "budget_months",
        app: Some(AppId::Money),
        refs: &[("category_id", "categories")],
        ..T
    },
    Table {
        name: "budget_items",
        app: Some(AppId::Money),
        refs: &[("category_id", "categories")],
        ..T
    },
    Table {
        name: "assistant_conversations",
        app: None,
        pick: Pick::Mine,
        users: &["user_id"],
        ..T
    },
    Table {
        name: "assistant_messages",
        app: None,
        pick: Pick::Parent("conversation_id", "assistant_conversations"),
        refs: &[("conversation_id", "assistant_conversations")],
        users: &[],
        ..T
    },
];

/// The records of external apps, in an archive: they name their app, so they aren't rows of a
/// [`Table`].
pub const EXTERNAL: &str = "ext_records";

pub fn table(name: &str) -> Option<&'static Table> {
    TABLES.iter().find(|t| t.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parents_come_first() {
        for (i, t) in TABLES.iter().enumerate() {
            for (_, target) in t.refs {
                if *target == "files" || *target == t.name {
                    continue;
                }
                let j = TABLES.iter().position(|x| x.name == *target).unwrap();
                assert!(j < i, "{} points to {} which comes later", t.name, target);
            }
            if let Pick::Parent(_, p) | Pick::SpaceOrParent(_, p) = t.pick {
                assert!(table(p).is_some(), "{}", t.name);
            }
        }
    }
}
