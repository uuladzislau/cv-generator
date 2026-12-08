//! A minimal, fully in-memory Typst `World`: the embedded template, the
//! embedded fonts, and the user's YAML. Nothing is read from disk.

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Dict, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

/// Virtual path of the user's resume data, passed to the template as an input.
pub const DATA_PATH: &str = "/resume.json";

/// Template files, at the same paths as in the repository.
const TEMPLATE_FILES: &[(&str, &str)] = &[
    (
        "/template/main.typ",
        include_str!("../../../template/main.typ"),
    ),
    (
        "/template/resume.typ",
        include_str!("../../../template/resume.typ"),
    ),
];

pub struct ResumeWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: FileId,
    sources: Vec<Source>,
    data_id: FileId,
    data: Bytes,
}

impl ResumeWorld {
    pub fn new(yaml: &str, inputs: Dict) -> Self {
        let fonts: Vec<Font> = typst_assets::fonts()
            .flat_map(|data| Font::iter(Bytes::new(data)))
            .collect();
        let sources: Vec<Source> = TEMPLATE_FILES
            .iter()
            .map(|(path, text)| Source::new(file_id(path), (*text).to_string()))
            .collect();

        Self {
            library: LazyHash::new(Library::builder().with_inputs(inputs).build()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            main: file_id("/template/main.typ"),
            sources,
            data_id: file_id(DATA_PATH),
            data: Bytes::new(yaml.as_bytes().to_vec()),
        }
    }
}

fn file_id(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).expect("valid virtual path");
    RootedPath::new(VirtualRoot::Project, vpath).intern()
}

fn not_found(id: FileId) -> FileError {
    FileError::NotFound(id.get().vpath().get_with_slash().into())
}

impl World for ResumeWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.sources
            .iter()
            .find(|source| source.id() == id)
            .cloned()
            .ok_or_else(|| not_found(id))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.data_id {
            return Ok(self.data.clone());
        }
        self.source(id)
            .map(|source| Bytes::new(source.text().as_bytes().to_vec()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        // The template doesn't use dates; `None` keeps output reproducible.
        None
    }
}
