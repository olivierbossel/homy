import type { EditableFile } from "@homy/core";
import { create } from "zustand";

interface State {
  /** The file open in the editor. */
  file: EditableFile | null;
  /** The file whose versions are listed. */
  versions: EditableFile | null;
  /** Goes up when an earlier version came back: an open editor reads the file again. */
  restored: number;
}

export const useEditor = create<State>(() => ({ file: null, versions: null, restored: 0 }));

/** Open a file in the editor, over whatever is on screen. */
export const openEditor = (file: EditableFile) => useEditor.setState({ file });

/** List the versions of a file. */
export const showVersions = (file: EditableFile) => useEditor.setState({ versions: file });
