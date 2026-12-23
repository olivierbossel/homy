## 1. Server
- [x] 1.1 Reader: `recurrings` and `appointments` (up to 5), with older readings' single payment and appointment still read
- [x] 1.2 Entries: one suggestion per payment and per appointment, each with a key; adding or dismissing settles that key; older links settle their whole kind
- [x] 1.3 Dismiss route `?key=`; keys checked against the entry's kind
- [x] 1.4 Assistant: `key` in `add_document_entry` and `dismiss_document_entry`

## 2. App
- [x] 2.1 Regenerated API client; dismiss hook with `key`; one form per suggestion

## 3. Tests
- [x] 3.1 Unit: older and newer readings' payments and appointments; keys name a kind
- [x] 3.2 Integration: two policies and two dates suggested; one added, one dismissed by key, a key of another kind refused (400), the rest added by the assistant
- [x] 3.3 e2e: a letter about two policies shows two subscriptions; adding one leaves the other, which can be dismissed
