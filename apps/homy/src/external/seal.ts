/** Only files of apps, and what Homy itself previews, may load in a frame of this page. */
const MARK = "data-homy-frames";

/**
 * Keeps the frames of this page on the server's files of external apps: without it, an app could
 * leave for an outside address that carries what it knows. The rule can't be loosened, so a page
 * that was sealed for another server starts again. Returns whether the frame may be shown.
 */
export function sealFrames(server: string): boolean {
  const old = document.head.querySelector<HTMLMetaElement>(`meta[${MARK}]`);
  if (old?.getAttribute(MARK) === server) return true;
  if (old) {
    window.location.reload();
    return false;
  }
  const meta = document.createElement("meta");
  meta.httpEquiv = "Content-Security-Policy";
  meta.content = `frame-src ${server}/ext-frame/ blob:`;
  meta.setAttribute(MARK, server);
  document.head.append(meta);
  return true;
}
