// A fake IMAP server (plain TCP), for e2e tests and the development data (`dev/`).
// Any user logs in with `password`, unless `refuse(user)`; `deliver(user, raw, date)` puts a message in their INBOX.
import { createServer } from "node:net";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const imapDate = (d) => {
  const [dd, mon, yyyy] = d.split("-");
  return new Date(Date.UTC(Number(yyyy), MONTHS.indexOf(mon), Number(dd)));
};

/**
 * Starts the fake on 127.0.0.1:`port`. Returns `{ mailboxes, deliver }`: `mailboxes` maps a
 * login to its messages `[{uid, raw, date}]`, UIDs counting from 1 in delivery order.
 */
export function startImap({ port, password = "app-pass", refuse = () => false }) {
  const mailboxes = new Map();
  const deliver = (user, raw, date) => {
    const box = mailboxes.get(user) ?? [];
    box.push({
      uid: box.length + 1,
      raw: Buffer.isBuffer(raw) ? raw : Buffer.from(raw, "utf8"),
      date: date ?? new Date().toISOString(),
    });
    mailboxes.set(user, box);
    return box.length;
  };
  createServer((sock) => {
    let user = null;
    let buf = "";
    sock.write("* OK [CAPABILITY IMAP4rev1] fake ready\r\n");
    sock.on("error", () => {});
    sock.on("data", (chunk) => {
      buf += chunk.toString("utf8");
      let i = buf.indexOf("\r\n");
      while (i >= 0) {
        const line = buf.slice(0, i);
        buf = buf.slice(i + 2);
        i = buf.indexOf("\r\n");
        const [tag, cmd = "", ...rest] = line.split(" ");
        const args = rest.join(" ");
        const ok = (pre = "") => sock.write(`${pre}${tag} OK done\r\n`);
        const box = () => mailboxes.get(user) ?? [];
        switch (cmd.toUpperCase()) {
          case "CAPABILITY":
            ok("* CAPABILITY IMAP4rev1\r\n");
            break;
          case "LOGIN": {
            const [u, p] = args.split(" ").map((s) => s.replace(/^"|"$/g, ""));
            if (p === password && !refuse(u)) {
              user = u;
              ok();
            } else sock.write(`${tag} NO [AUTHENTICATIONFAILED] Invalid credentials\r\n`);
            break;
          }
          case "SELECT": {
            const b = box();
            ok(
              `* ${b.length} EXISTS\r\n* 0 RECENT\r\n* OK [UIDVALIDITY 1] ok\r\n* OK [UIDNEXT ${b.length + 1}] ok\r\n`,
            );
            break;
          }
          case "LIST":
            ok(
              [
                '(\\HasNoChildren) "/" "INBOX"',
                '(\\HasNoChildren \\Sent) "/" "Sent"',
                '(\\Noselect \\HasChildren) "/" "Maison"',
                // Reçus, in IMAP's modified UTF-7.
                '(\\HasNoChildren) "/" "Maison/Re&AOc-us"',
              ]
                .map((l) => `* LIST ${l}\r\n`)
                .join(""),
            );
            break;
          case "UID": {
            const [sub, ...q] = rest;
            const b = box();
            if (sub.toUpperCase() === "SEARCH") {
              let uids;
              if (q[0] === "UID") {
                const from = Number(q[1].split(":")[0]);
                uids = b.filter((m) => m.uid >= from).map((m) => m.uid);
                if (!uids.length && b.length) uids = [b.at(-1).uid];
              } else if (q[0] === "SINCE") {
                const since = imapDate(q[1]);
                uids = b.filter((m) => new Date(m.date) >= since).map((m) => m.uid);
              } else uids = b.map((m) => m.uid);
              ok(`* SEARCH${uids.map((u) => ` ${u}`).join("")}\r\n`);
            } else if (sub.toUpperCase() === "FETCH") {
              const uid = Number(q[0]);
              const idx = b.findIndex((m) => m.uid === uid);
              if (idx >= 0) {
                const m = b[idx];
                sock.write(`* ${idx + 1} FETCH (UID ${uid} BODY[] {${m.raw.length}}\r\n`);
                sock.write(m.raw);
                sock.write(")\r\n");
              }
              ok();
            } else sock.write(`${tag} BAD unknown\r\n`);
            break;
          }
          case "LOGOUT":
            sock.end(`* BYE\r\n${tag} OK done\r\n`);
            break;
          case "NOOP":
            ok();
            break;
          default:
            sock.write(`${tag} BAD unknown\r\n`);
        }
      }
    });
  }).listen(port, "127.0.0.1");
  return { mailboxes, deliver };
}
