# digests Specification

## Purpose
Sends each member who wants it a daily or weekly summary of what matters to them, in their linked
chats.

## Requirements

### Requirement: Digest settings
Each member SHALL choose, per household, a digest that is off, daily or weekly, with an hour
and (weekly) a weekday, in their time zone. A digest SHALL need chat channels allowed for the
member and at least one linked chat.

#### Scenario: Turning a daily digest on
- **WHEN** a member with a linked Telegram chat sets a daily digest at 07:00
- **THEN** the setting is saved and the next digest is due at 07:00 on their next morning

#### Scenario: No linked chat
- **WHEN** a member without a linked chat tries to turn a digest on
- **THEN** the request is refused with 409 and the app explains how to link a chat

### Requirement: Digest content
A digest SHALL contain, for the member's apps and what they can see, today's (or the week's)
calendar, bills overdue or due soon, chores left for them and chores waiting for their OK,
their tasks that are late or due, Inbox items to review, and for weekly digests the shopping list count and for daily digests
photos from this day. A digest with nothing to say SHALL NOT be sent.

#### Scenario: Private items stay private
- **WHEN** another adult has a private event today
- **THEN** it is not in the member's digest

#### Scenario: Apps that are off
- **WHEN** Invoices is off for the member
- **THEN** their digest has no Bills section

#### Scenario: Tasks due today
- **WHEN** a task given to the member is due today, and another next month
- **THEN** their daily digest has the first one only

### Requirement: Digest delivery
The server SHALL send each due digest once to every chat the member linked, and members SHALL
be able to preview it and send one now.

#### Scenario: Sent once
- **WHEN** two servers check due digests at the same time
- **THEN** the member gets one digest

#### Scenario: Send now
- **WHEN** a member presses "Send me one now"
- **THEN** the current digest goes to their linked chats
