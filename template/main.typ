// Entry point. Paths starting with "/" are relative to the project root,
// so compile with `--root .` from the repository root:
//
//   typst compile --root . --input data=/resume.yaml template/main.typ resume.pdf
//
// Without `--input data=...` the example resume is rendered.
#import "resume.typ": resume

#resume(
  yaml(sys.inputs.at("data", default: "/examples/resume.yaml")),
  paper: sys.inputs.at("paper", default: "a4"),
)
