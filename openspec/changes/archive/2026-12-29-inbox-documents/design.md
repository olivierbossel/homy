# Design

- **The feed reads, it doesn't keep.** What waits stays in its app; `inbox/feed.rs` asks each source. An
  answer given in the app is an answer in the Inbox, and nothing can get out of step.
- **The score is the reader's confidence less what is missing**, so it can be explained in the panel. A bill
  nobody could pay is at most 50; a QR-bill, whose payment is exact, at least 95.
- **What simple rules guess always waits**: they give no measure of being right.
- **A receipt goes to Documents, not to the bills to pay**: it is paid. Its expense is suggested there.
- **Edits are kept as a `FileRequest`** on the item, so that accepting from the list uses them.
- Items dismissed before stay as they are, for the API; the app no longer dismisses.
