# cv-generator

Generate a clean, ATS-friendly PDF CV from a plain-text YAML file.

- **Input:** [JSON Resume](https://jsonresume.org/schema) format, written as YAML.
- **Rendering:** [Typst](https://typst.app), so no LaTeX and no headless browser.
- **Output:** a minimal single-column PDF with real, selectable text.

> Work in progress: the template comes first, then a CLI, then a web UI.

## Layout

```
schema/      JSON Resume schema (editor validation + autocomplete)
```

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
