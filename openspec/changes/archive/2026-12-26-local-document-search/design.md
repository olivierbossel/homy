## The model
Multilingual E5 small, int8, on the ONNX runtime Homy already has. The original is MIT; the ONNX
conversion carries the same tokenizer file. About 4 ms a passage on a laptop's CPU. E5 wants to know
a search from a passage, so the catalog holds a prefix for each.

Texts run one at a time: a quantized model gives a text a slightly different vector depending on what
else is in the batch.

## A cutoff that works
E5 puts every text in a narrow cone. Measured on 15 household papers with 32 searches about them and
25 about something else, the right document scored from 0.78 and an unrelated search up to 0.83: no
threshold separates them. Subtracting the mean vector of neutral texts (letters and searches about
nothing in particular) and measuring what remains does much better. A document is found from 0.12, and
within 0.08 of the best one: 26 of the 32 searches find their document, with one unrelated document
beside it on average, and 15 of the 25 unrelated searches find nothing. A lower floor finds one or two
more and answers most unrelated searches with something. What the cutoff leaves out can still be
found by its words, which are searched as well.

The neutral texts are part of the vector space, so the stored name of the vectors carries a version
(`local:<model>:1`) to raise when they change.

Providers' models keep no cutoff: each has its own scale, unknown to Homy.

## Embedding again
Passages remember the model that made their vector. A job per household takes the passages whose model
isn't the one in use, newest documents first, and queues itself until none is left. It is queued when
the choice or a provider changes, when a model arrives and at start. It reads the setting on each run,
so a change midway only costs the passages already done.

## Rules, not guesses about guesses
The rules only take what stands next to a label they know, and check what can be checked (IBAN, QR
reference). When they can't tell the kind, they say nothing. A reading by rules has `guessed` and a
confidence of 0.5: under every threshold that files or creates something. It also names no folder,
tag or merchant. A document whose kind was guessed waits to be filed; one whose kind a member chose is
filed as before. A QR-bill is exact and complete, so rules add nothing to it.
