## Decisions
- **PDFs are written on the member's device**, and saved like any other content (`PUT …/content`, with its
  base and versions). The server needs no PDF writer, and never sees half-made edits.
- **`@cantoo/pdf-lib`**, the maintained fork of `pdf-lib`, which hasn't had a release since 2021.
- **The file is changed, not made again from its pages**: forms, links and metadata stay. pdf-lib writes every
  object it knows, also those that nothing leads to: `write.ts` empties deleted pages, takes out their fields,
  prunes pictures of sets shared between pages, then removes every object that can't be reached. Chapters
  and text for screen readers repeat what pages say, so they go too when they lead to a deleted page.
- **Marks are in the page's own points**, with how the page was turned when they were put there. Turning or
  moving a page later doesn't move them on it.
- **Text uses the standard fonts** of PDFs. Letters they lack (other alphabets, emoji) are written as a
  sharp picture.
- **The fields are the browser's own controls**, over the page. An added PDF has its filled fields made part of
  its pages, since two forms can't share names.
- **Signatures are strokes**, sealed with the server's key like credentials, and left out of `.homy` archives,
  which other servers couldn't read. They aren't certified electronic signatures, and the app says so.
- **Protected PDFs** aren't changed, even when only their owner's password is set: the author asked for that.

## Not included
Changing the text already in a PDF, comments, certified signatures, asking someone else to sign.
