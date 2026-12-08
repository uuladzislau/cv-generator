//! Render a resume (JSON Resume data, written as YAML) to PDF or SVG.
//!
//! The Typst template and fonts are compiled into the library, so rendering
//! needs no files, system fonts or network access and gives identical output
//! everywhere (including WASM).

mod world;

use std::fmt;

use typst::diag::{Severity, SourceDiagnostic};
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

/// A rendering problem, with a location if one could be determined.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub message: String,
    pub hints: Vec<String>,
    /// File (e.g. `resume.yaml` or `template/resume.typ`) and 1-based line.
    pub location: Option<(String, usize)>,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some((file, line)) = &self.location {
            write!(f, "{file}:{line}: ")?;
        }
        write!(f, "{}", self.message)?;
        for hint in &self.hints {
            write!(f, "\n  hint: {hint}")?;
        }
        Ok(())
    }
}

/// Rendering failed. Contains one or more errors.
#[derive(Debug, Clone)]
pub struct Error {
    pub errors: Vec<Diagnostic>,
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
    let pdf = typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default())
        .map_err(|errors| Error { errors: convert(&world, &errors) })?;
    Ok(Rendered { output: pdf, warnings })
}

/// Render resume YAML to one SVG image per page (e.g. for a fast preview).
pub fn render_svg(yaml: &str, options: &Options) -> Result<Rendered<Vec<String>>, Error> {
    let (_, document, warnings) = compile(yaml, options)?;
    let svg_options = typst_svg::SvgOptions::default();
    let pages = document.pages().iter().map(|page| typst_svg::svg(page, &svg_options)).collect();
    Ok(Rendered { output: pages, warnings })
}

fn compile(
    yaml: &str,
    options: &Options,
) -> Result<(ResumeWorld, PagedDocument, Vec<Diagnostic>), Error> {
    let mut inputs = Dict::new();
    inputs.insert("data".into(), world::DATA_PATH.into_value());
    inputs.insert("paper".into(), options.paper.typst_name().into_value());

    let world = ResumeWorld::new(yaml, inputs);
    let result = typst::compile::<PagedDocument>(&world);
    let warnings = convert(&world, &result.warnings);
    match result.output {
        Ok(document) => Ok((world, document, warnings)),
        Err(errors) => Err(Error { errors: convert(&world, &errors) }),
    }
}

fn convert(world: &ResumeWorld, diagnostics: &[SourceDiagnostic]) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| matches!(d.severity, Severity::Error | Severity::Warning))
        .map(|d| Diagnostic {
            message: d.message.to_string(),
            hints: d.hints.iter().map(|h| h.v.to_string()).collect(),
            location: locate(world, d),
        })
        .collect()
}

fn locate(world: &ResumeWorld, diagnostic: &SourceDiagnostic) -> Option<(String, usize)> {
    let id = diagnostic.span.id()?;
    let range = world.range(diagnostic.span)?;
    let source = world.source(id).ok()?;
    let line = source.lines().byte_to_line(range.start)?;
    let path = id.get().vpath().get_without_slash().to_string();
    Some((path, line + 1))
}
