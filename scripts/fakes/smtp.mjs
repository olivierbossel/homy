// A fake SMTP server (plain TCP), for e2e tests and the development data (`dev/`): it accepts
// any login and keeps every message in `outbox` instead of sending it.
import { createServer } from "node:net";

/**
 * Starts the fake on 127.0.0.1:`port`. `outbox` (`[{to: [addr], data, at}]`) is filled as mail
 * arrives; `onMessage` is called after each one (the dev fakes save it). Mail to an address
 * `refuse` answers true for is turned away.
 */
export function startSmtp({ port, outbox = [], onMessage = () => {}, refuse = () => false }) {
  createServer((sock) => {
    sock.setEncoding("utf8");
    sock.write("220 fake ESMTP\r\n");
    let buf = "";
    let to = [];
    let data = null; // the message while in DATA
    sock.on("data", (chunk) => {
      buf += chunk;
      let i = buf.indexOf("\r\n");
      while (i >= 0) {
        const line = buf.slice(0, i);
        buf = buf.slice(i + 2);
        if (data !== null) {
          if (line === ".") {
            outbox.push({ to, data, at: new Date().toISOString() });
            onMessage();
            to = [];
            data = null;
            sock.write("250 queued\r\n");
          } else data += `${line.startsWith("..") ? line.slice(1) : line}\r\n`;
        } else {
          const cmd = line.toUpperCase();
          if (cmd.startsWith("EHLO"))
            sock.write("250-fake\r\n250-AUTH PLAIN LOGIN XOAUTH2\r\n250 8BITMIME\r\n");
          // Connected accounts log in to send: any credentials do.
          else if (cmd.startsWith("AUTH ")) sock.write("235 accepted\r\n");
          else if (cmd.startsWith("RCPT TO:")) {
            const address = line.slice(8).trim().replace(/^<|>$/g, "");
            if (refuse(address)) sock.write("550 mailbox unavailable (simulated)\r\n");
            else {
              to.push(address);
              sock.write("250 OK\r\n");
            }
          } else if (cmd.startsWith("DATA")) {
            data = "";
            sock.write("354 go on\r\n");
          } else if (cmd.startsWith("QUIT")) {
            sock.end("221 bye\r\n");
          } else sock.write("250 OK\r\n");
        }
        i = buf.indexOf("\r\n");
      }
    });
    sock.on("error", () => {});
  }).listen(port, "127.0.0.1");
  return { outbox };
}
