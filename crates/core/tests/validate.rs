//! One section per validation rule: bad input -> expected message.

use cvgen_core::{Error, Location, Options, render_pdf};

/// Render and return the error, which must exist.
fn errors(yaml: &str) -> Error {
    render_pdf(yaml, &Options::default()).expect_err("expected validation errors")
}

/// Assert that some error has this data path and its message contains `needle`.
fn assert_error(error: &Error, path: &str, needle: &str) {
    let found = error.errors.iter().any(|d| {
        matches!(&d.location, Location::Input { path: Some(p), .. } if p == path)
            && d.message.contains(needle)
    });
    assert!(
        found,
        "no error at `{path}` containing {needle:?}; got:\n{}",
        error.display("resume.yaml")
    );
}

const MINIMAL: &str = "basics:\n  name: Alex\n";

#[test]
fn minimal_resume_is_valid() {
    render_pdf(MINIMAL, &Options::default()).expect("minimal resume renders");
}

// --- parsing ----------------------------------------------------------------

#[test]
fn syntax_error_has_line_number() {
    let error = errors("basics:\n  name: Alex\nwork: [unclosed\n");
    let message = error.display("resume.yaml");
    assert!(message.starts_with("resume.yaml:"), "got: {message}");
    assert!(message.contains("invalid YAML"), "got: {message}");
}

#[test]
fn yaml_1_2_does_not_turn_no_into_false() {
    // In YAML 1.1 (used by Typst's own parser) `NO` would become `false`.
    let yaml = "basics:\n  name: Alex\nlanguages:\n  - language: NO\n";
    render_pdf(yaml, &Options::default()).expect("renders");
}

// --- types_match --------------------------------------------------------------

#[test]
fn highlights_must_be_a_list() {
    let error = errors(&format!(
        "{MINIMAL}work:\n  - name: Acme\n    highlights: did things\n"
    ));
    assert_error(&error, "work[0].highlights", "expected a list");
}

#[test]
fn section_must_be_a_list() {
    let error = errors(&format!("{MINIMAL}work:\n  name: Acme\n"));
    assert_error(&error, "work", "expected a list");
}

#[test]
fn text_field_must_be_text() {
    let error = errors("basics:\n  name:\n    first: Alex\n");
    assert_error(&error, "basics.name", "expected a text value");
}

// --- required_fields ------------------------------------------------------------

#[test]
fn basics_name_is_required() {
    let error = errors("basics:\n  email: a@b.c\n");
    assert_error(&error, "basics", "missing required field `name`");
}

#[test]
fn work_entry_needs_a_name() {
    let error = errors(&format!("{MINIMAL}work:\n  - position: Engineer\n"));
    assert_error(&error, "work[0]", "missing required field `name`");
}

// --- dates_are_valid -------------------------------------------------------------

#[test]
fn month_13_is_rejected() {
    let error = errors(&format!(
        "{MINIMAL}work:\n  - name: Acme\n    startDate: 2020-13\n"
    ));
    assert_error(&error, "work[0].startDate", "month 13 does not exist");
}

#[test]
fn february_30_is_rejected() {
    let error = errors(&format!(
        "{MINIMAL}education:\n  - institution: Uni\n    endDate: 2021-02-30\n"
    ));
    assert_error(&error, "education[0].endDate", "day 30");
}

#[test]
fn free_text_date_is_rejected() {
    let error = errors(&format!(
        "{MINIMAL}work:\n  - name: Acme\n    startDate: March 2020\n"
    ));
    assert_error(&error, "work[0].startDate", "wrong format");
}

#[test]
fn year_only_and_leap_day_are_fine() {
    let yaml =
        format!("{MINIMAL}work:\n  - name: Acme\n    startDate: 2016\n    endDate: 2020-02-29\n");
    render_pdf(&yaml, &Options::default()).expect("renders");
}

// --- dates_are_ordered -------------------------------------------------------------

#[test]
fn end_before_start_is_rejected() {
    let error = errors(&format!(
        "{MINIMAL}work:\n  - name: Acme\n    startDate: 2022-05\n    endDate: 2021-01\n"
    ));
    assert_error(&error, "work[0].endDate", "before it starts");
}

#[test]
fn different_precision_in_same_year_is_fine() {
    let yaml =
        format!("{MINIMAL}work:\n  - name: Acme\n    startDate: 2020-05\n    endDate: 2020\n");
    render_pdf(&yaml, &Options::default()).expect("renders");
}

// --- reporting ---------------------------------------------------------------------

#[test]
fn all_problems_are_reported_at_once() {
    let error = errors(
        "basics:\n  email: a@b.c\nwork:\n  - name: Acme\n    startDate: 2020-13\n    highlights: text\n",
    );
    assert!(
        error.errors.len() >= 3,
        "got:\n{}",
        error.display("resume.yaml")
    );
}
