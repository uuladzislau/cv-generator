use cvgen_core::{EXAMPLE_YAML, Options, Paper, render_pdf, render_svg};

#[test]
fn example_renders_to_pdf() {
    let rendered = render_pdf(EXAMPLE_YAML, &Options::default()).expect("example renders");
    assert!(rendered.output.starts_with(b"%PDF-"));
    assert!(
        rendered.warnings.is_empty(),
        "unexpected warnings: {:?}",
        rendered.warnings
    );
}

#[test]
fn example_renders_to_svg_pages() {
    let options = Options {
        paper: Paper::UsLetter,
    };
    let rendered = render_svg(EXAMPLE_YAML, &options).expect("example renders");
    assert_eq!(rendered.output.len(), 1);
    assert!(rendered.output[0].contains("<svg"));
}

#[test]
fn output_is_reproducible() {
    let a = render_pdf(EXAMPLE_YAML, &Options::default())
        .unwrap()
        .output;
    let b = render_pdf(EXAMPLE_YAML, &Options::default())
        .unwrap()
        .output;
    assert_eq!(a, b);
}

#[test]
fn invalid_yaml_is_an_error() {
    let error = render_pdf("basics: [unclosed", &Options::default()).unwrap_err();
    assert!(!error.errors.is_empty());
    assert!(
        error.to_string().to_lowercase().contains("yaml"),
        "got: {error}"
    );
}
