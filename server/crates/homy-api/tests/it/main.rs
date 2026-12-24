//! Integration tests of the API, against a real Postgres (`#[sqlx::test]`). One binary for
//! every area: each file was its own binary, linked whole, which filled `target/`.
//! Run one area with `cargo test -p homy-api --test it <area>::`. A new area is a file here
//! plus its `mod` line below.

mod common;

mod accounts;
mod activity;
mod ai;
mod albums;
mod apps;
mod assistant;
mod assistant_mail;
mod auth;
mod backup_restore;
mod bank_email;
mod budget;
mod caldav;
mod calendar;
mod calendar_external;
mod calendar_scheduling;
mod calendars;
mod carddav;
mod channels;
mod chores;
mod connections;
mod contact_books;
mod contacts;
mod contacts_external;
mod digests;
mod document_scans;
mod documents;
mod documents_entries;
mod documents_ocr;
mod documents_organize;
mod files_view;
mod foundation;
mod guests;
mod households_multi;
mod inbox;
mod instance;
mod invoices;
mod mailboxes;
mod members;
mod merchants;
mod money_insights;
mod money_planning;
mod openapi;
mod photo_insights;
mod photo_sync;
mod photos;
mod portability;
mod remote;
mod shared_spaces;
mod shopping;
mod space_view;
mod spaces;
mod storage;
mod storage_encryption;
mod storage_import;
mod subscriptions;
mod updates;
mod upgrades;
mod videos;
