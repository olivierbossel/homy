import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import {
  bracketMatching,
  HighlightStyle,
  indentOnInput,
  syntaxHighlighting,
} from "@codemirror/language";
import {
  highlightSelectionMatches,
  openSearchPanel,
  search,
  searchKeymap,
} from "@codemirror/search";
import { Compartment, EditorState } from "@codemirror/state";
import {
  drawSelection,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import { type CodeLanguage, codeLanguage } from "@homy/core";
import { tags as t } from "@lezer/highlight";
import { type Ref, useEffect, useImperativeHandle, useRef } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";
import { languageOf } from "./languages";

/** What the toolbar asks of the text. */
export interface CodeHandle {
  /** Put `before` and `after` around the selection, or take them away. */
  wrap: (before: string, after: string, placeholder: string) => void;
  /** Start the selected lines with `mark`, or take it away. */
  prefix: (mark: string) => void;
  search: () => void;
  focus: () => void;
}

// Colors come from the theme (index.css), so they follow light and dark.
const colors = HighlightStyle.define([
  { tag: t.heading, fontWeight: "600" },
  { tag: t.strong, fontWeight: "600" },
  { tag: t.emphasis, fontStyle: "italic" },
  { tag: t.strikethrough, textDecoration: "line-through" },
  { tag: [t.link, t.url], color: "var(--code-name)" },
  { tag: [t.keyword, t.operatorKeyword, t.modifier], color: "var(--code-keyword)" },
  { tag: [t.string, t.special(t.string), t.regexp, t.inserted], color: "var(--code-string)" },
  { tag: [t.number, t.bool, t.null, t.atom], color: "var(--code-number)" },
  { tag: [t.comment, t.meta, t.processingInstruction], color: "var(--muted-foreground)" },
  {
    tag: [t.function(t.variableName), t.typeName, t.className, t.tagName, t.definition(t.name)],
    color: "var(--code-name)",
  },
  { tag: [t.attributeName, t.propertyName], color: "var(--code-property)" },
  { tag: t.invalid, color: "var(--destructive)" },
]);

const look = (prose: boolean) =>
  EditorView.theme({
    "&": { height: "100%", backgroundColor: "transparent", color: "var(--foreground)" },
    // Like every control: the focus shows when the keyboard brought it, not after a click.
    "&.cm-focused": { outline: "none" },
    "[data-tabbed] &.cm-focused": { outline: "2px solid var(--focus)", outlineOffset: "-2px" },
    ".cm-scroller": {
      fontFamily: prose ? "var(--font-sans)" : "ui-monospace, SFMono-Regular, Menlo, monospace",
      fontSize: prose ? "1rem" : "0.875rem",
      lineHeight: "1.6",
    },
    ".cm-content": { padding: "1rem 0", cursor: "text", caretColor: "var(--foreground)" },
    ".cm-line": { padding: "0 1.25rem" },
    ".cm-cursor": { borderLeftColor: "var(--foreground)" },
    ".cm-gutters": {
      backgroundColor: "transparent",
      color: "var(--muted-foreground)",
      border: "none",
      paddingLeft: "0.5rem",
    },
    ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--secondary)" },
    "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground":
      { backgroundColor: "color-mix(in oklch, var(--ring) 30%, transparent)" },
    ".cm-selectionMatch, .cm-searchMatch": {
      backgroundColor: "color-mix(in oklch, var(--warning) 30%, transparent)",
    },
    ".cm-panels": {
      backgroundColor: "var(--popover)",
      color: "var(--popover-foreground)",
      borderColor: "var(--border)",
    },
    ".cm-panels-top": { borderBottom: "1px solid var(--border)" },
    ".cm-panel.cm-search": {
      display: "flex",
      flexWrap: "wrap",
      alignItems: "center",
      gap: "0.5rem",
      padding: "0.5rem 3.5rem 0.5rem 0.75rem",
      fontFamily: "var(--font-sans)",
    },
    ".cm-panel.cm-search br": { flexBasis: "100%", height: 0, content: "''" },
    ".cm-panel.cm-search label": {
      display: "inline-flex",
      alignItems: "center",
      gap: "0.5rem",
      minHeight: "var(--control)",
      fontSize: "0.875rem",
    },
    ".cm-panel.cm-search input.cm-textfield": {
      height: "var(--control)",
      margin: 0,
      padding: "0 0.875rem",
      borderRadius: "0.625rem",
      border: "1px solid var(--input)",
      backgroundColor: "transparent",
      fontSize: "0.875rem",
    },
    ".cm-panel.cm-search .cm-button": {
      height: "var(--control)",
      margin: 0,
      padding: "0 0.875rem",
      borderRadius: "999px",
      border: "none",
      background: "var(--secondary)",
      color: "var(--secondary-foreground)",
      fontSize: "0.875rem",
    },
    ".cm-panel.cm-search [name=close]": {
      top: "0.5rem",
      right: "0.5rem",
      width: "var(--control)",
      height: "var(--control)",
      fontSize: "1.25rem",
    },
  });

/** A text in an editor: colors, line numbers, undo, find and replace. */
export function CodeEditor({
  name,
  label,
  value,
  onChange,
  readOnly,
  ref,
  className,
}: {
  /** The file name, which says the language. */
  name: string;
  /** What screen readers call it. */
  label: string;
  /** The text to start with; later changes come from the editor. */
  value: string;
  onChange: (text: string) => void;
  readOnly?: boolean;
  ref?: Ref<CodeHandle>;
  className?: string;
}) {
  const { t: tr } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const changed = useRef(onChange);
  changed.current = onChange;
  const language: CodeLanguage | null = codeLanguage(name);

  // biome-ignore lint/correctness/useExhaustiveDependencies: the editor holds the text once made
  useEffect(() => {
    if (!box.current) return;
    const prose = language === "markdown" || language === null;
    const colorsOf = new Compartment();
    const v = new EditorView({
      parent: box.current,
      state: EditorState.create({
        doc: value,
        extensions: [
          !prose && lineNumbers(),
          !prose && highlightActiveLineGutter(),
          !prose && highlightActiveLine(),
          prose && EditorView.lineWrapping,
          history(),
          drawSelection(),
          indentOnInput(),
          bracketMatching(),
          highlightSelectionMatches(),
          search({ top: true }),
          syntaxHighlighting(colors),
          look(prose),
          colorsOf.of([]),
          EditorState.readOnly.of(!!readOnly),
          // Tab goes to the next control, as everywhere; ⌘[ and ⌘] indent.
          keymap.of([...searchKeymap, ...historyKeymap, ...defaultKeymap]),
          EditorView.contentAttributes.of({
            "aria-label": label,
            // Said out loud: the dialog looks for it to keep Tab inside the window.
            tabindex: "0",
            spellcheck: prose ? "true" : "false",
            autocapitalize: prose ? "sentences" : "off",
          }),
          EditorState.phrases.of({
            Find: tr("editor.findWord"),
            Replace: tr("editor.replace"),
            next: tr("editor.next"),
            previous: tr("editor.previous"),
            all: tr("editor.all"),
            "match case": tr("editor.matchCase"),
            "by word": tr("editor.byWord"),
            regexp: tr("editor.regexp"),
            replace: tr("editor.replaceOne"),
            "replace all": tr("editor.replaceAll"),
            close: tr("editor.closeSearch"),
          }),
          EditorView.updateListener.of((u) => {
            if (u.docChanged) changed.current(u.state.doc.toString());
          }),
        ].filter((e) => e !== false),
      }),
    });
    view.current = v;
    let live = true;
    if (language)
      void languageOf(language).then((ext) => {
        if (live) v.dispatch({ effects: colorsOf.reconfigure(ext) });
      });
    v.focus();
    return () => {
      live = false;
      v.destroy();
      view.current = null;
    };
  }, []);

  useImperativeHandle(ref, () => ({
    wrap: (before, after, placeholder) => {
      const v = view.current;
      if (!v) return;
      const { from, to } = v.state.selection.main;
      const around = v.state.sliceDoc(from - before.length, from) === before;
      const wrapped = around && v.state.sliceDoc(to, to + after.length) === after;
      if (wrapped)
        v.dispatch({
          changes: [
            { from: from - before.length, to: from },
            { from: to, to: to + after.length },
          ],
        });
      else {
        const text = v.state.sliceDoc(from, to) || placeholder;
        v.dispatch({
          changes: { from, to, insert: before + text + after },
          selection: { anchor: from + before.length, head: from + before.length + text.length },
        });
      }
      v.focus();
    },
    prefix: (mark) => {
      const v = view.current;
      if (!v) return;
      const { from, to } = v.state.selection.main;
      const lines = [];
      for (let at = from; ; ) {
        const line = v.state.doc.lineAt(at);
        lines.push(line);
        if (line.to >= to) break;
        at = line.to + 1;
      }
      const marked = lines.every((l) => l.text.startsWith(mark));
      v.dispatch({
        changes: lines.map((l) =>
          marked ? { from: l.from, to: l.from + mark.length } : { from: l.from, insert: mark },
        ),
      });
      v.focus();
    },
    search: () => {
      if (view.current) openSearchPanel(view.current);
    },
    focus: () => view.current?.focus(),
  }));

  // Whether Tab brought the focus here.
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    let tab = false;
    const key = (e: KeyboardEvent) => {
      tab = e.key === "Tab";
    };
    const pointer = () => {
      tab = false;
      delete el.dataset.tabbed;
    };
    const focus = () => {
      if (tab) el.dataset.tabbed = "";
      else delete el.dataset.tabbed;
    };
    window.addEventListener("keydown", key, true);
    window.addEventListener("pointerdown", pointer, true);
    el.addEventListener("focusin", focus);
    return () => {
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("pointerdown", pointer, true);
      el.removeEventListener("focusin", focus);
    };
  }, []);

  return <div ref={box} data-slot="code-editor" className={cn("min-h-0 min-w-0", className)} />;
}
