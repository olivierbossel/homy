/** True on Apple platforms, where shortcuts use ⌘ instead of Ctrl. */
export const MAC = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);

/** The modifier key as shown to the member: ⌘ on Apple platforms, Ctrl elsewhere. */
export const MOD = MAC ? "⌘" : "Ctrl";
