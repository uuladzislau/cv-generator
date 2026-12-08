//! Render a resume (JSON Resume data, written as YAML) to PDF or SVG.
//!
//! The Typst template and fonts are compiled into the library, so rendering
//! needs no files, system fonts or network access and gives identical output
//! everywhere (including WASM).

mod validate;
mod world;

use std::fmt;

use saphyr::{MarkedYaml, YamlData};
use typst::diag::{self, SourceDiagnostic};
use typst::foundations::{Dict, IntoValue};
use typst::{World, WorldExt};
use typst_layout::PagedDocument;

use crate::world::ResumeWorld;

/// An example resume, as a starting point for new users.
pub const EXAMPLE_YAML: &str = include_str!("../../../examples/resume.yaml");

/// Paper size of the generated document.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Paper {
    #[default]
    A4,
    UsLetter,
}

impl Paper {
    fn typst_name(self) -> &'static str {
        match self {
            Paper::A4 => "a4",
            Paper::UsLetter => "us-letter",
        }
    }
}

/// Rendering options.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub paper: Paper,
}

/// A successful render, plus any non-fatal warnings.
#[derive(Debug, Clone)]
pub struct Rendered<T> {
    pub output: T,
    pub warnings: Vec<Diagnostic>,
}

/// How serious a [`Diagnostic`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Rendering is impossible until this is fixed.
    Error,
    /// Rendering works, but the result may not be what the user intended.
    Warning,
}

/// Where a [`Diagnostic`] points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// No specific location.
    None,
    /// The user's resume data: 1-based line, and the data path (e.g. `work[0].startDate`).
    Input {
        line: Option<usize>,
        path: Option<String>,
    },
    /// Inside the template. Indicates a template bug if validation passed.
    Template { file: String, line: usize },
}

/// A problem found while validating or rendering.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub hints: Vec<String>,
    pub location: Location,
}

impl Diagnostic {
    /// Format for humans, naming the input file (e.g. `resume.yaml`).
    pub fn display(&self, input_name: &str) -> String {
        let prefix = match &self.location {
            Location::None => String::new(),
            Location::Input {
                line: Some(line), ..
            } => format!("{input_name}:{line}: "),
            Location::Input { line: None, .. } => format!("{input_name}: "),
            Location::Template { file, line } => format!("{file}:{line}: "),
        };
        prefix + &self.summary()
    }

    /// The problem without the file/line prefix: data path, message and hints
    /// (e.g. `work[0].startDate: "2020-13" is not a valid date ...`).
    pub fn summary(&self) -> String {
        let mut out = String::new();
        if let Location::Input {
            path: Some(path), ..
        } = &self.location
        {
            out.push_str(path);
            out.push_str(": ");
        }
        out.push_str(&self.message);
        for hint in &self.hints {
            out.push_str("\n  hint: ");
            out.push_str(hint);
        }
        out
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display("input"))
    }
}

/// Rendering failed. Contains one or more errors, plus any warnings.
#[derive(Debug, Clone)]
pub struct Error {
    pub errors: Vec<Diagnostic>,
}

impl Error {
    /// Format all diagnostics for humans, naming the input file.
    pub fn display(&self, input_name: &str) -> String {
        self.errors
            .iter()
            .map(|d| d.display(input_name))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, error) in self.errors.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "{error}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

/// Render resume YAML to a PDF file's bytes.
pub fn render_pdf(yaml: &str, options: &Options) -> Result<Rendered<Vec<u8>>, Error> {
    let (world, document, warnings) = compile(yaml, options)?;
    let pdf =
        typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default()).map_err(|errors| Error {
            errors: convert(&world, &errors),
        })?;
    Ok(Rendered {
        output: pdf,
        warnings,
    })
}

/// Render resume YAML to one SVG image per page (e.g. for a fast preview).
pub fn render_svg(yaml: &str, options: &Options) -> Result<Rendered<Vec<String>>, Error> {
    let (_, document, warnings) = compile(yaml, options)?;
    let svg_options = typst_svg::SvgOptions::default();
    let pages = document
        .pages()
        .iter()
        .map(|page| typst_svg::svg(page, &svg_options))
        .collect();
    Ok(Rendered {
        output: pages,
        warnings,
    })
}

fn compile(
    yaml: &str,
    options: &Options,
) -> Result<(ResumeWorld, PagedDocument, Vec<Diagnostic>), Error> {
    // 1. Parse and validate. Typst only ever sees data that passed validation.
    let (root, mut diagnostics) = validate::parse_and_validate(yaml);
    let has_errors = diagnostics.iter().any(|d| d.severity == Severity::Error);
    let root = match root {
        Some(root) if !has_errors => root,
        _ => {
            return Err(Error {
                errors: diagnostics,
            });
        }
    };

    // 2. Hand the data to Typst as JSON, so our YAML parser is the only one
    //    that decides what the YAML means.
    let json = serde_json::to_string(&to_json(&root)).expect("JSON serialization cannot fail");

    let mut inputs = Dict::new();
    inputs.insert("data".into(), world::DATA_PATH.into_value());
    inputs.insert("paper".into(), options.paper.typst_name().into_value());

    let world = ResumeWorld::new(&json, inputs);
    let result = typst::compile::<PagedDocument>(&world);
    // Drop cached results not used in the last few compilations, so memory
    // stays bounded in long-running hosts (web preview, watch mode).
    typst::comemo::evict(10);
    diagnostics.extend(convert(&world, &result.warnings));
    let warnings = diagnostics;
    match result.output {
        Ok(document) => Ok((world, document, warnings)),
        Err(errors) => Err(Error {
            errors: convert(&world, &errors),
        }),
    }
}

fn convert(world: &ResumeWorld, diagnostics: &[SourceDiagnostic]) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .map(|d| Diagnostic {
            severity: match d.severity {
                diag::Severity::Error => Severity::Error,
                diag::Severity::Warning => Severity::Warning,
            },
            message: d.message.to_string(),
            hints: d.hints.iter().map(|h| h.v.to_string()).collect(),
            location: locate(world, d),
        })
        .collect()
}

fn locate(world: &ResumeWorld, diagnostic: &SourceDiagnostic) -> Location {
    let found = (|| {
        let id = diagnostic.span.id()?;
        let range = world.range(diagnostic.span)?;
        let source = world.source(id).ok()?;
        let line = source.lines().byte_to_line(range.start)?;
        let file = id.get().vpath().get_without_slash().to_string();
        Some(Location::Template {
            file,
            line: line + 1,
        })
    })();
    found.unwrap_or(Location::None)
}

/// Convert parsed YAML to JSON. All scalars become strings: the template only
/// displays text, so `2016` or `true` are shown as written, never computed with.
fn to_json(node: &MarkedYaml) -> serde_json::Value {
    use serde_json::Value;
    match &node.data {
        YamlData::Value(scalar) => validate::scalar_to_text(scalar)
            .map(Value::String)
            .unwrap_or(Value::Null),
        YamlData::Sequence(items) => Value::Array(items.iter().map(to_json).collect()),
        YamlData::Mapping(map) => Value::Object(
            map.iter()
                .filter_map(|(k, v)| match &k.data {
                    YamlData::Value(key) => Some((validate::scalar_to_text(key)?, to_json(v))),
                    _ => None,
                })
                .collect(),
        ),
        YamlData::Tagged(_, inner) => to_json(inner),
        _ => Value::Null,
    }
}
