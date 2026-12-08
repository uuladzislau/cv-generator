// Entry point. Paths starting with "/" are relative to the project root,
// so compile with `--root .` from the repository root:
//
//   typst compile --root . --input data=/resume.yaml template/main.typ resume.pdf
//
// Without `--input data=...` the example resume is rendered.
// (The Rust library validates the data first and passes it as JSON.)
#import "resume.typ": resume

#let path = sys.inputs.at("data", default: "/examples/resume.yaml")
#resume(
  if path.ends-with(".json") { json(path) } else { yaml(path) },
  paper: sys.inputs.at("paper", default: "a4"),
)
