//! Validation of resume data: the single place for all checks.
//!
//! Everything the template relies on is checked here, before Typst sees the
//! data, so users get errors that point at *their* file
//! (`resume.yaml:14: work[0].startDate: ...`) instead of template internals.
//!
//! To add a check: write a `fn(&Node) -> Vec<Diagnostic>` and add it to
//! [`RULES`]. Add a test for it in `tests/validate.rs`.

use saphyr::{LoadableYamlNode, MarkedYaml, Scalar, YamlData};

use crate::{Diagnostic, Location, Severity};

type Rule = fn(&Node) -> Vec<Diagnostic>;

/// All validation rules, run in order. Every rule always runs, so users see
/// all problems at once.
const RULES: &[Rule] = &[
    types_match,
    required_fields,
    dates_are_valid,
    dates_are_ordered,
];

/// Sections that are lists of entries with `startDate` / `endDate`.
const DATED_SECTIONS: &[&str] = &["work", "volunteer", "education", "projects"];

/// Parse YAML (1.2) and run all rules. Returns the parsed document, plus all
/// findings (errors and warnings).
pub(crate) fn parse_and_validate(yaml: &str) -> (Option<MarkedYaml<'_>>, Vec<Diagnostic>) {
    let root = match MarkedYaml::load_from_str(yaml) {
        Ok(mut docs) if !docs.is_empty() => docs.swap_remove(0),
        Ok(_) => return (None, vec![error(None, None, "the file is empty")]),
        Err(e) => {
            let line = e.marker().line();
            return (
                None,
                vec![error(
                    None,
                    Some(line),
                    &format!("invalid YAML: {}", e.info()),
                )],
            );
        }
    };
    let node = Node {
        yaml: &root,
        path: String::new(),
    };
    let mut diagnostics: Vec<Diagnostic> = RULES.iter().flat_map(|rule| rule(&node)).collect();
    // Report in file order, like a compiler.
    diagnostics.sort_by_key(|d| match d.location {
        Location::Input { line, .. } => line.unwrap_or(0),
        _ => 0,
    });
    (Some(root), diagnostics)
}

// ---------------------------------------------------------------------------
// Rules

/// Every field the template uses has the expected shape: a text value, a list
/// or a mapping. Catches e.g. `highlights: some text` instead of a list.
fn types_match(root: &Node) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if !root.is_mapping() {
        return vec![root.error("the top level must be a mapping (basics:, work:, ...)")];
    }

    if let Some(basics) = root.get("basics")
        && basics.expect_mapping(&mut out)
    {
        for field in ["name", "label", "email", "phone", "url", "summary"] {
            if let Some(n) = basics.get(field) {
                n.expect_text(&mut out)
            }
        }
        if let Some(profiles) = basics.get("profiles") {
            for profile in profiles.expect_list_of_mappings(&mut out) {
                for field in ["network", "username", "url"] {
                    if let Some(n) = profile.get(field) {
                        n.expect_text(&mut out)
                    }
                }
            }
        }
    }

    // Section name -> (text fields, list-of-text fields) of each entry.
    let sections: &[(&str, &[&str], &[&str])] = &[
        (
            "work",
            &[
                "name",
                "location",
                "position",
                "url",
                "startDate",
                "endDate",
                "summary",
            ],
            &["highlights"],
        ),
        (
            "education",
            &[
                "institution",
                "location",
                "area",
                "studyType",
                "startDate",
                "endDate",
                "score",
            ],
            &["courses"],
        ),
        (
            "projects",
            &["name", "description", "url", "startDate", "endDate"],
            &["highlights", "keywords"],
        ),
        ("skills", &["name", "level"], &["keywords"]),
        ("certificates", &["name", "issuer", "date", "url"], &[]),
        ("languages", &["language", "fluency"], &[]),
    ];
    for (section, text_fields, list_fields) in sections {
        let Some(entries) = root.get(section) else {
            continue;
        };
        for entry in entries.expect_list_of_mappings(&mut out) {
            for field in *text_fields {
                if let Some(n) = entry.get(field) {
                    n.expect_text(&mut out)
                }
            }
            for field in *list_fields {
                if let Some(list) = entry.get(field) {
                    for item in list.expect_list(&mut out) {
                        item.expect_text(&mut out);
                    }
                }
            }
        }
    }
    out
}

/// Fields without which an entry makes no sense.
fn required_fields(root: &Node) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    match root.get("basics") {
        None => {
            out.push(root.error("missing `basics` section (at least `basics.name` is required)"))
        }
        Some(basics) if basics.is_mapping() => basics.require(&mut out, "name"),
        Some(_) => {} // reported by `types_match`
    }
    let sections = [
        ("work", "name"),
        ("education", "institution"),
        ("projects", "name"),
        ("skills", "name"),
        ("certificates", "name"),
        ("languages", "language"),
    ];
    for (section, field) in sections {
        for entry in root.entries(section) {
            entry.require(&mut out, field);
        }
    }
    out
}

/// Dates are `YYYY`, `YYYY-MM` or `YYYY-MM-DD`, with a real month and day.
fn dates_are_valid(root: &Node) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut check = |node: Node| {
        if let Some(text) = node.text()
            && let Err(reason) = parse_date(&text)
        {
            out.push(node.error(&format!(
                "\"{text}\" is not a valid date: {reason} (expected YYYY, YYYY-MM or YYYY-MM-DD)"
            )));
        }
    };
    for section in DATED_SECTIONS {
        for entry in root.entries(section) {
            entry.get("startDate").map(&mut check);
            entry.get("endDate").map(&mut check);
        }
    }
    for entry in root.entries("certificates") {
        entry.get("date").map(&mut check);
    }
    out
}

/// `startDate` is not after `endDate`.
fn dates_are_ordered(root: &Node) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for section in DATED_SECTIONS {
        for entry in root.entries(section) {
            let (Some(start), Some(end)) = (entry.get("startDate"), entry.get("endDate")) else {
                continue;
            };
            let (Some(start_text), Some(end_text)) = (start.text(), end.text()) else {
                continue;
            };
            let (Ok(s), Ok(e)) = (parse_date(&start_text), parse_date(&end_text)) else {
                continue; // reported by `dates_are_valid`
            };
            // Compare only as precisely as both dates allow ("2020" vs "2020-05" is fine).
            let precision = s.len().min(e.len());
            if s[..precision] > e[..precision] {
                out.push(end.error(&format!(
                    "ends ({end_text}) before it starts ({start_text})"
                )));
            }
        }
    }
    out
}

/// "2022-12-01" -> [2022, 12, 1]. Validates month and day ranges.
fn parse_date(text: &str) -> Result<Vec<u32>, String> {
    let parts: Vec<&str> = text.split('-').collect();
    let expected_lengths = [4, 2, 2];
    if parts.len() > 3
        || parts
            .iter()
            .zip(expected_lengths)
            .any(|(p, len)| p.len() != len)
    {
        return Err("wrong format".into());
    }
    let numbers: Vec<u32> = parts
        .iter()
        .map(|p| p.parse::<u32>().map_err(|_| "not a number".to_string()))
        .collect::<Result<_, _>>()?;
    if let Some(&month) = numbers.get(1) {
        if !(1..=12).contains(&month) {
            return Err(format!("month {month} does not exist"));
        }
        if let Some(&day) = numbers.get(2) {
            let days_in_month = match month {
                2 if is_leap_year(numbers[0]) => 29,
                2 => 28,
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            if !(1..=days_in_month).contains(&day) {
                return Err(format!("day {day} does not exist in that month"));
            }
        }
    }
    Ok(numbers)
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

// ---------------------------------------------------------------------------
// Helpers for writing rules

/// A YAML node together with its path in the document (e.g. `work[0].startDate`).
pub(crate) struct Node<'a> {
    yaml: &'a MarkedYaml<'a>,
    path: String,
}

impl<'a> Node<'a> {
    fn line(&self) -> usize {
        self.yaml.span.start.line()
    }

    fn get(&self, key: &str) -> Option<Node<'a>> {
        let value = self.yaml.data.as_mapping_get(key)?;
        if matches!(value.data, YamlData::Value(Scalar::Null)) {
            return None; // `key:` with no value counts as absent
        }
        let path = if self.path.is_empty() {
            key.to_string()
        } else {
            format!("{}.{key}", self.path)
        };
        Some(Node { yaml: value, path })
    }

    fn items(&self) -> Vec<Node<'a>> {
        match &self.yaml.data {
            YamlData::Sequence(items) => items
                .iter()
                .enumerate()
                .map(|(i, yaml)| Node {
                    yaml,
                    path: format!("{}[{i}]", self.path),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Entries of a top-level section that are mappings (shape errors are
    /// reported by `types_match`, other rules just skip bad entries).
    fn entries(&self, section: &str) -> Vec<Node<'a>> {
        self.get(section)
            .map(|s| s.items())
            .unwrap_or_default()
            .into_iter()
            .filter(Node::is_mapping)
            .collect()
    }

    fn is_mapping(&self) -> bool {
        matches!(self.yaml.data, YamlData::Mapping(_))
    }

    /// The value as text, if it is a scalar (numbers like `2016` count as text).
    fn text(&self) -> Option<String> {
        match &self.yaml.data {
            YamlData::Value(scalar) => scalar_to_text(scalar),
            _ => None,
        }
    }

    fn expect_text(&self, out: &mut Vec<Diagnostic>) {
        if self.text().is_none() {
            out.push(self.error("expected a text value"));
        }
    }

    fn expect_mapping(&self, out: &mut Vec<Diagnostic>) -> bool {
        let ok = self.is_mapping();
        if !ok {
            out.push(self.error("expected a mapping (key: value pairs)"));
        }
        ok
    }

    fn expect_list(&self, out: &mut Vec<Diagnostic>) -> Vec<Node<'a>> {
        if !matches!(self.yaml.data, YamlData::Sequence(_)) {
            out.push(self.error("expected a list (items starting with `- `)"));
        }
        self.items()
    }

    fn expect_list_of_mappings(&self, out: &mut Vec<Diagnostic>) -> Vec<Node<'a>> {
        self.expect_list(out)
            .into_iter()
            .filter(|item| item.expect_mapping(out))
            .collect()
    }

    fn require(&self, out: &mut Vec<Diagnostic>, field: &str) {
        if self.get(field).is_none() {
            out.push(self.error(&format!("missing required field `{field}`")));
        }
    }

    fn error(&self, message: &str) -> Diagnostic {
        let path = (!self.path.is_empty()).then(|| self.path.clone());
        error(path, Some(self.line()), message)
    }
}

fn error(path: Option<String>, line: Option<usize>, message: &str) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        message: message.to_string(),
        hints: Vec::new(),
        location: Location::Input { line, path },
    }
}

pub(crate) fn scalar_to_text(scalar: &Scalar) -> Option<String> {
    match scalar {
        Scalar::String(s) => Some(s.to_string()),
        Scalar::Integer(i) => Some(i.to_string()),
        Scalar::FloatingPoint(f) => Some(f.to_string()),
        Scalar::Boolean(b) => Some(b.to_string()),
        Scalar::Null => None,
    }
}
