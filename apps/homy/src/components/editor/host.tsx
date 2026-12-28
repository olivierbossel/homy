import { editorOf } from "@homy/core";
import { lazy, Suspense } from "react";
import { useEditor } from "./store";

// The editors are heavy, and most visits never open one.
const FileEditor = lazy(() => import("./file-editor").then((m) => ({ default: m.FileEditor })));
const PictureEditor = lazy(() =>
  import("./picture-editor").then((m) => ({ default: m.PictureEditor })),
);
const PdfEditor = lazy(() => import("./pdf-editor").then((m) => ({ default: m.PdfEditor })));
const Versions = lazy(() => import("./versions").then((m) => ({ default: m.Versions })));

/** The editor and the list of versions, opened from anywhere with `openEditor` and `showVersions`. */
export function EditorHost() {
  const file = useEditor((s) => s.file);
  const kind = file && editorOf(file);
  const Editor = kind === "picture" ? PictureEditor : kind === "pdf" ? PdfEditor : FileEditor;
  const versions = useEditor((s) => s.versions);
  // Apart: while one loads, the other must stay as it is, with its focus and what it hides.
  return (
    <>
      <Suspense>
        {file && (
          <Editor
            key={file.id ?? "new"}
            initial={file}
            onClose={() => useEditor.setState({ file: null })}
          />
        )}
      </Suspense>
      <Suspense>
        {versions && (
          <Versions file={versions} onClose={() => useEditor.setState({ versions: null })} />
        )}
      </Suspense>
    </>
  );
}
