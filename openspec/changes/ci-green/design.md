## Backups of files that change
The `tar` crate looks for holes in a file, and fails when the file grew since its size was read. Without that search it
would write more bytes than the header says, which breaks everything after. So Homy writes exactly the size it read: a
file that grew is cut there, one that shrank is filled with zeros, one deleted since the folder was listed is left out.
Uploaded files don't change once stored; what grows is logs and downloads. Holes are written as zeros, which gzip removes.

## The tab in the address
Tabs kept their own state and were rebuilt when `?tab=` changed, which dropped a click made while the page opened. With
the tab in the address only, the last choice wins. It replaces the history entry: Back leaves Installation.

## One version
`server/Cargo.toml` is the reference. A script that writes every place was chosen over reading one file at build time:
Xcode and Cargo want a literal. Versions are `1.2.3` only, since Windows installers and the App Store take nothing else.
