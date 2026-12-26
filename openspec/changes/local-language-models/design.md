## Context
Homy already downloads small ONNX models and runs them in its own process. Language models are 20 to 200
times larger, need a specialised engine, and which one suits depends on the server.

## Decisions

### llama.cpp's `llama-server`, managed by Homy
| | Download (Linux x64) | Small models, processor only | JSON schema, tools, pictures |
|---|---|---|---|
| **llama.cpp** | 25 MB (29 MB with Vulkan, 18 MB on a Mac) | yes | yes |
| Ollama | 1.64 GB (190 MB on a Mac) | yes | yes |
| Strata 0.2.44 | engine fetched separately | not documented | JSON schema not documented |
| MLX runners | Apple only | – | varies |

Ollama would add a second store of models and a second registry to what Homy has, pinned and
checksummed. Strata is made for very large mixture-of-experts models across a graphics card and a lot of
memory. Both still work as providers.

### One process, one model
`llm.rs` starts `llama-server` on `127.0.0.1`, on a random port with a random key, at the first request
and stops it after five idle minutes: that is the only way all its memory comes back. Requests take
turns (a person first, then a member's work, then the background), and another model loads only when
the running requests are done. A pid file finds the process a killed server left behind.

### What the model is told
- llama.cpp holds an answer to a JSON schema without showing the schema to the model. The local
  provider puts it in the instructions: Qwen3.5 2B went from 13 to 21 of 28 on reading and from 0 to 10
  of 24 on sorting.
- Small models said "I've added milk to your list" without calling a tool, and asked members for ids. For
  local models only, the assistant's instructions gain a rule: act through tools, never claim before they
  answer.
- They can't count days. Of 21 requests for "next Thursday" and the like, in French, English and German,
  Gemma 4 E4B got 12 right and Qwen3.5 4B 11 with the coming week in the message. Homy now finds the
  days named in a message and gives their dates: 21 of 21 for both, and for the 12B.
- Answers are the likeliest ones (`--temp 0`), as in the tests below. With llama.cpp's default, the same request
  sometimes got another date.

### The models
Tested on an Apple M3 Pro with 36 GB, on 14 documents in French and German (28 facts), 24 bank lines, 14
requests with Homy's own instructions and tools, and 5 photos. Q4 weights, 32,768 tokens of context.
Small samples: a difference of one or two means little.

| | Reading | Sorting | Assistant | Bill | First answer | Words (tokens/s) | Download |
|---|---|---|---|---|---|---|---|
| Qwen3.5 2B | 21/28 | 10/24 | 10/14 ¹ | 6 s | 4 s | 64 | 1.9 GB |
| Qwen3.5 4B | 24/28 | 24/24 | 14/14 | 10 s | 11 s | 31 | 3.4 GB |
| Gemma 4 E4B | 27/28 | 24/24 | 14/14 | 12–16 s | 6 s | 28 | 6.0 GB |
| Qwen3.5 9B | 26/28 | 24/24 | 10/14 ² | 16 s | 19 s | 19 | 6.6 GB |
| Gemma 4 12B | 26/28 | 24/24 | 11/14 ³ | 34 s | 26 s | 12 | 7.3 GB |
| Qwen3.6 35B A3B | 23/28 ⁴ | 24/24 | 13/14 | 8 s | 10 s | 36 | 21.8 GB |

Assistant: with the rule, a year-end rule and the coming week in the message. ¹ With none of them. ² With the
rule only; it still claimed what it hadn't done. ³ 13 without them. Two of the three are arguable: it looked at the list before adding to it, and
took "next Thursday" for the one of the week after. ⁴ Every miss is the kind of document, never an amount or
a date.

On the processor alone, Gemma 4 E4B read a bill in 13 s and gave its first answer in 28 s; Qwen3.5 4B
took 25 s and 71 s.

Four ship. Gemma 4 E4B is recommended wherever it fits: nothing larger did better, and it takes the least
memory of the best. Qwen3.5 4B is for 12 GB servers. The 12B and 35B are there for owners who want
more general knowledge, and say they did no better here. The 2B sorts badly and the 9B claims what it
didn't do: neither ships, so a server under about 10 GB has no local language model. Nothing larger
was tested, so nothing larger ships.

### Advice
Usable memory is what is left after 4 GB for the system, Postgres and Homy, and at most 70% of it. The
memory of each model is the peak measured with its context and pictures, rounded up; for the 12B and
35B, which weren't measured on the processor, it is the size of the files plus an allowance. A model is slow
when it reads more than 3 GB of weights per word on an ordinary processor. The estimate gives way to a
measure: after the download, Homy times a sample bill.

### Nothing large comes by itself
A language model downloads when someone selects one that isn't there. The owner decided this; the small
models for photos, scans and search still come by themselves.

## Risks
- Linux on x86-64 and Linux graphics cards were not tested: no such machine was at hand.
- Gemma 4 E4B sometimes answers a French or German request in English.
- The assistant's 14/14 is on single requests. Longer conversations will show more mistakes, and the guide
  says to check what it says it did.
- The Docker image grows with Mesa's Vulkan drivers.
