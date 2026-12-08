# cv-generator

Generate a clean, ATS-friendly PDF CV from a plain-text YAML file.

- **Input:** [JSON Resume](https://jsonresume.org/schema) format, written as YAML.
- **Rendering:** [Typst](https://typst.app), so no LaTeX and no headless browser.
- **Output:** a minimal single-column PDF with real, selectable text.

> Work in progress: the template comes first, then a CLI, then a web UI.

## Layout

```
crates/core/ Rust library: YAML -> PDF/SVG (template + fonts embedded)
crates/cli/  `cvgen` command-line tool
template/    Typst template (resume.typ) and entry point (main.typ)
examples/    example resume.yaml (fictional data)
schema/      JSON Resume schema (editor validation + autocomplete)
```

## Usage

```sh
cargo run --release -- init              # creates resume.yaml from the example
cargo run --release -- build             # resume.yaml -> resume.pdf
cargo run --release -- build cv.yaml -o out.pdf --paper letter
```

The binary ends up in `target/release/cvgen` and needs nothing else to run.

### Working on the template

Write your CV as `resume.yaml` in the repo root (gitignored), then use Typst directly
for instant rebuilds while editing `template/`:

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

## License

[MIT](LICENSE).

Third-party components keep their own licenses:

- Layout inspired by [Sourabh Bajaj's resume template](https://github.com/sb2nov/resume) (MIT),
  also known through its fork, Jake's Resume.
- [Typst](https://github.com/typst/typst) (Apache-2.0) does the typesetting.
- Embedded New Computer Modern fonts are under the GUST Font License
  (see the [typst-assets NOTICE](https://github.com/typst/typst-assets/blob/main/NOTICE)).
  PDFs you generate are yours, with no restrictions.
- `schema/resume.schema.json` is from [JSON Resume](https://github.com/jsonresume/resume-schema) (MIT).
