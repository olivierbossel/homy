// MIME messages for the fake IMAP mailboxes.
import { createHash } from "node:crypto";

export interface Attachment {
  name: string;
  type: string;
  bytes: Buffer;
}

export interface Mail {
  from: string;
  to: string;
  subject: string;
  date: Date;
  text: string;
  html?: string;
  attachments?: Attachment[];
}

const word = (s: string) =>
  // biome-ignore lint/suspicious/noControlCharactersInRegex: ASCII check
  /^[\x00-\x7f]*$/.test(s) ? s : `=?utf-8?B?${Buffer.from(s).toString("base64")}?=`;

/** `Name <addr>` with the name encoded when it isn't ASCII. */
const address = (s: string) => {
  const m = s.match(/^(.*?)\s*<(.+)>$/);
  return m ? `${word(m[1] ?? "")} <${m[2]}>` : s;
};

const b64 = (b: Buffer) => b.toString("base64").replace(/.{76}/g, "$&\r\n");

/** A raw RFC 5322 message. The Message-ID comes from its content, so it is the same each run. */
export function mime(m: Mail): string {
  const id = createHash("sha1")
    .update(`${m.from}|${m.subject}|${m.date.toISOString()}`)
    .digest("hex");
  const head = [
    `From: ${address(m.from)}`,
    `To: ${address(m.to)}`,
    `Subject: ${word(m.subject)}`,
    `Message-ID: <${id.slice(0, 24)}@dev.homy>`,
    `Date: ${m.date.toUTCString().replace("GMT", "+0000")}`,
    "MIME-Version: 1.0",
  ];
  const textPart = [
    "Content-Type: text/plain; charset=utf-8",
    "Content-Transfer-Encoding: base64",
    "",
    b64(Buffer.from(m.text)),
  ];
  const body = m.html
    ? [
        'Content-Type: multipart/alternative; boundary="alt"',
        "",
        "--alt",
        ...textPart,
        "--alt",
        "Content-Type: text/html; charset=utf-8",
        "Content-Transfer-Encoding: base64",
        "",
        b64(Buffer.from(m.html)),
        "--alt--",
      ]
    : textPart;
  if (!m.attachments?.length) return [...head, ...body, ""].join("\r\n");
  return [
    ...head,
    'Content-Type: multipart/mixed; boundary="mix"',
    "",
    "--mix",
    ...body,
    ...m.attachments.flatMap((a) => [
      "--mix",
      `Content-Type: ${a.type}; name="${a.name}"`,
      `Content-Disposition: attachment; filename="${a.name}"`,
      "Content-Transfer-Encoding: base64",
      "",
      b64(a.bytes),
    ]),
    "--mix--",
    "",
  ].join("\r\n");
}
