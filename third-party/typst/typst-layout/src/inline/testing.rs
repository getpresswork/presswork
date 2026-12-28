// Presswork changed this file. Refer to third-party/typst/README.md.
//! A paragraph for the unit tests of the inline layout.
//!
//! The tests need the fonts of `typst-assets`, and these are available if you
//! run the tests of the whole workspace.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use typst_library::diag::FileResult;
use typst_library::foundations::{Bytes, Datetime, Duration, NativeRuleMap};
use typst_library::introspection::EmptyIntrospector;
use typst_library::routines::Routines;
use typst_library::text::{Font, FontBook};
use typst_library::{Library, LibraryBuilder, World};
use typst_syntax::{FileId, Source};

use super::*;

/// The layout of text does not call other parts of the compiler.
static ROUTINES: LazyLock<Routines> = LazyLock::new(|| Routines {
    rules: NativeRuleMap::new,
    eval_string: |_, _, _, _, _, _, _, _, _, _| unimplemented!(),
    eval_closure: |_, _, _, _, _, _, _, _, _, _| unimplemented!(),
    realize: |_, _, _, _, _, _| unimplemented!(),
    layout_frame: |_, _, _, _, _| unimplemented!(),
    html_module: || unimplemented!(),
    html_mathml_body: |_, _| unimplemented!(),
    html_span_filled: |_, _| unimplemented!(),
});

/// A world that has only fonts.
pub struct TestWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    requests: AtomicUsize,
}

impl TestWorld {
    fn new() -> Self {
        let fonts: Vec<_> = typst_assets::fonts()
            .flat_map(|data| Font::iter(Bytes::new(data)))
            .collect();
        assert!(!fonts.is_empty(), "run the tests with `cargo test --workspace`");
        Self {
            library: LazyHash::new(LibraryBuilder::from_routines(&ROUTINES).build()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            requests: AtomicUsize::new(0),
        }
    }

    /// How many times the layout asked for a font.
    pub fn requests(&self) -> usize {
        self.requests.load(Ordering::Relaxed)
    }
}

impl World for TestWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        unimplemented!()
    }

    fn source(&self, _: FileId) -> FileResult<Source> {
        unimplemented!()
    }

    fn file(&self, _: FileId) -> FileResult<Bytes> {
        unimplemented!()
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.requests.fetch_add(1, Ordering::Relaxed);
        self.fonts.get(index).cloned()
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

/// Prepares the text of a justified paragraph in the default style.
pub fn with_paragraph(text: &str, test: impl FnOnce(&Engine, &Preparation, &TestWorld)) {
    let world = TestWorld::new();
    let traced = Traced::default();
    let mut sink = Sink::new();
    let mut engine = Engine {
        world: (&world as &dyn World).track(),
        library: &world.library,
        introspector: Protected::new(EmptyIntrospector.track()),
        traced: traced.track(),
        sink: sink.track_mut(),
        route: Route::default(),
    };

    let styles = StyleChain::new(&world.library.styles);
    let base = ConfigBase {
        justify: true,
        linebreaks: Smart::Custom(Linebreaks::Optimized),
        first_line_indent: FirstLineIndent::default(),
        hanging_indent: Abs::zero(),
    };
    let config = configuration(&base, &[], styles, None);
    let segments = vec![Segment::Text(text.len(), styles)];
    let p = prepare(&mut engine, &config, text, segments, SpanMapper::new()).unwrap();
    test(&engine, &p, &world);
}
