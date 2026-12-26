## ADDED Requirements

### Requirement: Running language models
Homy SHALL run language models on macOS (arm64) and Linux (x86-64 with glibc 2.34 or newer, arm64 with
2.38 or newer) without the operator installing anything, and in the Docker image. On Linux it SHALL use
a graphics card it is allowed to open. Where they can't run, the settings SHALL say why.
`HOMY_LLAMA_SERVER` SHALL replace the program Homy downloads.

#### Scenario: An older system
- **WHEN** Homy runs on arm64 Linux with glibc 2.36
- **THEN** everything else works, and the settings say language models need a newer system

#### Scenario: The operator's own build
- **WHEN** the server starts with `HOMY_LLAMA_SERVER` set to a `llama-server` built for CUDA
- **THEN** language models run with it, and no other is downloaded
