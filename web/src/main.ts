import init, { exampleYaml, renderPdf, renderSvg } from "../../crates/wasm/pkg/cvgen_wasm.js";
import { EditorView, basicSetup } from "codemirror";
import { yaml } from "@codemirror/lang-yaml";
import { lintGutter, setDiagnostics, type Diagnostic as CmDiagnostic } from "@codemirror/lint";

// --- Types returned by the wasm module (see crates/wasm/src/lib.rs) ------------

type Diagnostic = {
  severity: "error" | "warning";
  message: string;
  hints: string[];
  line: number | null;
  path: string | null;
  text: string;
};
type Rendered<T> = { output: T; warnings: Diagnostic[] };
type Failure = { errors: Diagnostic[] };

const isFailure = (e: unknown): e is Failure =>
  typeof e === "object" && e !== null && Array.isArray((e as Failure).errors);

// --- DOM ------------------------------------------------------------------------

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const statusEl = $("status");
const problemsEl = $<HTMLUListElement>("problems");
const previewEl = $("preview");
const paperEl = $<HTMLSelectElement>("paper");
const downloadEl = $<HTMLButtonElement>("download");
const fileInputEl = $<HTMLInputElement>("file-input");

// --- Persistence (per-browser convenience; the YAML file is the real source) --

const storage = {
  get(key: string): string | null {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  },
  set(key: string, value: string) {
    try {
      localStorage.setItem(key, value);
    } catch {
      // Private mode or storage disabled: the editor still works.
    }
  },
};
const DRAFT_KEY = "cvgen.draft";
const PAPER_KEY = "cvgen.paper";

// --- File handling ----------------------------------------------------------------
// Chromium browsers can save back to the opened file (File System Access API);
// elsewhere we fall back to upload/download.

type FileHandle = {
  name: string;
  getFile(): Promise<File>;
  createWritable(): Promise<{ write(data: string): Promise<void>; close(): Promise<void> }>;
};
type PickerWindow = Window & {
  showOpenFilePicker?: (options?: object) => Promise<FileHandle[]>;
  showSaveFilePicker?: (options?: object) => Promise<FileHandle>;
};
const picker = window as PickerWindow;
const YAML_TYPES = [{ description: "Resume", accept: { "text/yaml": [".yaml", ".yml"] } }];

let fileHandle: FileHandle | null = null;
let fileName = "resume.yaml";
let dirty = false;

// --- Editor ---------------------------------------------------------------------

let renderTimer: number | undefined;
const editor = new EditorView({
  parent: $("editor"),
  doc: storage.get(DRAFT_KEY) ?? "",
  extensions: [
    basicSetup,
    yaml(),
    lintGutter(),
    EditorView.lineWrapping,
    EditorView.updateListener.of((update) => {
      if (!update.docChanged) return;
      dirty = true;
      storage.set(DRAFT_KEY, text());
      clearTimeout(renderTimer);
      renderTimer = window.setTimeout(render, 150);
    }),
  ],
});

const text = () => editor.state.doc.toString();

function setText(value: string) {
  editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: value } });
}

// --- Rendering ------------------------------------------------------------------

let pageUrls: string[] = [];
let wasmReady = false;

function render() {
  if (!wasmReady) return; // Rendered once at startup, after the wasm has loaded.
  let diagnostics: Diagnostic[];
  try {
    const result = renderSvg(text(), paperEl.value) as Rendered<string[]>;
    showPages(result.output);
    diagnostics = result.warnings;
    downloadEl.disabled = false;
  } catch (e) {
    if (!isFailure(e)) throw e;
    // Keep the last good preview visible while the user fixes the problem.
    diagnostics = e.errors;
    downloadEl.disabled = true;
  }
  showDiagnostics(diagnostics);
  updateStatus(diagnostics);
}

function showPages(svgs: string[]) {
  // Pages are shown as images: SVG inside <img> cannot run scripts or follow links.
  pageUrls.forEach((url) => URL.revokeObjectURL(url));
  pageUrls = svgs.map((svg) => URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" })));
  previewEl.replaceChildren(
    ...pageUrls.map((url, i) => {
      const img = document.createElement("img");
      img.src = url;
      img.alt = `Page ${i + 1}`;
      return img;
    }),
  );
}

function showDiagnostics(diagnostics: Diagnostic[]) {
  const doc = editor.state.doc;
  const inEditor: CmDiagnostic[] = diagnostics
    .filter((d) => d.line !== null && d.line >= 1 && d.line <= doc.lines)
    .map((d) => {
      const line = doc.line(d.line!);
      return { from: line.from, to: line.to, severity: d.severity, message: d.text };
    });
  editor.dispatch(setDiagnostics(editor.state, inEditor));

  problemsEl.replaceChildren(
    ...diagnostics.map((d) => {
      const li = document.createElement("li");
      const where = d.line !== null ? `line ${d.line}: ` : "";
      li.textContent = `${d.severity}: ${where}${d.text}`;
      if (d.line !== null) {
        li.style.cursor = "pointer";
        li.addEventListener("click", () => goToLine(d.line!));
      }
      return li;
    }),
  );
}

function goToLine(lineNumber: number) {
  const line = editor.state.doc.line(Math.min(lineNumber, editor.state.doc.lines));
  editor.dispatch({ selection: { anchor: line.from }, scrollIntoView: true });
  editor.focus();
}

function updateStatus(diagnostics: Diagnostic[] = []) {
  const errors = diagnostics.filter((d) => d.severity === "error").length;
  const name = `${fileName}${dirty ? " (unsaved)" : ""}`;
  statusEl.textContent = errors > 0 ? `${name} — ${errors} error(s)` : name;
}

// --- Actions --------------------------------------------------------------------

async function openFile() {
  if (picker.showOpenFilePicker) {
    try {
      const [handle] = await picker.showOpenFilePicker({ types: YAML_TYPES });
      loadFile(await handle.getFile(), handle);
    } catch {
      // User cancelled.
    }
  } else {
    fileInputEl.click();
  }
}

async function loadFile(file: File, handle: FileHandle | null = null) {
  if (dirty && !confirm("Discard unsaved changes?")) return;
  setText(await file.text());
  fileHandle = handle;
  fileName = file.name;
  dirty = false;
  render();
}

async function saveFile() {
  try {
    if (!fileHandle && picker.showSaveFilePicker) {
      fileHandle = await picker.showSaveFilePicker({ suggestedName: fileName, types: YAML_TYPES });
      fileName = fileHandle.name;
    }
    if (fileHandle) {
      const writable = await fileHandle.createWritable();
      await writable.write(text());
      await writable.close();
    } else {
      download(new Blob([text()], { type: "text/yaml" }), fileName);
    }
    dirty = false;
    updateStatus();
  } catch {
    // User cancelled the save dialog.
  }
}

function downloadPdf() {
  try {
    const result = renderPdf(text(), paperEl.value) as Rendered<Uint8Array>;
    const pdfName = fileName.replace(/\.(ya?ml|json)$/i, "") + ".pdf";
    download(new Blob([result.output as BlobPart], { type: "application/pdf" }), pdfName);
  } catch (e) {
    if (!isFailure(e)) throw e;
    showDiagnostics(e.errors);
  }
}

function download(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function loadExample() {
  if (text().trim() && !confirm("Replace the editor content with the example?")) return;
  setText(exampleYaml());
}

// --- Startup --------------------------------------------------------------------

$("open").addEventListener("click", openFile);
$("save").addEventListener("click", saveFile);
$("example").addEventListener("click", loadExample);
downloadEl.addEventListener("click", downloadPdf);
fileInputEl.addEventListener("change", () => {
  const file = fileInputEl.files?.[0];
  if (file) loadFile(file);
  fileInputEl.value = "";
});
paperEl.value = storage.get(PAPER_KEY) ?? "a4";
paperEl.addEventListener("change", () => {
  storage.set(PAPER_KEY, paperEl.value);
  render();
});
window.addEventListener("beforeunload", (event) => {
  if (dirty && fileHandle) event.preventDefault();
});

// In production the wasm is served from R2 (see README); in dev, from the local build.
const wasmUrl = import.meta.env.VITE_WASM_URL as string | undefined;
await init(wasmUrl ? { module_or_path: wasmUrl } : undefined);
wasmReady = true;

if (!text().trim()) {
  setText(exampleYaml());
}
dirty = false;
render();
