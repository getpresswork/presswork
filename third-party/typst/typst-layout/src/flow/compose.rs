// Presswork changed this file. Refer to third-party/typst/README.md.
use std::num::NonZeroUsize;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};
use typst_library::diag::SourceResult;
use typst_library::engine::Engine;
use typst_library::foundations::{Content, NativeElement, Packed, Resolve, Smart};
use typst_library::introspection::{
    Counter, CounterDisplayElem, CounterState, CounterUpdate, Location, Locator,
    SplitLocator, Tag,
};
use typst_library::layout::{
    Abs, Axes, Dir, Em, FixedAlignment, Fragment, Frame, FrameItem, FrameParent, Inherit,
    OuterHAlignment, PlacementScope, Point, Region, Regions, Rel, Size,
};
use typst_library::model::{
    FootnoteElem, FootnoteEntry, LineNumberingScope, Numbering, ParLineMarker,
};
use typst_library::pdf::ArtifactKind;
use typst_syntax::Span;
use typst_utils::{NonZeroExt, Numeric};

use super::{
    Config, FlowMode, FlowResult, LineNumberConfig, PlacedChild, Stop, Work, distribute,
};

/// The number of lines of text that a column with footnotes has at least, if there
/// is more text for it.
const MIN_LINES: usize = 3;

/// Composes the contents of a single page/region. A region can have multiple
/// columns/subregions.
///
/// The composer is primarily concerned with layout of out-of-flow insertions
/// (floats and footnotes).  It does this in per-page and per-column loops that
/// rerun when a new float is added (since it affects the regions available to
/// the distributor).
///
/// To lay out the in-flow contents of individual subregions, the composer
/// invokes [distribution](distribute()).
pub fn compose(
    engine: &mut Engine,
    work: &mut Work,
    config: &Config,
    locator: Locator,
    regions: Regions,
) -> SourceResult<Frame> {
    Composer {
        engine,
        config,
        page_base: regions.base(),
        column: 0,
        page_insertions: Insertions::default(),
        column_insertions: Insertions::default(),
        work,
        footnote_spill: None,
        float_footnotes: vec![],
        footnote_queue: vec![],
        moved_footnotes: FxHashSet::default(),
        reserved: Abs::zero(),
        height: Abs::zero(),
        room: Abs::zero(),
        displaced: false,
        text: ColumnText::default(),
    }
    .page(locator, regions)
}

/// State for composition.
///
/// Sadly, we need that many lifetimes because &mut references are invariant and
/// it would force the lifetimes of various things to be equal if they
/// shared a lifetime.
///
/// The only interesting lifetimes are 'a and 'b. See [Work] for more details
/// about them.
pub struct Composer<'a, 'b, 'x, 'y> {
    pub engine: &'x mut Engine<'y>,
    pub work: &'x mut Work<'a, 'b>,
    pub config: &'x Config<'x>,
    column: usize,
    page_base: Size,
    page_insertions: Insertions<'a, 'b>,
    column_insertions: Insertions<'a, 'b>,
    // These are here because they have to survive relayout (we could lose the
    // footnotes otherwise). For floats, we revisit them anyway, so it's okay to
    // use `work.floats` directly. This is not super clean; probably there's a
    // better way.
    footnote_spill: Option<FootnoteSpill>,
    /// Footnotes of the page-level floats, with the index of the column that
    /// shows them. The columns lose their insertions when such a float starts
    /// the page layout again.
    float_footnotes: Vec<(usize, Packed<FootnoteElem>)>,
    footnote_queue: Vec<(Packed<FootnoteElem>, Option<Location>)>,
    /// Footnotes that the current column leaves out, because their reference
    /// moved to a later region when they took their space.
    moved_footnotes: FxHashSet<Location>,
    /// The space that these footnotes took. It stays free, so that their
    /// references do not come back.
    pub reserved: Abs,
    /// The height of the current column, with its insertions.
    height: Abs,
    /// The part of the column that the footnotes leave to the text.
    room: Abs,
    /// Whether a footnote is not in the current column with its reference,
    /// because the reference left the column and came back.
    displaced: bool,
    /// The in-flow content of the current column.
    pub text: ColumnText,
}

/// The in-flow content of a column.
#[derive(Debug, Default, Copy, Clone)]
pub struct ColumnText {
    /// The number of lines of text, without headings and other sticky blocks.
    /// It is only known for a column with footnotes.
    pub lines: usize,
    /// The height of the content.
    pub height: Abs,
    /// The height that also has a place for the next content. This is `None` if
    /// there is no content that more space brings into the column.
    pub wanted: Option<Abs>,
}

impl<'a, 'b> Composer<'a, 'b, '_, '_> {
    /// Lay out a container/page region, including container/page insertions.
    fn page(mut self, locator: Locator, regions: Regions) -> SourceResult<Frame> {
        // This loop can restart region layout when requested to do so by a
        // `Stop`. This happens when there is a parent-scoped float.
        let checkpoint = self.work.clone();
        let output = loop {
            // Shrink the available space by the space used by page
            // insertions.
            let mut pod = regions;
            pod.size.y -= self.page_insertions.height();

            match self.page_contents(locator.relayout(), pod) {
                Ok(frame) => break frame,
                Err(Stop::Finish(_)) => unreachable!(),
                Err(Stop::Relayout(PlacementScope::Column)) => unreachable!(),
                Err(Stop::Relayout(PlacementScope::Parent)) => {
                    *self.work = checkpoint.clone();
                    continue;
                }
                Err(Stop::Error(err)) => return Err(err),
            };
        };
        drop(checkpoint);

        Ok(self.page_insertions.finalize(self.work, self.config, output))
    }

    /// Lay out the inner contents of a container/page.
    fn page_contents(&mut self, locator: Locator, regions: Regions) -> FlowResult<Frame> {
        // No point in create column regions, if there's just one!
        if self.config.columns.count == 1 {
            return self.column(locator, regions);
        }

        // Create a backlog for multi-column layout.
        let column_height = regions.size.y;
        let backlog: Vec<_> = std::iter::once(&column_height)
            .chain(regions.backlog)
            .flat_map(|&h| std::iter::repeat_n(h, self.config.columns.count))
            .skip(1)
            .collect();

        // Subregions for column layout.
        let mut inner = Regions {
            size: Size::new(self.config.columns.width, column_height),
            backlog: &backlog,
            expand: Axes::new(true, regions.expand.y),
            ..regions
        };

        // The size of the merged frame hosting multiple columns.
        let size = Size::new(
            regions.size.x,
            if regions.expand.y { regions.size.y } else { Abs::zero() },
        );

        let mut output = Frame::hard(size);
        let mut offset = Abs::zero();
        let mut locator = locator.split();

        // Lay out the columns and stitch them together.
        for i in 0..self.config.columns.count {
            self.column = i;
            let frame = self.column(locator.next(&()), inner)?;

            if !regions.expand.y {
                output.size_mut().y.set_max(frame.height());
            }

            let width = frame.width();
            let x = if self.config.columns.dir == Dir::LTR {
                offset
            } else {
                regions.size.x - offset - width
            };
            offset += width + self.config.columns.gutter;

            // During distribution, the baseline of the region is set to the
            // baseline of the first frame - e.g., the first paragraph line.
            // However, this does not propagate outwards unless we also update
            // the baseline of the column that region is in.
            if i == 0 && frame.has_baseline() {
                output.set_baseline(frame.baseline());
            }

            output.push_frame(Point::with_x(x), frame);
            inner.next();
        }

        Ok(output)
    }

    /// Lay out a column, including column insertions.
    ///
    /// A long footnote takes all the space that it gets. If that leaves less than
    /// [`MIN_LINES`] lines of text, the footnotes get less space, and the footnote
    /// continues in the next column.
    fn column(&mut self, locator: Locator, regions: Regions) -> FlowResult<Frame> {
        self.room = Abs::zero();
        if !self.corrects()
            || self.config.mode != FlowMode::Root
            || !regions.size.y.is_finite()
        {
            return self.fill_column(locator, regions);
        }

        let start = self.work.clone();
        let mut best = self.fill_column(locator.relayout(), regions)?;
        let mut best_text = self.text;
        if best_text.lines >= MIN_LINES || best_text.wanted.is_none() {
            return Ok(best);
        }

        let step = Em::new(1.2).resolve(self.config.shared);
        let limit = 0.75 * regions.size.y;
        let mut best_work = self.work.clone();
        let mut best_room = Abs::zero();
        let mut room = Abs::zero();
        let mut wanted = best_text.wanted;
        while best_text.lines < MIN_LINES
            && let Some(height) = wanted
        {
            room = height.max(room + step);
            if room > limit || step <= Abs::zero() {
                break;
            }

            *self.work = start.clone();
            self.room = room;
            let frame = self.fill_column(locator.relayout(), regions)?;
            if self.displaced {
                continue;
            }

            wanted = self.text.wanted;
            if self.text.lines > best_text.lines {
                best = frame;
                best_text = self.text;
                best_work = self.work.clone();
                best_room = room;
            }
        }

        // Give the footnotes the space that the text does not use.
        if best_text.height < best_room {
            *self.work = start;
            self.room = best_text.height;
            let frame = self.fill_column(locator.relayout(), regions)?;
            if self.text.lines >= best_text.lines && !self.displaced {
                return Ok(frame);
            }
        }

        *self.work = best_work;
        Ok(best)
    }

    /// Lay out a column, with at least `self.room` for the text.
    fn fill_column(&mut self, locator: Locator, regions: Regions) -> FlowResult<Frame> {
        // Reset column insertion when starting a new column.
        self.column_insertions = Insertions::default();
        self.height = regions.size.y;
        self.displaced = false;
        if self.corrects() {
            self.footnote_spill = None;
            self.footnote_queue.clear();
            self.moved_footnotes.clear();
            self.reserved = Abs::zero();
        }

        // Process footnote spill.
        if let Some(spill) = self.work.footnote_spill.take() {
            self.footnote_spill(spill, regions)?;
        }

        // This loop can restart column layout when requested to do so by a
        // `Stop`. This happens when there is a column-scoped float.
        let checkpoint = self.work.clone();
        let inner = loop {
            // Shrink the available space by the space used by column
            // insertions.
            let mut pod = regions;
            pod.size.y -= self.column_insertions.height() + self.reserved;

            match self.column_contents(pod) {
                Ok(frame) if self.move_footnotes(&frame) => {
                    *self.work = checkpoint.clone();
                    continue;
                }
                Ok(frame) => break frame,
                Err(Stop::Finish(_)) => unreachable!(),
                Err(Stop::Relayout(PlacementScope::Column)) => {
                    *self.work = checkpoint.clone();
                    continue;
                }
                err => return err,
            }
        };
        drop(checkpoint);

        if !self.moved_footnotes.is_empty() {
            Rc::make_mut(&mut self.work.moved_footnotes)
                .extend(self.moved_footnotes.drain());
        }

        self.work
            .footnotes
            .extend(self.footnote_queue.drain(..).map(|(note, _)| note));
        if let Some(spill) = self.footnote_spill.take() {
            self.work.footnote_spill = Some(spill);
        }

        let insertions = std::mem::take(&mut self.column_insertions);
        let mut output = insertions.finalize(self.work, self.config, inner);

        // Lay out per-column line numbers.
        if let Some(line_config) = &self.config.line_numbers {
            layout_line_numbers(
                self.engine,
                self.config,
                line_config,
                locator,
                self.column,
                &mut output,
            )?;
        }

        Ok(output)
    }

    /// Lay out the inner contents of a column.
    ///
    /// Pending floats and footnotes are also laid out at this step. For those,
    /// however, we forbid footnote migration (moving the frame containing the
    /// footnote reference if the corresponding entry doesn't fit), allowing
    /// the footnote invariant to be broken, as it would require handling a
    /// [`Stop::Finish`] at this point, but that is exclusively handled by the
    /// distributor.
    fn column_contents(&mut self, regions: Regions) -> FlowResult<Frame> {
        // Process pending footnotes.
        for note in std::mem::take(&mut self.work.footnotes) {
            self.footnote(note, &mut regions.clone(), Abs::zero(), false, None)?;
        }

        // Process the footnotes of page-level floats.
        for (_, note) in self
            .float_footnotes
            .iter()
            .filter(|(column, _)| *column == self.column)
            .cloned()
            .collect::<Vec<_>>()
        {
            self.footnote(note, &mut regions.clone(), Abs::zero(), false, None)?;
        }

        // Process pending floats.
        for placed in std::mem::take(&mut self.work.floats) {
            self.float(placed, &regions, false, false)?;
        }

        distribute(self, regions)
    }

    /// Lays out an item with floating placement.
    ///
    /// This is called from within [`distribute()`]. When the float fits, this
    /// returns an `Err(Stop::Relayout(..))`, which bubbles all the way through
    /// distribution and is handled in [`Self::page`] or [`Self::column`]
    /// (depending on `placed.scope`).
    ///
    /// When the float does not fit, it is queued into `work.floats`. The
    /// value of `clearance` indicates that between the float and flow content
    /// is needed --- it is set if there are already distributed items.
    ///
    /// The value of `migratable` determines whether footnotes within the float
    /// should be allowed to prompt its migration if they don't fit in order to
    /// respect the footnote invariant (entries in the same page as the
    /// references), triggering [`Stop::Finish`]. This is usually `true` within
    /// the distributor, as it can handle that particular flow event, and
    /// `false` elsewhere.
    pub fn float(
        &mut self,
        placed: &'b PlacedChild<'a>,
        regions: &Regions,
        clearance: bool,
        migratable: bool,
    ) -> FlowResult<()> {
        // If the float is already processed, skip it.
        let loc = placed.location();
        if self.skipped(loc) {
            return Ok(());
        }

        // If there is already a queued float, queue this one as well. We
        // don't want to disrupt the order.
        if !self.work.floats.is_empty() {
            self.work.floats.push(placed);
            return Ok(());
        }

        // Determine the base size of the chosen scope.
        let base = match placed.scope {
            PlacementScope::Column => regions.base(),
            PlacementScope::Parent => self.page_base,
        };

        // Lay out the placed element.
        let frame = placed.layout(self.engine, base)?;

        // Determine the remaining space in the scope. This is exact for column
        // placement, but only an approximation for page placement.
        let remaining = match placed.scope {
            PlacementScope::Column => regions.size.y,
            PlacementScope::Parent => {
                let remaining: Abs = regions
                    .iter()
                    .map(|size| size.y)
                    .take(self.config.columns.count - self.column)
                    .sum();
                remaining / self.config.columns.count as f64
            }
        };

        // We only require clearance if there is other content.
        let clearance = if clearance { placed.clearance } else { Abs::zero() };
        let need = frame.height() + clearance;

        // If the float doesn't fit, queue it for the next region.
        if !remaining.fits(need) && regions.may_progress() {
            self.work.floats.push(placed);
            return Ok(());
        }

        // Handle footnotes in the float.
        if placed.scope == PlacementScope::Parent && self.corrects() {
            self.float_footnotes.extend(
                find_in_frame::<FootnoteElem>(&frame)
                    .into_iter()
                    .map(|(_, note)| (self.column, note)),
            );
        } else {
            self.footnotes(regions, &frame, need, false, migratable)?;
        }

        // Determine the float's vertical alignment. We can unwrap the inner
        // `Option` because `Custom(None)` is checked for during collection.
        let align_y = placed.align_y.map(Option::unwrap).unwrap_or_else(|| {
            // When the float's vertical midpoint would be above the middle of
            // the page if it were layouted in-flow, we use top alignment.
            // Otherwise, we use bottom alignment.
            let used = base.y - remaining;
            let half = need / 2.0;
            let ratio = (used + half) / base.y;
            if ratio <= 0.5 { FixedAlignment::Start } else { FixedAlignment::End }
        });

        // Select the insertion area where we'll put this float.
        let area = match placed.scope {
            PlacementScope::Column => &mut self.column_insertions,
            PlacementScope::Parent => &mut self.page_insertions,
        };

        // Put the float there.
        area.push_float(placed, frame, align_y);
        area.skips.push(loc);

        // Trigger relayout.
        Err(Stop::Relayout(placed.scope))
    }

    /// Lays out footnotes in the `frame` if this is the root flow and there are
    /// any. The value of `breakable` indicates whether the element that
    /// produced the frame is breakable. If not, the frame is treated as atomic.
    ///
    /// The value of `migratable` indicates whether footnote migration should be
    /// possible (at least for the first footnote found in the frame, as it is
    /// forbidden for the second footnote onwards). It is usually `true` within
    /// the distributor and `false` elsewhere, as the distributor can handle
    /// [`Stop::Finish`] which is returned when migration is requested.
    pub fn footnotes(
        &mut self,
        regions: &Regions,
        frame: &Frame,
        flow_need: Abs,
        breakable: bool,
        migratable: bool,
    ) -> FlowResult<()> {
        // Footnotes are only supported at the root level.
        if self.config.mode != FlowMode::Root {
            return Ok(());
        }

        // Search for footnotes.
        let mut notes = vec![];
        for tag in &self.work.tags {
            let Tag::Start(elem, _) = tag else { continue };
            let Some(note) = elem.to_packed::<FootnoteElem>() else { continue };
            notes.push((Abs::zero(), note.clone()));
        }
        find_in_frame_impl::<FootnoteElem>(&mut notes, frame, Abs::zero());
        if notes.is_empty() {
            return Ok(());
        }

        let mut relayout = false;
        let mut regions = *regions;

        // The first footnote's origin frame should be migratable if the region
        // may progress (already checked by the footnote function) and if the
        // origin frame isn't breakable (checked here).
        let mut migratable = migratable && !breakable;

        for (y, elem) in notes {
            // The amount of space used by the in-flow content that contains the
            // footnote marker. For a breakable frame, it's the y position of
            // the marker. For an unbreakable frame, it's the full height.
            let flow_need = if breakable { y } else { flow_need };

            // Process the footnote.
            let origin = elem.location();
            match self.footnote(elem, &mut regions, flow_need, migratable, origin) {
                // The footnote was already processed or queued.
                Ok(()) => {}
                // First handle more footnotes before relayouting.
                Err(Stop::Relayout(_)) => relayout = true,
                // Either of
                // - A `Stop::Finish` indicating that the frame's origin element
                //   should migrate to uphold the footnote invariant.
                // - A fatal error.
                err => return err,
            }

            // We only migrate the origin frame if the first footnote's first
            // line didn't fit.
            migratable = false;
        }

        // If this is set, we laid out at least one footnote, so we need a
        // relayout.
        if relayout {
            return Err(Stop::Relayout(PlacementScope::Column));
        }

        Ok(())
    }

    /// Handles a single footnote.
    ///
    /// The `origin` is the footnote whose reference must be in this column: the
    /// footnote itself, or the one that contains it. It is `None` if the
    /// reference is in an earlier region.
    fn footnote(
        &mut self,
        elem: Packed<FootnoteElem>,
        regions: &mut Regions,
        flow_need: Abs,
        migratable: bool,
        origin: Option<Location>,
    ) -> FlowResult<()> {
        // Ignore reference footnotes and already processed ones.
        let loc = elem.location().unwrap();
        if elem.is_ref() || self.skipped(loc) {
            return Ok(());
        }

        // If there is already a queued spill or footnote, queue this one as
        // well. We don't want to disrupt the order. A footnote that moved must
        // not take space in this column again.
        self.displaced |= self.moved_footnotes.contains(&loc);
        let area = &mut self.column_insertions;
        if self.footnote_spill.is_some()
            || !self.footnote_queue.is_empty()
            || self.moved_footnotes.contains(&loc)
        {
            self.footnote_queue.push((elem, origin));
            return Ok(());
        }

        // If there weren't any footnotes so far, account for the footnote
        // separator.
        let mut separator = None;
        let mut separator_need = Abs::zero();
        if area.footnotes.is_empty() {
            let frame =
                layout_footnote_separator(self.engine, self.config, regions.base())?;
            separator_need += self.config.footnote.clearance + frame.height();
            separator = Some(frame);
        }

        // Prepare regions for the footnote.
        let mut pod = *regions;
        pod.expand.y = false;
        pod.size.y -= flow_need + separator_need + self.config.footnote.gap;
        let mut pod_height = pod.size.y;

        // The next columns also have a separator above the rest of the footnote.
        let mut backlog = vec![];
        if self.corrects() {
            let need = self.separator_space(regions.base())? + self.config.footnote.gap;
            backlog.extend(pod.backlog.iter().map(|&height| below(height, need)));
            pod.backlog = &backlog;
            pod.last = pod.last.map(|height| below(height, need));
        }

        // Layout the footnote entry. It leaves space for the text, if its first
        // line has a place in the rest.
        let most = self.height
            - self.column_insertions.height()
            - self.room
            - separator_need
            - self.config.footnote.gap;
        let mut frames = vec![];
        if !self.room.is_zero() && most < pod.size.y {
            let size = Size::new(pod.size.x, most);
            let pod = Regions { size, ..pod };
            frames = layout_footnote(self.engine, self.config, &elem, pod)?.into_frames();
            if frames.first().is_some_and(|frame| !frame.is_empty()) {
                pod_height = most;
            } else {
                frames.clear();
            }
        }
        if frames.is_empty() {
            frames = layout_footnote(self.engine, self.config, &elem, pod)?.into_frames();
        }

        // Find nested footnotes in the entry. The references in the rest of the
        // entry are in the next columns, and so are their footnotes.
        let nested = if self.corrects() {
            find_in_frame::<FootnoteElem>(&frames[0])
        } else {
            find_in_frames::<FootnoteElem>(&frames)
        };

        // Check if there are any non-empty frames.
        let exist_non_empty_frame = frames.iter().any(|f| !f.is_empty());

        // Extract the first frame.
        let hash = typst_utils::hash128(&frames[..1]);
        let mut iter = frames.into_iter();
        let first = iter.next().unwrap();
        let note_need = self.config.footnote.gap + first.height();

        // If the first frame is empty, then none of its content fit. If
        // possible, we then migrate the origin frame to the next region to
        // uphold the footnote invariant (that marker and entry are on the same
        // page). If not, we just queue the footnote for the next page, but
        // only if that would actually make a difference (that is, if the
        // footnote isn't alone in the page after not fitting in any previous
        // pages, as it probably won't ever fit then).
        //
        // Note that a non-zero flow need also indicates that queueing would
        // make a difference, because the flow need is subtracted from the
        // available height in the entry's pod even if what caused that need
        // wasn't considered for the input `regions`. For example, floats just
        // pass the `regions` they received along to their footnotes, which
        // don't take into account the space occupied by the floats themselves,
        // but they do indicate their footnotes have a non-zero flow need, so
        // queueing them can matter as, in the following pages, the flow need
        // will be set to zero and the footnote will be alone in the page.
        // Then, `may_progress()` will also be false (this time, correctly) and
        // the footnote is laid out, as queueing wouldn't improve the lack of
        // space anymore and would result in an infinite loop.
        //
        // However, it is worth noting that migration does take into account
        // the original region, before inserting what prompted the flow need.
        // Logically, if moving the original frame can't improve the lack of
        // space, then migration should be inhibited. The space occupied by the
        // original frame is not relevant for that check. Therefore,
        // `regions.may_progress()` must still be checked separately for
        // migration, regardless of the presence of flow need.
        if first.is_empty() && exist_non_empty_frame {
            if migratable && regions.may_progress() {
                return Err(Stop::Finish(false));
            } else if regions.may_progress() || !flow_need.is_zero() {
                self.footnote_queue.push((elem, origin));
                return Ok(());
            }
        }

        // Save the separator.
        let area = &mut self.column_insertions;
        if let Some(frame) = separator {
            area.push_footnote_separator(self.config, frame);
            regions.size.y -= separator_need;
        }

        // Save the footnote's frame.
        area.push_footnote(
            self.config,
            Footnote { frame: first, loc: Some(loc), origin },
        );
        regions.size.y -= note_need;

        // Save the spill.
        if !iter.as_slice().is_empty() {
            self.footnote_spill = Some(FootnoteSpill {
                note: elem,
                full: regions.full,
                heights: vec![pod_height],
                hash: Some(hash),
                frames: iter,
            });
        }

        // Lay out nested footnotes. The outer footnote is already in place, so
        // the frame's origin element can't migrate anymore. A nested footnote
        // that doesn't fit is queued.
        let migratable = migratable && !self.corrects();
        for (_, note) in nested {
            match self.footnote(note, regions, flow_need, migratable, origin) {
                // This footnote was already processed or queued.
                Ok(_) => {}
                // Footnotes always request a relayout when processed for the
                // first time, so we ignore a relayout request since we're
                // about to do so afterwards. Without this check, the first
                // inner footnote interrupts processing of the following ones.
                Err(Stop::Relayout(_)) => {}
                // Either of
                // - A `Stop::Finish` indicating that the frame's origin element
                //   should migrate, only without the corrections.
                // - A fatal error.
                err => return err,
            }
        }

        // Since we laid out a footnote, we need a relayout.
        Err(Stop::Relayout(PlacementScope::Column))
    }

    /// Handles spillover from a footnote.
    fn footnote_spill(
        &mut self,
        mut spill: FootnoteSpill,
        regions: Regions,
    ) -> SourceResult<()> {
        let base = regions.base();
        if self.corrects() {
            let need = self.separator_space(base)? + self.config.footnote.gap;
            spill.fit(self.engine, self.config, regions, need, self.room)?;
        }

        // Create and save the separator.
        let area = &mut self.column_insertions;
        let separator = layout_footnote_separator(self.engine, self.config, base)?;
        area.push_footnote_separator(self.config, separator);

        // Save the footnote's frame.
        let frame = spill.frames.next().unwrap();
        if self.corrects() {
            let nested = find_in_frame::<FootnoteElem>(&frame);
            let queued = std::mem::take(&mut self.work.footnotes);
            self.work.footnotes =
                nested.into_iter().map(|(_, note)| note).chain(queued).collect();
        }
        let area = &mut self.column_insertions;
        area.push_footnote(self.config, Footnote { frame, loc: None, origin: None });

        // Save the spill.
        if !spill.frames.as_slice().is_empty() {
            self.footnote_spill = Some(spill);
        }

        Ok(())
    }

    /// The space of the footnote separator.
    fn separator_space(&mut self, base: Size) -> SourceResult<Abs> {
        let frame = layout_footnote_separator(self.engine, self.config, base)?;
        Ok(self.config.footnote.clearance + frame.height())
    }

    /// Whether the current column has footnotes, and the text needs a count.
    pub fn counts_lines(&self) -> bool {
        self.corrects() && !self.column_insertions.footnotes.is_empty()
    }

    /// Takes the footnotes out of the column whose reference is not in it, and
    /// returns whether the column needs another layout.
    ///
    /// A footnote takes space from the text. So its reference can move to a
    /// later region after the footnote is in place, for example because a
    /// heading must stay with the next paragraph. The footnote must then move
    /// too. Otherwise, it comes before its reference.
    fn move_footnotes(&mut self, inner: &Frame) -> bool {
        let area = &self.column_insertions;
        if !self.corrects()
            || self.moved_footnotes.is_empty()
                && self.footnote_queue.is_empty()
                && area.footnotes.iter().all(|note| note.origin.is_none())
        {
            return false;
        }

        let floats = || {
            [area, &self.page_insertions]
                .into_iter()
                .flat_map(|area| area.top_floats.iter().chain(&area.bottom_floats))
        };
        let mut notes = find_in_frame::<FootnoteElem>(inner);
        for (_, frame) in floats() {
            find_in_frame_impl(&mut notes, frame, Abs::zero());
        }

        let references: FxHashSet<_> =
            notes.iter().filter_map(|(_, note)| note.location()).collect();
        let lost: FxHashSet<_> = area
            .footnotes
            .iter()
            .filter_map(|note| note.origin)
            .filter(|origin| !references.contains(origin))
            .collect();

        let has_content = has_content(inner) || floats().next().is_some();
        if lost.is_empty() && !has_content && !self.reserved.is_zero() {
            // Don't leave the column empty to keep space for the footnotes.
            self.reserved = Abs::zero();
            return true;
        }

        if lost.is_empty() {
            // Only a footnote with a reference in this column waits for the next
            // region. The footnotes keep the order of their references.
            let order: FxHashMap<_, _> = notes
                .iter()
                .enumerate()
                .filter_map(|(i, (_, note))| Some((note.location()?, i)))
                .collect();
            self.footnote_queue
                .retain(|(_, origin)| origin.is_none_or(|loc| order.contains_key(&loc)));
            self.footnote_queue
                .sort_by_key(|(_, origin)| origin.map(|loc| order[&loc]));
            self.moved_footnotes.retain(|loc| !order.contains_key(loc));
            return false;
        }

        // A reference moves only one time, and only if there is other content.
        // Otherwise, the footnote and its reference could move without an end.
        let movable = has_content && self.work.moved_footnotes.is_disjoint(&lost);

        if self.footnote_spill.is_some()
            && area
                .footnotes
                .iter()
                .rfind(|note| note.loc.is_some())
                .is_some_and(|note| note.origin.is_some_and(|loc| lost.contains(&loc)))
        {
            self.footnote_spill = None;
        }

        let before = self.column_insertions.height();
        self.column_insertions.remove_footnotes(self.config, &lost);
        if movable {
            self.reserved += before - self.column_insertions.height();
        }
        self.footnote_queue
            .retain(|(_, origin)| origin.is_none_or(|loc| !lost.contains(&loc)));
        self.moved_footnotes.extend(lost);
        true
    }

    /// The space of the footnotes whose references are in this column. If the
    /// references move to the next region, the footnotes move too.
    pub fn footnote_space(&self) -> Abs {
        let area = &self.column_insertions;
        let mut space = area
            .footnotes
            .iter()
            .filter(|note| note.origin.is_some())
            .map(|note| self.config.footnote.gap + note.frame.height())
            .sum();
        if let Some(separator) = &area.footnote_separator
            && area.footnotes.iter().all(|note| note.origin.is_some())
        {
            space += self.config.footnote.clearance + separator.height();
        }
        space
    }

    /// Whether the layout uses the corrections that change pages.
    pub fn corrects(&self) -> bool {
        self.engine.library.corrections
    }

    /// Checks whether an insertion was already processed and doesn't need to be
    /// handled again.
    fn skipped(&self, loc: Location) -> bool {
        self.work.skips.contains(&loc)
            || self.page_insertions.contains(loc)
            || self.column_insertions.contains(loc)
    }

    /// The amount of width needed by insertions.
    pub fn insertion_width(&self) -> Abs {
        self.column_insertions.width.max(self.page_insertions.width)
    }
}

/// Lay out the footnote separator, typically a line.
fn layout_footnote_separator(
    engine: &mut Engine,
    config: &Config,
    base: Size,
) -> SourceResult<Frame> {
    crate::layout_frame(
        engine,
        &config.footnote.separator,
        Locator::root(),
        config.shared,
        Region::new(base, Axes::new(config.footnote.expand, false)),
    )
}

/// Lay out a footnote.
fn layout_footnote(
    engine: &mut Engine,
    config: &Config,
    elem: &Packed<FootnoteElem>,
    pod: Regions,
) -> SourceResult<Fragment> {
    let loc = elem.location().unwrap();
    crate::layout_fragment(
        engine,
        &FootnoteEntry::new(elem.clone())
            .pack()
            .spanned(elem.span())
            // We attach a well-known derived location to the entry so that the
            // note can link to this entry without first querying for it.
            .located(loc.variant(1)),
        Locator::synthesize(loc),
        config.shared,
        pod,
    )
    .map(|mut fragment| {
        for frame in &mut fragment {
            frame.set_parent(FrameParent::new(loc, Inherit::No));
        }
        fragment
    })
}

/// The rest of a height below something. A column that is too small for both of
/// them keeps its full height, because the content must be somewhere.
fn below(height: Abs, need: Abs) -> Abs {
    if height > need { height - need } else { height }
}

/// The rest of a footnote that continues in the next column.
#[derive(Clone)]
pub struct FootnoteSpill {
    note: Packed<FootnoteElem>,
    /// The full height of the column with the reference.
    full: Abs,
    /// The heights that the footnote had in the columns before.
    heights: Vec<Abs>,
    /// The hash of the frames in the columns before. This is `None` if the heights
    /// of the frames are not known.
    hash: Option<u128>,
    /// The rest of the frames. They have the heights that were expected when the
    /// footnote started.
    frames: std::vec::IntoIter<Frame>,
}

impl FootnoteSpill {
    /// Lays out the next frame again for the height of this column.
    ///
    /// Each column keeps the `need` of the separator free, and this column also
    /// keeps the `room` for the text free.
    fn fit(
        &mut self,
        engine: &mut Engine,
        config: &Config,
        regions: Regions,
        need: Abs,
        room: Abs,
    ) -> SourceResult<()> {
        let Some(hash) = self.hash else { return Ok(()) };
        let before = self.heights.len();
        self.heights.push(below(regions.size.y, need + room));
        let backlog: Vec<_> = self.heights[1..]
            .iter()
            .copied()
            .chain(regions.backlog.iter().map(|&next| below(next, need)))
            .collect();
        let pod = Regions {
            size: Size::new(regions.size.x, self.heights[0]),
            expand: Axes::new(regions.expand.x, false),
            full: self.full,
            backlog: &backlog,
            last: regions.last.map(|last| below(last, need)),
        };

        // The new frames must continue the text of the columns before.
        let mut frames = layout_footnote(engine, config, &self.note, pod)?.into_frames();
        self.hash = (frames.len() > before
            && !frames[before].is_empty()
            && typst_utils::hash128(&frames[..before]) == hash)
            .then(|| typst_utils::hash128(&frames[..=before]));
        if self.hash.is_some() {
            self.frames = frames.split_off(before).into_iter();
        }
        Ok(())
    }
}

/// A footnote in the bottom area.
struct Footnote {
    frame: Frame,
    /// The location of the footnote. This is `None` for the rest of a footnote
    /// from the previous region.
    loc: Option<Location>,
    /// The footnote whose reference must be in the same column.
    origin: Option<Location>,
}

/// A list of insertions.
#[derive(Default)]
struct Insertions<'a, 'b> {
    top_floats: Vec<(&'b PlacedChild<'a>, Frame)>,
    bottom_floats: Vec<(&'b PlacedChild<'a>, Frame)>,
    footnotes: Vec<Footnote>,
    footnote_separator: Option<Frame>,
    top_size: Abs,
    bottom_size: Abs,
    width: Abs,
    skips: Vec<Location>,
}

impl<'a, 'b> Insertions<'a, 'b> {
    /// Add a float to the top or bottom area.
    fn push_float(
        &mut self,
        placed: &'b PlacedChild<'a>,
        frame: Frame,
        align_y: FixedAlignment,
    ) {
        self.width.set_max(frame.width());

        let amount = frame.height() + placed.clearance;
        let pair = (placed, frame);

        if align_y == FixedAlignment::Start {
            self.top_size += amount;
            self.top_floats.push(pair);
        } else {
            self.bottom_size += amount;
            self.bottom_floats.push(pair);
        }
    }

    /// Add a footnote to the bottom area.
    fn push_footnote(&mut self, config: &Config, note: Footnote) {
        self.width.set_max(note.frame.width());
        self.bottom_size += config.footnote.gap + note.frame.height();
        self.footnotes.push(note);
    }

    /// Remove the footnotes that have one of these origins, and the separator if
    /// no footnote stays.
    fn remove_footnotes(&mut self, config: &Config, origins: &FxHashSet<Location>) {
        self.footnotes.retain(|note| {
            let keep = note.origin.is_none_or(|loc| !origins.contains(&loc));
            if !keep {
                self.bottom_size -= config.footnote.gap + note.frame.height();
            }
            keep
        });
        if self.footnotes.is_empty()
            && let Some(separator) = self.footnote_separator.take()
        {
            self.bottom_size -= config.footnote.clearance + separator.height();
        }
    }

    /// Whether the float or footnote is one of the insertions.
    fn contains(&self, loc: Location) -> bool {
        self.skips.contains(&loc)
            || self.footnotes.iter().any(|note| note.loc == Some(loc))
    }

    /// Add a footnote separator to the bottom area.
    fn push_footnote_separator(&mut self, config: &Config, frame: Frame) {
        self.width.set_max(frame.width());
        self.bottom_size += config.footnote.clearance + frame.height();
        self.footnote_separator = Some(frame);
    }

    /// The combined height of the top and bottom area (including clearances).
    /// Subtracting this from the total region size yields the available space
    /// for distribution.
    fn height(&self) -> Abs {
        self.top_size + self.bottom_size
    }

    /// Produce a frame for the full region based on the `inner` frame produced
    /// by distribution or column layout.
    fn finalize(self, work: &mut Work, config: &Config, inner: Frame) -> Frame {
        work.extend_skips(&self.skips);
        work.extend_skips(
            &self.footnotes.iter().filter_map(|note| note.loc).collect::<Vec<_>>(),
        );

        if self.top_floats.is_empty()
            && self.bottom_floats.is_empty()
            && self.footnote_separator.is_none()
            && self.footnotes.is_empty()
        {
            return inner;
        }

        let size = inner.size() + Size::with_y(self.height());

        let mut output = Frame::soft(size);
        let mut offset_top = Abs::zero();
        let mut offset_bottom = size.y - self.bottom_size;

        for (placed, frame) in self.top_floats {
            let x = placed.align_x.position(size.x - frame.width());
            let y = offset_top;
            let delta = placed.delta.zip_map(size, Rel::relative_to).to_point();
            offset_top += frame.height() + placed.clearance;
            output.push_frame(Point::new(x, y) + delta, frame);
        }

        // Technically, if the flow has floats and footnotes, it's probably not
        // going to be within a block but correspond to the main page flow,
        // where the baseline doesn't matter. However, we'd keep the baseline
        // correct anyways in case future enhancements enable deeper
        // manipulation of this flow.
        if inner.has_baseline() {
            output.set_baseline(self.top_size + inner.baseline());
        }

        output.push_frame(Point::with_y(self.top_size), inner);

        // We put floats first and then footnotes. This differs from what LaTeX
        // does and is a little inconsistent w.r.t column vs page floats (page
        // floats are below footnotes because footnotes are per column), but
        // it's what most people (including myself) seem to intuitively expect.
        // We experimented with the LaTeX ordering in 0.12.0-rc1, but folks were
        // surprised and considered this strange. In LaTeX, it can be changed
        // with `\usepackage[bottom]{footmisc}`. We could also consider adding
        // configuration in the future.
        for (placed, frame) in self.bottom_floats {
            offset_bottom += placed.clearance;
            let x = placed.align_x.position(size.x - frame.width());
            let y = offset_bottom;
            let delta = placed.delta.zip_map(size, Rel::relative_to).to_point();
            offset_bottom += frame.height();
            output.push_frame(Point::new(x, y) + delta, frame);
        }

        if let Some(frame) = self.footnote_separator {
            offset_bottom += config.footnote.clearance;
            let y = offset_bottom;
            offset_bottom += frame.height();
            output.push_frame(Point::with_y(y), frame);
        }

        for Footnote { frame, .. } in self.footnotes {
            offset_bottom += config.footnote.gap;
            let y = offset_bottom;
            offset_bottom += frame.height();
            output.push_frame(Point::with_y(y), frame);
        }

        output
    }
}

/// Lay out the given collected lines' line numbers to an output frame.
///
/// The numbers are placed either on the left margin (left border of the frame)
/// or on the right margin (right border). Before they are placed, a line number
/// counter reset is inserted if we're in the first column of the page being
/// currently laid out and the user requested for line numbers to be reset at
/// the start of every page.
fn layout_line_numbers(
    engine: &mut Engine,
    config: &Config,
    line_config: &LineNumberConfig,
    locator: Locator,
    column: usize,
    output: &mut Frame,
) -> SourceResult<()> {
    let mut locator = locator.split();

    // Reset page-scoped line numbers if currently at the first column.
    if column == 0 && line_config.scope == LineNumberingScope::Page {
        let reset = layout_line_number_reset(engine, config, &mut locator)?;
        output.push_frame(Point::zero(), reset);
    }

    // Find all line markers.
    let mut lines = find_in_frame::<ParLineMarker>(output);
    if lines.is_empty() {
        return Ok(());
    }

    // Assume the line numbers aren't sorted by height. They must be sorted so
    // we can deduplicate line numbers below based on vertical proximity.
    lines.sort_by_key(|&(y, _)| y);

    // Used for horizontal alignment.
    let mut max_number_width = Abs::zero();

    // This is used to skip lines that are too close together.
    let mut prev_bottom = None;

    // Buffer line number frames so we can align them horizontally later before
    // placing, based on the width of the largest line number.
    let mut line_numbers = vec![];

    // Layout the lines.
    for &(y, ref marker) in &lines {
        if prev_bottom.is_some_and(|bottom| y < bottom) {
            // Lines are too close together. Display as the same line number.
            continue;
        }

        // Layout the number and record its width in search of the maximum.
        let frame = layout_line_number(engine, config, &mut locator, &marker.numbering)?;

        // Note that this line.y is larger than the previous due to sorting.
        // Therefore, the check at the top of the loop ensures no line numbers
        // will reasonably intersect with each other. We enforce a minimum
        // spacing of 1pt between consecutive line numbers in case a zero-height
        // frame is used.
        prev_bottom = Some(y + frame.height().max(Abs::pt(1.0)));
        max_number_width.set_max(frame.width());
        line_numbers.push((y, marker, frame));
    }

    for (y, marker, frame) in line_numbers {
        // The last column will always place line numbers at the end
        // margin. This should become configurable in the future.
        let margin = {
            let opposite =
                config.columns.count >= 2 && column + 1 == config.columns.count;
            if opposite { OuterHAlignment::End } else { marker.number_margin }
                .resolve(config.shared)
        };

        // Determine how much space to leave between the column and the number.
        let clearance = match marker.number_clearance {
            Smart::Auto => line_config.default_clearance,
            Smart::Custom(rel) => rel.resolve(config.shared),
        };

        // Compute the base X position.
        let x = match margin {
            // Move the number to the left of the left edge (at 0pt) by the maximum
            // width and the clearance.
            FixedAlignment::Start => -max_number_width - clearance,
            // Move the number to the right edge and add clearance.
            FixedAlignment::End => output.width() + clearance,
            // Can't happen due to `OuterHAlignment`.
            FixedAlignment::Center => unreachable!(),
        };

        // Determine how much to shift the number due to its alignment.
        let shift = {
            let align = marker
                .number_align
                .map(|align| align.resolve(config.shared))
                .unwrap_or_else(|| margin.inv());
            align.position(max_number_width - frame.width())
        };

        // Compute the final position of the number and add it to the output.
        let pos = Point::new(x + shift, y);
        output.push_frame(pos, frame);
    }

    Ok(())
}

/// Creates a frame that resets the line number counter.
fn layout_line_number_reset(
    engine: &mut Engine,
    config: &Config,
    locator: &mut SplitLocator,
) -> SourceResult<Frame> {
    let counter = Counter::of(ParLineMarker::ELEM);
    let update = CounterUpdate::Set(CounterState::init(false));
    let content = counter.update(Span::detached(), update);
    crate::layout_frame(
        engine,
        &content,
        locator.next(&()),
        config.shared,
        Region::new(Axes::splat(Abs::zero()), Axes::splat(false)),
    )
}

/// Layout the line number associated with the given line marker.
///
/// Produces a counter update and counter display with counter key
/// `ParLineMarker`. We use `ParLineMarker` as it is an element which is not
/// exposed to the user and we don't want to expose the line number counter at
/// the moment, given that its semantics are inconsistent with that of normal
/// counters (the counter is updated based on height and not on frame order /
/// layer). When we find a solution to this, we should switch to a counter on
/// `ParLine` instead, thus exposing the counter as `counter(par.line)` to the
/// user.
fn layout_line_number(
    engine: &mut Engine,
    config: &Config,
    locator: &mut SplitLocator,
    numbering: &Numbering,
) -> SourceResult<Frame> {
    let counter = Counter::of(ParLineMarker::ELEM);
    let update = CounterUpdate::Step(NonZeroUsize::ONE);
    let numbering = Smart::Custom(numbering.clone());

    // Combine counter update and display into the content we'll layout.
    let content = Content::sequence(vec![
        counter.clone().update(Span::detached(), update),
        CounterDisplayElem::new(counter, numbering, false).pack(),
    ]);
    let content = content.artifact(ArtifactKind::LineNumber);

    // Layout the number.
    let mut frame = crate::layout_frame(
        engine,
        &content,
        locator.next(&()),
        config.shared,
        Region::new(Axes::splat(Abs::inf()), Axes::splat(false)),
    )?;

    // Ensure the baseline of the line number aligns with the line's baseline.
    frame.translate(Point::with_y(-frame.baseline()));

    Ok(frame)
}

/// Collect all matching elements and their vertical positions in the frame.
///
/// On each subframe we encounter, we add that subframe's position to `prev_y`,
/// until we reach a tag, at which point we add the tag's position and finish.
/// That gives us the absolute height of the tag from the start of the root
/// frame.
fn find_in_frame<T: NativeElement>(frame: &Frame) -> Vec<(Abs, Packed<T>)> {
    let mut output = vec![];
    find_in_frame_impl(&mut output, frame, Abs::zero());
    output
}

/// Collect all matching elements and their vertical positions in the frames.
fn find_in_frames<T: NativeElement>(frames: &[Frame]) -> Vec<(Abs, Packed<T>)> {
    let mut output = vec![];
    for frame in frames {
        find_in_frame_impl(&mut output, frame, Abs::zero());
    }
    output
}

fn find_in_frame_impl<T: NativeElement>(
    output: &mut Vec<(Abs, Packed<T>)>,
    frame: &Frame,
    y_offset: Abs,
) {
    for (pos, item) in frame.items() {
        let y = y_offset + pos.y;
        match item {
            FrameItem::Group(group) => find_in_frame_impl(output, &group.frame, y),
            FrameItem::Tag(Tag::Start(elem, _)) => {
                if let Some(elem) = elem.to_packed::<T>() {
                    output.push((y, elem.clone()));
                }
            }
            _ => {}
        }
    }
}

/// Whether something in the frame is visible.
fn has_content(frame: &Frame) -> bool {
    frame.items().any(|(_, item)| match item {
        FrameItem::Group(group) => has_content(&group.frame),
        FrameItem::Link(..) | FrameItem::Tag(_) => false,
        _ => true,
    })
}
