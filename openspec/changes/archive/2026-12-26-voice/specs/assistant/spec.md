## ADDED Requirements
### Requirement: Speak to the assistant
A member who can use the assistant SHALL be able to record what they want to ask, when the household
has something that listens. The words SHALL come back in the message box, to check, correct and send;
nothing SHALL be sent before that. The member SHALL see that the microphone is on and for how long, and
SHALL be able to drop the recording. The microphone SHALL go off when they stop, drop it or close
the assistant. A recording SHALL NOT be longer than five minutes, and SHALL NOT be stored.

#### Scenario: Speak and send
- **WHEN** a member records a question and stops
- **THEN** its words are in the message box, and it is asked once they press Send

#### Scenario: No microphone access
- **WHEN** the browser refuses the microphone
- **THEN** the app says how to allow it

#### Scenario: Nothing listens
- **WHEN** voice is set to simple, or the assistant is turned off for the member
- **THEN** the assistant shows no microphone, and the server refuses recordings with 409
