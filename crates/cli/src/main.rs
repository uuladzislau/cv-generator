use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use cvgen_core::{Options, Paper, Severity};

/// Schema reference for `init`, so editors validate files outside this repo too.
const SCHEMA_URL: &str =
    "https://raw.githubusercontent.com/jsonresume/resume-schema/v1.0.0/schema.json";

/// Generate a clean, ATS-friendly PDF CV from a YAML file (JSON Resume format).
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a starter resume file to edit.
    Init {
        /// File to create.
        #[arg(default_value = "resume.yaml")]
        file: PathBuf,
        /// Overwrite the file if it already exists.
        #[arg(long)]
        force: bool,
    },
    /// Render a resume to PDF.
    Build {
        /// Resume in JSON Resume format (YAML or JSON).
        #[arg(default_value = "resume.yaml")]
        file: PathBuf,
        /// Output PDF path [default: input file with .pdf extension].
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Paper size.
        #[arg(long, value_enum, default_value_t = PaperArg::A4)]
        paper: PaperArg,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum PaperArg {
    A4,
    Letter,
}

impl From<PaperArg> for Paper {
    fn from(paper: PaperArg) -> Self {
        match paper {
            PaperArg::A4 => Paper::A4,
            PaperArg::Letter => Paper::UsLetter,
        }
    }
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Init { file, force } => init(&file, force),
        Command::Build {
            file,
            output,
            paper,
        } => build(&file, output, paper.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn init(file: &Path, force: bool) -> Result<(), String> {
    if file.exists() && !force {
        return Err(format!(
            "{} already exists (use --force to overwrite)",
            file.display()
        ));
    }
    // The example points at the schema by relative path; point at the published one instead.
    let content = cvgen_core::EXAMPLE_YAML.replacen(
        "$schema=../schema/resume.schema.json",
        &format!("$schema={SCHEMA_URL}"),
        1,
    );
    fs::write(file, content).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
    println!(
        "Created {}. Edit it, then run: cvgen build {}",
        file.display(),
        file.display()
    );
    Ok(())
}

fn build(file: &Path, output: Option<PathBuf>, paper: Paper) -> Result<(), String> {
    let yaml =
        fs::read_to_string(file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let output = output.unwrap_or_else(|| file.with_extension("pdf"));

    let name = file.display().to_string();
    let rendered = cvgen_core::render_pdf(&yaml, &Options { paper }).map_err(|e| {
        let count = e
            .errors
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        let plural = if count == 1 { "" } else { "s" };
        format!("{count} problem{plural} in {name}:\n{}", e.display(&name))
    })?;
    for warning in &rendered.warnings {
        eprintln!("warning: {}", warning.display(&name));
    }

    fs::write(&output, &rendered.output)
        .map_err(|e| format!("cannot write {}: {e}", output.display()))?;
    println!("Wrote {}", output.display());
    Ok(())
}
