# Design

## QR-bill
- The payload is the text of the QR code: elements separated by lines, in the order defined by
  SIX IG QR-bill v2. We read these fields:
  - IBAN (index 3)
  - creditor name (5)
  - amount (18)
  - currency (19)
  - reference type and reference (27, 28)
  - the unstructured message (29)
- The first three elements must be `SPC` and `0200`.
- The amount is parsed as a decimal string and converted to minor units.
- `qr::decode_image(bytes)` loads the image (JPEG, PNG or WebP) and converts it to grayscale.
  It is downscaled to at most 2000 px on its longest side, then `rqrr` reads it. The first grid
  whose payload parses as a QR-bill is used.

## Inbox integration
`process` decodes the QR code first when the item is an image.
- When a bill is found, the item records `money` from the QR-bill and the extraction's kind
  becomes `invoice`.
  - With AI on, the AI still supplies the title, summary and due date (the QR-bill has no due
    date).
  - With AI off, the extraction is built from the QR-bill alone.
- The item is then filed as an invoice automatically.

Filing with the `invoice` target:
1. Create the document (kind `invoice`).
2. Create the invoice, linked to the document.
3. Set `filed_as` to `invoice` and `filed_id` to the invoice id.

## Summary
`GET /invoices/summary` returns:
- `open_total`: per currency, the sum of open amounts
- `overdue`: the number of open invoices with `due_date` before today
- `due_soon`: the number due within 7 days
- `next`: up to 5 open invoices, ordered by due date, earliest first, with undated ones last
