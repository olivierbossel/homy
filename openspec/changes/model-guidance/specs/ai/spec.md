## ADDED Requirements
### Requirement: What this server suits
Installation → Models SHALL show the server's processor, memory, graphics card and free disk space, and
advise on language models: the one recommended with the reason and that it is optional, that one is already
there, or that none can run and what households can use instead. Settings → AI SHALL name the recommended
one while something it could do goes without AI.

#### Scenario: A server that suits a language model
- **WHEN** an installation admin opens Models and no language model is on the server
- **THEN** the recommended one is named with its size and why, can be downloaded there, and is said to be
  optional

#### Scenario: Something goes without AI
- **WHEN** an owner opens Settings → AI, a language model suits the server, and the assistant is off
- **THEN** the settings name that model and what it could do, and offer to choose one

### Requirement: Models by use
Installation → Models SHALL group the models by what they are for and say for each group whether something is
left to do. Each model SHALL say when to choose it, and Homy's default SHALL be named as such.

#### Scenario: Nothing left to do
- **WHEN** the default models are on the server
- **THEN** their groups say so

### Requirement: Test results of local models
Where Homy tested a model, its results SHALL show as a rating in words, worked out from the measured
counts. Tested models of a group SHALL be comparable side by side, with the numbers, what each takes, and
how the tests were made and their limits. A reading time measured on this server SHALL take the place of
the test machine's.

#### Scenario: Comparing
- **WHEN** the admin compares the language models
- **THEN** each task shows the rating and the count for each model, and a model not tested on it says so

#### Scenario: A catalog without results
- **WHEN** the server uses a catalog of its own without test results
- **THEN** its models are listed and can be downloaded, without ratings

### Requirement: Choosing among models of this server
In Settings → AI, a use that several models of this server can do SHALL show for each when to choose it and
its rating for that use. A use for which a model was not scored SHALL say so, and SHALL NOT show another
use's score as its own.

#### Scenario: Choosing between two face models
- **WHEN** an owner opens the models for faces
- **THEN** each says when to choose it and how well it recognises people, and the default is named

#### Scenario: A use never scored
- **WHEN** an owner opens the models for photo descriptions
- **THEN** each says Homy hasn't scored this use
