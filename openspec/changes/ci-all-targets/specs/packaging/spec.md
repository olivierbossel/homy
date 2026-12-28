## ADDED Requirements

### Requirement: Every target built and tested
Each change to what ships SHALL build, from one commit, the server (Linux x86-64 and arm64, macOS arm64, Windows x86-64), Homy
Server on the same systems, the desktop app on Linux, macOS and Windows, and the iOS and Android apps. Each SHALL be tested as
it is installed, against the server of the same build: the server and Homy Server start, answer on their one port, stop and
keep their data; the apps go through their setup, sign in and show Today, on an iPhone, an iPad, an Android phone and an
Android tablet. A failure of any SHALL fail the whole.

#### Scenario: An app that no longer links
- **WHEN** a change breaks the build of the iPhone app only
- **THEN** the checks of that change fail and name the iPhone app

### Requirement: Complete releases
A release SHALL be made by the same builds and tests, and SHALL be published only when all of them passed, with every installer
and a file of checksums. With Apple's signing secrets, the macOS apps SHALL be signed and notarized and the iOS app sent to
TestFlight; without them the release SHALL say which files aren't signed.

#### Scenario: One target fails
- **WHEN** a release's Windows installer fails its test
- **THEN** nothing is published
