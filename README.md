# cv-generator

Generate a clean, ATS-friendly PDF CV from a plain-text YAML file.

- **Input:** [JSON Resume](https://jsonresume.org/schema) format, written as YAML.
- **Rendering:** [Typst](https://typst.app), so no LaTeX and no headless browser.
- **Output:** a minimal single-column PDF with real, selectable text.

> Work in progress: the template comes first, then a CLI, then a web UI.

## Layout

```
template/    Typst template (resume.typ) and entry point (main.typ)
examples/    example resume.yaml (fictional data)
schema/      JSON Resume schema (editor validation + autocomplete)
```

## Usage

Write your CV as `resume.yaml` in the repo root (gitignored), then:

```sh
# one-off build
typst compile --root . --input data=/resume.yaml template/main.typ resume.pdf

# rebuild on every save
typst watch --root . --input data=/resume.yaml template/main.typ resume.pdf
```

- Omit `--input data=...` to render `examples/resume.yaml`.
- Add `--input paper=us-letter` for US Letter (default: A4).

## Development

### With mise (recommended)

```sh
mise install
```

### Without mise

- [Rust](https://rustup.rs) via rustup (`rust-toolchain.toml` selects the toolchain automatically)
- [Typst](https://github.com/typst/typst#installation) 0.15.1

### VS Code

Open the folder and install the recommended extensions when prompted.
Files named `resume.yaml` or `*.resume.yaml` are validated against the schema as you type.
