# website Specification

## Purpose
Defines homy.space: what the public website and documentation offer, and how they stay true to Homy.

## Requirements

### Requirement: Public website
The project SHALL have a public website that says what Homy does for a household, in plain words and with screenshots of the real app, without needing an account. It SHALL claim only what Homy does.

#### Scenario: A family looks at a feature
- **WHEN** a visitor opens a feature's page
- **THEN** they see what it does, with a picture of the app showing invented data

#### Scenario: Light and dark
- **WHEN** a visitor's system is dark, or they choose dark
- **THEN** the pages and the screenshots are dark, and the choice is kept on their next pages

#### Scenario: No release yet
- **WHEN** Homy has no published release
- **THEN** the download page says so and explains how to install from source, and shows no download button

### Requirement: Private visits
The website SHALL set no cookies, run no analytics and load nothing from other sites when a page opens, except the pictures of public supporters, which come from GitHub.

#### Scenario: Opening a page
- **WHEN** a visitor opens any page
- **THEN** every script, style, font and picture of the page comes from the website itself, except a supporter's picture

### Requirement: Documentation
The website SHALL hold the documentation to host Homy, use its API and contribute, with search. The guides in `docs/` SHALL be its source, and the API reference SHALL list every endpoint of the server's API document.

#### Scenario: A guide gains a section
- **WHEN** a new section in `docs/` has no page on the website
- **THEN** building the website fails and names the section

#### Scenario: Searching with the keyboard
- **WHEN** a visitor presses Ctrl or Cmd and K, types a word and presses Enter
- **THEN** the best matching page opens

### Requirement: Donations
The website SHALL let a visitor choose an amount and a frequency, then continue on GitHub Sponsors, and SHALL list the public supporters without amounts.

#### Scenario: Monthly donation of a chosen amount
- **WHEN** a visitor picks "Monthly", enters 42 and continues
- **THEN** GitHub's checkout opens for 42 dollars a month

#### Scenario: The supporters can't be had
- **WHEN** the list isn't available
- **THEN** the page says so and links to GitHub, and donating still works
