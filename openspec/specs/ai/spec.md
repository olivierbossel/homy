# ai Specification

## Purpose
Defines how Homy uses AI models: the providers and models a household chooses for each capability,
the shape of what they return, and how their use is measured, limited and tested.

## Requirements

### Requirement: Structured extraction contract
Each provider SHALL return JSON that matches a caller-supplied JSON schema. It SHALL work from
text instructions and image attachments, and Claude SHALL also accept PDF attachments. Refusals,
truncated output and unsupported attachments SHALL be reported as typed errors, never as partial
results.

#### Scenario: Claude extraction
- **WHEN** an image and a schema are sent to the Claude provider
- **THEN** the request uses structured outputs and the configured model, with refusal fallbacks
  enabled
- **AND** the parsed JSON object is returned

#### Scenario: Refusal
- **WHEN** the model stops with a refusal
- **THEN** the provider returns a refusal error

### Requirement: AI usage metering
Every AI call SHALL be recorded per household, member, month and kind (chat, scan, categorize),
with the call count and the input and output tokens the provider reports.

#### Scenario: A chat message is recorded
- **WHEN** a member sends a message to the assistant
- **THEN** their chat usage for the month grows by one message and the tokens used

### Requirement: AI limits
When AI is turned off for a member, or their monthly message limit is reached, the assistant SHALL
refuse with a message that names the limit and says the household owner can change it. When the
monthly scan limit is reached, uploads SHALL be kept and sent to review without AI reading, with a
note.

#### Scenario: Message limit reached
- **WHEN** a member with a limit of 1 message sends a second message in the same month
- **THEN** the server answers 409 saying the monthly assistant limit is reached

### Requirement: AI providers per household
A household SHALL register any number of AI providers: Claude, OpenAI, Ollama, or a server that
speaks OpenAI's API. Each SHALL have a name, a model, and as needed an embedding model, a URL and an
API key. Claude and OpenAI SHALL require a key; an OpenAI-compatible server SHALL require its URL.
API keys SHALL be stored sealed with the server key and never returned. Only admins SHALL add,
change, test or remove providers.

#### Scenario: Admin adds Claude
- **WHEN** an admin adds a Claude provider with a key
- **THEN** it is listed with `has_api_key` true, and the key appears nowhere in any response

#### Scenario: Key kept or cleared
- **WHEN** an admin saves the provider without a key
- **THEN** the stored key is kept; saving an empty key clears it

#### Scenario: Members read only
- **WHEN** a member adds, changes, tests or removes a provider, or changes a capability
- **THEN** the request is rejected with 403

#### Scenario: Keys from before sealing
- **WHEN** the server starts with keys stored before they were sealed
- **THEN** it seals them, and they keep working

### Requirement: AI choice per capability
Each AI capability SHALL be set separately to the operator's provider, one of the household's
providers (with its own model or another one of that service), a model downloaded to the server, the
simple way without AI, or off. The capabilities are:
- photos: visual analysis (`photo_vision`: search by description, things and animals, documents among
  photos), faces (`faces`), descriptions (`photo_captions`), and duplicates and blurry photos
  (`photo_quality`)
- documents: text in scans (`document_text`), reading bills, documents and bank statements
  (`document_reading`), search by meaning (`embeddings`), sorting transactions (`sorting`) and
  translation (`translation`)
- the assistant (`chat`)

#### Scenario: Reading scans on the server
- **WHEN** an admin sets text in scans to a downloaded PaddleOCR model
- **THEN** documents are read with it and no image is sent to a provider for its text

#### Scenario: Reading scans with a service
- **WHEN** an admin sets text in scans to a provider, and reading documents to another one
- **THEN** the first gets the image of a scan, and the second only its text
- **AND** it counts as one document read with AI

#### Scenario: Another model of the provider
- **WHEN** an admin sets sorting to a provider with another model than its own
- **THEN** transactions are sorted with that model, and the assistant keeps the provider's own

### Requirement: Default AI choices
Until the household chooses, a capability SHALL use the first of these that can do it:
1. the operator's provider when it is set up, for reading documents, document search, sorting,
   translation and the assistant only
2. the server's default local model for it, except for duplicates and blurry photos
3. the simple way, or off for translation and the assistant

Photos, scans and voices SHALL NOT go to the operator's provider unless the household chooses it.

While a local model is not downloaded, the third SHALL stand in. A capability whose provider or
model is removed SHALL go back to its default. A household's own choice, off included, SHALL always
win.

#### Scenario: Out of the box
- **WHEN** a household that chose nothing adds a photo of a dog once the default models are here
- **THEN** the photo is tagged on the server, without any setting

#### Scenario: The operator's provider
- **WHEN** the server is started with a Claude key and a household chose nothing
- **THEN** Claude reads its documents, sorts its transactions and answers in the assistant
- **AND** its photos are analysed on the server, and descriptions stay simple

#### Scenario: Documents searched on the server
- **WHEN** a household that chose nothing has a contract about a flat's rent in French, and the default models are here
- **THEN** a search for `rent` finds it, with no service and no setting

#### Scenario: Still downloading
- **WHEN** the default model for photos is not downloaded yet
- **THEN** the settings name it as not ready, and photo search works the simple way

#### Scenario: Removing a provider
- **WHEN** an admin removes the provider the assistant uses
- **THEN** the assistant goes back to its default

#### Scenario: Deleting a model
- **WHEN** the default model photos use is deleted from the server
- **THEN** photo search goes back to simple

#### Scenario: Speaking out of the box
- **WHEN** a household that chose nothing speaks to the assistant once the default models are here
- **THEN** the server writes it down itself, even when the operator set up OpenAI

### Requirement: AI connectivity tests
Admins SHALL be able to test a provider, and what a capability uses now, with a short request (or a
run of the local model). The result SHALL report success, what answered, the latency, or the error.

#### Scenario: Capability off
- **WHEN** an admin tests a capability that is off
- **THEN** the result is not ok and names "Off"

#### Scenario: Provider unreachable
- **WHEN** an admin tests a provider nobody answers at
- **THEN** the result is not ok and carries the provider error

### Requirement: Photo analysis in Settings
Household settings → AI SHALL show the owner and admins how far photo analysis has come (photos
analysed of the total, faces and people found). An admin SHALL be able to queue the photos not yet
analysed, and the owner SHALL be able to delete all face data after confirming. Provider calls for
photos SHALL be recorded as AI usage of kind `photos`.

#### Scenario: Member sees progress
- **WHEN** an admin who is not the owner opens Household settings → AI
- **THEN** they see the progress and counts but no button to delete face data; a plain member has
  no AI section in Household settings

### Requirement: Choices by kind
Household settings → AI SHALL show the capabilities in three categories (Photos, Documents,
Assistant) and, for each, where it is done: without AI, on this server (its models, or a provider on
the household's network), online, or off. Choosing a place SHALL use its recommended model or service.
When a place has several, the household SHALL be able to pick among them, the recommended one named as
such; every local model of the catalog that suits the capability SHALL be there, with its download
size when it is not on the server and its progress while it downloads. An installation admin who picks
one that is missing SHALL start its download. A place where nothing is set up SHALL offer to add a
provider. Each capability SHALL name the online service Homy recommends for it, and when it is done
online SHALL say what is sent and to whom.

#### Scenario: Nothing set up
- **WHEN** the owner chooses online for photo descriptions with no provider
- **THEN** they are asked to add one, and descriptions stay as they were until they do

#### Scenario: Picking a missing model
- **WHEN** an installation admin picks a model that is not on the server
- **THEN** it downloads, and the capability uses it once it is there

### Requirement: What a new provider is used for
After a provider is added in Household settings → AI, Homy SHALL list the capabilities it can serve
with what each uses now and, for an online one, what would be sent. The ones it is recommended for
SHALL be ticked; for a provider at home, those SHALL be reading documents, sorting,
translation and the assistant. Nothing SHALL change until the admin confirms.

#### Scenario: Not now
- **WHEN** the owner adds Claude and answers "Not now"
- **THEN** Claude is listed as a provider and no capability uses it

#### Scenario: Confirming
- **WHEN** the owner adds Claude and confirms the ticked ones
- **THEN** those use Claude with the model recommended for each, and photos stay on the server

### Requirement: What each AI capability accepts
Each AI capability SHALL accept only the sources it can use. Faces SHALL accept only simple,
local models or off; duplicates and blurry photos only simple or local models. Search, reading,
sorting, voice, and duplicates and blurry photos SHALL NOT accept off, since their way without AI is
always there; translation and the assistant SHALL accept off but not simple. The operator's provider SHALL be
accepted only when it is set up and can do it. A local model SHALL serve a capability only when it
is able to; for `document_text`, that is an OCR model, for `embeddings` a text model, and for `voice`
a speech model. Voice SHALL accept only OpenAI and compatible servers as providers, and use their
speech model unless another is chosen.

#### Scenario: Faces stay on the server
- **WHEN** an admin sets faces to a provider
- **THEN** the request is rejected with 400

#### Scenario: Embeddings need an embedding model
- **WHEN** an admin sets document search to Claude, or to a compatible server without an embedding model
- **THEN** the request is rejected with 400

#### Scenario: Faces without AI
- **WHEN** an admin sets faces to simple
- **THEN** no photo is analysed for faces, and members can still say who is in one

#### Scenario: Photos to sort out stay on the server
- **WHEN** an admin sets duplicates and blurry photos to a provider
- **THEN** the request is rejected with 400

#### Scenario: No operator's provider
- **WHEN** the server has no provider set up and an admin sets the assistant to it
- **THEN** the request is rejected with 400

#### Scenario: Voice needs a service that listens
- **WHEN** an admin sets voice to Claude or Ollama
- **THEN** the request is rejected with 400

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

### Requirement: Translation setting
Translation (`translation`) SHALL be an AI capability of the documents category. It SHALL accept a
language model on this server, the operator's provider, one of the household's providers, or off, and
SHALL NOT accept simple, since there is no translation without AI. Until the household chooses, it SHALL
use the operator's provider when it is set up, else the server's default language model when there is
one, else be off. Homy SHALL recommend Claude for it online. Translating a document SHALL count as one
use of AI of the member who asked, whatever its length.

#### Scenario: No way without AI
- **WHEN** an admin sets translation to simple
- **THEN** the request is rejected with 400

#### Scenario: On the server
- **WHEN** an admin sets translation to a language model on the server and a member translates a document
- **THEN** the document's text is sent to no provider

#### Scenario: Not set up
- **WHEN** the server has no provider and no language model, and the household chose nothing
- **THEN** translation is off, and the settings say so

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

### Requirement: A new default face model
When the default face model changes, households with face data SHALL keep the model they have until
they choose another. A server whose admin deleted the default face model SHALL NOT download the new one until
the admin asks for it.

#### Scenario: A household with faces
- **WHEN** a household that chose nothing has faces found by the former default and the server is updated
- **THEN** its people keep their names, and members who keep out stay out

#### Scenario: A household without faces
- **WHEN** a household that chose nothing adds its first photos after the update
- **THEN** faces are found with the new default
