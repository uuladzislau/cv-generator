//! A minimal, fully in-memory Typst `World`: the embedded template, the
//! embedded fonts, and the user's YAML. Nothing is read from disk.

use std::sync::LazyLock;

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

/// Embedded fonts, loaded once per process and shared by all renders. Keeping
/// them identical across renders also lets Typst reuse cached layout work,
/// which makes repeated renders (live preview) much faster.
struct Fonts {
    fonts: Vec<Font>,
    book: LazyHash<FontBook>,
}

/// The fonts the template uses, embedded unmodified (see `template/fonts/LICENSE.md`).
const FONT_FILES: &[&[u8]] = &[
    include_bytes!("../../../template/fonts/NewCM10-Regular.otf"),
    include_bytes!("../../../template/fonts/NewCM10-Bold.otf"),
    include_bytes!("../../../template/fonts/NewCM10-Italic.otf"),
    include_bytes!("../../../template/fonts/NewCMMath-Book.otf"),
];

static FONTS: LazyLock<Fonts> = LazyLock::new(|| {
    let fonts: Vec<Font> = FONT_FILES
        .iter()
        .flat_map(|data| Font::iter(Bytes::new(*data)))
        .collect();
    let book = LazyHash::new(FontBook::from_fonts(&fonts));
    Fonts { fonts, book }
});

pub struct ResumeWorld {
    library: LazyHash<Library>,
    main: FileId,
    sources: Vec<Source>,
    data_id: FileId,
    data: Bytes,
}

impl ResumeWorld {
    /// `json` is the validated resume data, served at [`DATA_PATH`].
    pub fn new(json: &str, inputs: Dict) -> Self {
        let sources: Vec<Source> = TEMPLATE_FILES
            .iter()
            .map(|(path, text)| Source::new(file_id(path), (*text).to_string()))
            .collect();

        Self {
            library: LazyHash::new(Library::builder().with_inputs(inputs).build()),
            main: file_id("/template/main.typ"),
            sources,
            data_id: file_id(DATA_PATH),
            data: Bytes::new(json.as_bytes().to_vec()),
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
        &FONTS.book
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
        FONTS.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        // The template doesn't use dates; `None` keeps output reproducible.
        None
    }
}
