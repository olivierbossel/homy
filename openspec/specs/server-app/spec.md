# server-app Specification

## Purpose
Defines Homy Server, the desktop app that runs a household's server on a computer with a screen: its first steps, its
window, its tray icon, and how the server lives and stops with it.

## Requirements

### Requirement: The server as an app
Homy Server SHALL be an app for Linux, macOS and Windows that runs `homy-server` without a terminal. Closing its window
SHALL leave the server running with an icon in the menu bar or tray; quitting SHALL stop the server and its database. Only
one SHALL run at a time: opening it again shows its window. The server SHALL never outlive the app.

#### Scenario: Closing the window
- **WHEN** a person closes the window while the server runs
- **THEN** the server goes on, and the icon opens the window again

#### Scenario: The app dies
- **WHEN** the app is killed
- **THEN** the server stops cleanly, and starts again with the app

### Requirement: First steps
The first time, Homy Server SHALL ask for the language, the data folder, the port and who can connect, and whether it
starts with the computer and is reached from anywhere, each with a value that works. It SHALL check the folder (can be
written, free space, already holds a Homy) and the port (taken: it offers a free one) before going on. It SHALL then start
the server and open the browser to create the household.

#### Scenario: A taken port
- **WHEN** another program uses port 8787
- **THEN** the app says so and offers the next free port

#### Scenario: An existing Homy
- **WHEN** a person chooses a folder that already holds a Homy
- **THEN** the app says that it will use it, and its accounts are there once started

### Requirement: The window
The window SHALL show whether the server runs, its addresses, and a QR code and pairing code for the apps. It SHALL let the
person start, stop and restart it, change its options, read its latest logs, back it up to a file and restore one. When the
server can't start it SHALL say why in plain words with what to do. Changing the port, the folder or who can connect SHALL
restart the server after a confirmation. Changing the folder SHALL never move or delete data, and restoring SHALL say what
it replaces before it does.

#### Scenario: Another port
- **WHEN** a person changes the port and confirms
- **THEN** the server restarts there with the same data

#### Scenario: The disk is full
- **WHEN** the server can't start for lack of space
- **THEN** the window says that the disk is full, not a code
