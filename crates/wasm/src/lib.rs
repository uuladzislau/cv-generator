//! WebAssembly bindings for `cvgen-core`, consumed by the web UI.
//!
//! Every function takes the resume as a YAML string. On failure they throw
//! `{ errors: Diagnostic[] }`; on success they return `{ output, warnings }`.

use cvgen_core::{Error, Location, Options, Paper, Rendered, Severity};
use js_sys::{Array, Object, Reflect, Uint8Array};
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// A diagnostic as seen from JavaScript.
#[derive(Serialize)]
struct JsDiagnostic {
    severity: &'static str,
    message: String,
    hints: Vec<String>,
    /// 1-based line in the user's YAML, if the problem is in their data.
    line: Option<usize>,
    /// Data path, e.g. `work[0].startDate`.
    path: Option<String>,
    /// Human-readable text without the line, e.g. `work[0].startDate: ...`.
    text: String,
}

impl From<&cvgen_core::Diagnostic> for JsDiagnostic {
    fn from(d: &cvgen_core::Diagnostic) -> Self {
        let (line, path) = match &d.location {
            Location::Input { line, path } => (*line, path.clone()),
            _ => (None, None),
        };
        Self {
            severity: match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            },
            message: d.message.clone(),
            hints: d.hints.clone(),
            line,
            path,
            text: d.summary(),
        }
    }
}

/// The example resume, as a starting point.
#[wasm_bindgen(js_name = exampleYaml)]
pub fn example_yaml() -> String {
    cvgen_core::EXAMPLE_YAML.to_string()
}

/// Render to PDF. Returns `{ output: Uint8Array, warnings }`.
#[wasm_bindgen(js_name = renderPdf)]
pub fn render_pdf(yaml: &str, paper: &str) -> Result<JsValue, JsValue> {
    let result = cvgen_core::render_pdf(yaml, &options(paper)?);
    respond(result, |pdf| Uint8Array::from(pdf.as_slice()).into())
}

/// Render to SVG, one string per page. Returns `{ output: string[], warnings }`.
#[wasm_bindgen(js_name = renderSvg)]
pub fn render_svg(yaml: &str, paper: &str) -> Result<JsValue, JsValue> {
    let result = cvgen_core::render_svg(yaml, &options(paper)?);
    respond(result, |pages| {
        pages.iter().map(JsValue::from).collect::<Array>().into()
    })
}

fn options(paper: &str) -> Result<Options, JsValue> {
    let paper = match paper {
        "a4" => Paper::A4,
        "letter" | "us-letter" => Paper::UsLetter,
        other => return Err(JsError::new(&format!("unknown paper size: {other}")).into()),
    };
    Ok(Options { paper })
}

fn respond<T>(
    result: Result<Rendered<T>, Error>,
    output: impl FnOnce(&T) -> JsValue,
) -> Result<JsValue, JsValue> {
    match result {
        Ok(rendered) => {
            let object = Object::new();
            set(&object, "output", output(&rendered.output));
            set(&object, "warnings", diagnostics(&rendered.warnings));
            Ok(object.into())
        }
        Err(error) => {
            let object = Object::new();
            set(&object, "errors", diagnostics(&error.errors));
            Err(object.into())
        }
    }
}

fn diagnostics(list: &[cvgen_core::Diagnostic]) -> JsValue {
    let list: Vec<JsDiagnostic> = list.iter().map(JsDiagnostic::from).collect();
    serde_wasm_bindgen::to_value(&list).unwrap_or(JsValue::NULL)
}

fn set(object: &Object, key: &str, value: JsValue) {
    Reflect::set(object, &key.into(), &value).expect("setting a property on a plain object");
}
