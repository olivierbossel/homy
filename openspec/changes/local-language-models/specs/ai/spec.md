## ADDED Requirements

### Requirement: Language models on this server
The assistant, reading documents, sorting transactions and photo descriptions SHALL accept a language
model of the server's catalog. Homy SHALL download it, with the program that runs it, and check both
against their published checksums; run it only while something needs it; and free its memory after
five minutes without work. At most one SHALL be in memory. A person waiting for an answer SHALL come
before background work, and work already running SHALL finish before another model is loaded. The
program SHALL listen on the server itself only, and SHALL stop when Homy stops.

#### Scenario: Nothing leaves the server
- **WHEN** the assistant and reading documents use a language model on the server
- **THEN** questions, documents and pictures are sent to no provider

#### Scenario: Two models
- **WHEN** the assistant uses one language model and reading documents another, and both have work
- **THEN** they take turns, and only one is in memory at a time

#### Scenario: The model stops working
- **WHEN** the program that runs the model exits while it answers
- **THEN** that request fails with an error that says so, Homy keeps running, and the next request
  starts it again

### Requirement: Advice on language models
Settings → AI SHALL show the server's processor, memory and graphics card, and for each language model
its download size, the memory it takes, whether it sees pictures and how it suits the server:
recommended, runs well, slow, or too big with the memory a server would need. At most one SHALL be
recommended: the best that runs well there. The advice SHALL count the memory a container may use and
leave room for the system, the database and Homy. Once a model is downloaded, Homy SHALL time it on a
sample bill and show the result, and SHALL name a lighter model when it is slow. Picking a model for
one use SHALL offer to use it for the others too, and SHALL NOT do so unless asked.

#### Scenario: Too big
- **WHEN** an installation admin picks a model the server has no memory for
- **THEN** it can't be chosen, the list says how much memory it needs, and the API answers 400

#### Scenario: Nothing fits
- **WHEN** no language model fits the server
- **THEN** the settings say so and point to an online service or a provider at home

#### Scenario: Not the installation admin
- **WHEN** an owner who doesn't administer the installation opens the list
- **THEN** they can choose the models already on the server, and learn who can download the others

### Requirement: Large model downloads
A model's download SHALL resume where it stopped after a lost connection or a restart of the server,
and the whole file SHALL be checked before use. An installation admin SHALL be able to cancel it. It
SHALL NOT start when the disk has no room for it. A language model SHALL NOT be downloaded until
someone chooses it.

#### Scenario: The server restarts
- **WHEN** the server restarts while a model downloads
- **THEN** the download goes on from where it was

#### Scenario: Cancelling
- **WHEN** an installation admin cancels a download
- **THEN** what was downloaded is deleted, and what chose the model says it is not on the server

#### Scenario: Not enough disk
- **WHEN** an installation admin picks a model larger than the free disk space
- **THEN** the choice is refused with the space it needs, and nothing changes
