## ADDED Requirements

### Requirement: Mail tools
The assistant SHALL offer mail tools for the member's own connected mail accounts, within each
account's assistant access: `mail_search` and `mail_read` (read), `mail_draft` (draft) and
`mail_send` (send). Mail SHALL be read live from the account and not stored, except attachments
the member asks to save, which go to their inbox. `mail_send` SHALL NOT deliver anything: it
prepares a message that waits for the member's confirmation. A read-only assistant SHALL get
`mail_search` and `mail_read` at most. The MCP endpoint SHALL list and allow the same tools.

#### Scenario: Search the inbox
- **WHEN** a member with a `read` account asks "did the plumber write?"
- **THEN** the assistant searches that account's inbox and answers from the messages found

#### Scenario: Save an attachment
- **WHEN** the member asks to file the PDF of a message
- **THEN** `mail_read` with `save_attachments` puts it in the member's inbox

#### Scenario: Send waits for the member
- **WHEN** the assistant calls `mail_send`
- **THEN** no mail is delivered and the message waits for the member's confirmation

#### Scenario: Read-only member
- **WHEN** a member's assistant is read-only and their account allows `send`
- **THEN** only `mail_search` and `mail_read` are offered
