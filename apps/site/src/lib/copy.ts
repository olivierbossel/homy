/** The Copy buttons beside blocks of code. Imported once by whatever shows one. */
const status = document.createElement("p");
status.setAttribute("role", "status");
status.className = "sr-only";
document.body.append(status);

document.addEventListener("click", async (e) => {
  const button = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-copy]");
  if (!button) return;
  const code = button.parentElement?.querySelector("pre")?.textContent ?? "";
  const copied = await navigator.clipboard.writeText(code).then(
    () => true,
    () => false,
  );
  status.textContent = copied ? "Copied." : "The browser refused to copy. Select the text instead.";
  if (!copied) return;
  const show = (done: boolean) => {
    button.querySelector<HTMLElement>("[data-idle]")!.hidden = done;
    button.querySelector<HTMLElement>("[data-done]")!.hidden = !done;
  };
  show(true);
  setTimeout(() => {
    show(false);
    status.textContent = "";
  }, 2000);
});
if (navigator.clipboard)
  for (const b of document.querySelectorAll<HTMLElement>("[data-copy]")) b.hidden = false;

export {};
