/**
 * Keeps `--keyboard`, the height the on-screen keyboard covers, on the page: a dialog at the bottom of
 * a phone stands above it (components/ui/dialog.tsx). The browser only shrinks the visual viewport.
 */
export function watchKeyboard() {
  const view = window.visualViewport;
  if (!view) return;
  const measure = () => {
    // Zoomed in with two fingers, the viewport is smaller without a keyboard.
    const covered = view.scale > 1.01 ? 0 : window.innerHeight - view.height - view.offsetTop;
    // A few pixels are a browser's bar, not a keyboard.
    const keyboard = covered > 80 ? Math.round(covered) : 0;
    document.documentElement.style.setProperty("--keyboard", `${keyboard}px`);
  };
  view.addEventListener("resize", measure);
  view.addEventListener("scroll", measure);
}
