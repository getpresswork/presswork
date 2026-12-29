// Presswork changed this file. Refer to third-party/typst/README.md.
use ecow::{EcoVec, eco_vec};
use typst_library::diag::SourceResult;
use typst_library::engine::check_stop;
use typst_library::introspection::Tag;
use typst_library::layout::{
    Abs, Axes, FixedAlignment, Fr, Frame, FrameItem, Point, Region, RegionEnd,
    RegionEndCause, Regions, Rel, Size,
};
use typst_syntax::Span;
use typst_utils::Numeric;

use super::{
    Child, ColumnText, Composer, FlowMode, FlowResult, LineChild, MultiChild, MultiSpill,
    Origin, PlacedChild, SingleChild, Stop, Work,
};

/// Distributes as many children as fit from `composer.work` into the first
/// region and returns the resulting frame.
pub fn distribute(composer: &mut Composer, regions: Regions) -> FlowResult<Frame> {
    let mut distributor = Distributor {
        composer,
        regions,
        items: vec![],
        sticky: None,
        stickable: None,
        blocked: None,
    };
    let init = distributor.snapshot();
    let forced = match distributor.run() {
        Ok(()) => distributor.composer.work.done(),
        Err(Stop::Finish(forced)) => forced,
        Err(err) => return Err(err),
    };
    // The space of the footnotes that moved is not for the content, but it is
    // part of the region.
    let size = regions.size + Size::with_y(distributor.composer.reserved);
    let region = Region::new(size, regions.expand);
    distributor.finalize(region, init, forced)
}

/// State for distribution.
///
/// See [Composer] regarding lifetimes.
struct Distributor<'a, 'b, 'x, 'y, 'z> {
    /// The composer that is used to handle insertions.
    composer: &'z mut Composer<'a, 'b, 'x, 'y>,
    /// Regions which are continuously shrunk as new items are added.
    regions: Regions<'z>,
    /// Already laid out items, not yet aligned.
    items: Vec<Item<'a, 'b>>,
    /// A snapshot which can be restored to migrate a suffix of sticky blocks to
    /// the next region.
    sticky: Option<DistributionSnapshot<'a, 'b>>,
    /// Whether the current group of consecutive sticky blocks are still sticky
    /// and may migrate with the attached frame. This is `None` while we aren't
    /// processing sticky blocks. On the first sticky block, this will become
    /// `Some(true)` if migrating sticky blocks as usual would make a
    /// difference - this is given by `regions.may_progress()`. Otherwise, it
    /// is set to `Some(false)`, which is usually the case when the first
    /// sticky block in the group is at the very top of the page (then,
    /// migrating it would just lead us back to the top of the page, leading
    /// to an infinite loop). In that case, all sticky blocks of the group are
    /// also disabled, until this is reset to `None` on the first non-sticky
    /// frame we find.
    ///
    /// While this behavior of disabling stickiness of sticky blocks at the
    /// very top of the page may seem non-ideal, it is only problematic (that
    /// is, may lead to orphaned sticky blocks / headings) if the combination
    /// of 'sticky blocks + attached frame' doesn't fit in one page, in which
    /// case there is nothing Typst can do to improve the situation, as sticky
    /// blocks are supposed to always be in the same page as the subsequent
    /// frame, but that is impossible in that case, which is thus pathological.
    stickable: Option<bool>,
    /// Why the region ended, if there is more content.
    blocked: Option<Blocked>,
}

/// The content that has no place in the region.
struct Blocked {
    cause: RegionEndCause,
    /// The free space at the time that the content did not fit.
    left: Abs,
    need: Option<Abs>,
    next: EcoVec<Span>,
}

impl Blocked {
    /// All content has a place.
    fn end() -> Self {
        Self {
            cause: RegionEndCause::End,
            left: Abs::zero(),
            need: None,
            next: EcoVec::new(),
        }
    }
}

/// A snapshot of the distribution state.
struct DistributionSnapshot<'a, 'b> {
    work: Work<'a, 'b>,
    items: usize,
}

/// A laid out item in a distribution.
enum Item<'a, 'b> {
    /// An introspection tag.
    Tag(&'a Tag),
    /// Absolute spacing and its weakness level.
    Abs(Abs, u8, Origin),
    /// Fractional spacing or a fractional block.
    Fr(Fr, u8, Result<&'b SingleChild<'a>, Origin>),
    /// A frame for a laid out line or block, and what it is.
    Frame(Frame, Axes<FixedAlignment>, FrameKind),
    /// A frame for an absolutely (not floatingly) placed child.
    Placed(Frame, &'b PlacedChild<'a>),
}

/// The content of a frame in a distribution.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum FrameKind {
    /// A line of a paragraph.
    Line,
    /// A block.
    Block,
    /// A block that must stay with the next one, for example a heading.
    Sticky,
}

impl FrameKind {
    /// The number of lines of text in a frame of this kind.
    fn lines(self, frame: &Frame) -> usize {
        match self {
            Self::Line => 1,
            Self::Block => text_lines(frame),
            Self::Sticky => 0,
        }
    }
}

/// The number of lines of text in a frame. Text on almost the same baseline, for
/// example a superscript, is on the same line.
fn text_lines(frame: &Frame) -> usize {
    fn collect(frame: &Frame, y: Abs, texts: &mut Vec<(Abs, Abs)>) {
        for (pos, item) in frame.items() {
            match item {
                FrameItem::Group(group) => collect(&group.frame, y + pos.y, texts),
                FrameItem::Text(text) => texts.push((y + pos.y, text.size)),
                _ => {}
            }
        }
    }

    let mut texts = vec![];
    collect(frame, Abs::zero(), &mut texts);
    texts.sort();
    let mut last = None;
    texts
        .into_iter()
        .filter(|&(y, size)| {
            let before = last.replace(y);
            before.is_none_or(|before| y - before > 0.6 * size)
        })
        .count()
}

impl Item<'_, '_> {
    /// Whether this item should be migrated to the next region if the region
    /// consists solely of such items.
    fn migratable(&self) -> bool {
        match self {
            Self::Tag(_) => true,
            Self::Frame(frame, ..) => {
                frame.size().is_zero()
                    && frame.items().all(|(_, item)| {
                        matches!(item, FrameItem::Link(_, _) | FrameItem::Tag(_))
                    })
            }
            Self::Placed(_, placed) => !placed.float,
            _ => false,
        }
    }
}

/// Whether a frame has no height and shows nothing. Each frame of a linked block
/// has the area of the link, also a frame without content.
fn only_has_links(frame: &Frame) -> bool {
    frame.height().is_zero()
        && frame.items().all(|(_, item)| matches!(item, FrameItem::Link(..)))
}

impl<'a, 'b> Distributor<'a, 'b, '_, '_, '_> {
    /// Distributes content into the region.
    fn run(&mut self) -> FlowResult<()> {
        // First, handle spill of a breakable block.
        if let Some(spill) = self.composer.work.spill.take() {
            self.multi_spill(spill)?;
        }

        // If spill are taken care of, process children until no space is left
        // or no children are left.
        while let Some(child) = self.composer.work.head() {
            self.child(child)?;
            self.composer.work.advance();
        }

        Ok(())
    }

    /// Processes a single child.
    ///
    /// - Returns `Ok(())` if the child was successfully processed.
    /// - Returns `Err(Stop::Finish)` if a region break should be triggered.
    /// - Returns `Err(Stop::Relayout(_))` if the region needs to be relayouted
    ///   due to an insertion (float/footnote).
    /// - Returns `Err(Stop::Error(_))` if there was a fatal error.
    fn child(&mut self, child: &'b Child<'a>) -> FlowResult<()> {
        check_stop();
        match child {
            Child::Tag(tag) => self.tag(tag),
            Child::Rel(amount, weakness, origin) => {
                self.rel(*amount, *weakness, *origin);
            }
            Child::Fr(fr, weakness, origin) => self.fr(*fr, *weakness, *origin),
            Child::Line(line) => self.line(line)?,
            Child::Single(single) => self.single(single)?,
            Child::Multi(multi) => self.multi(multi)?,
            Child::Placed(placed) => self.placed(placed)?,
            Child::Flush => self.flush()?,
            Child::Break(weak) => self.break_(*weak)?,
        }
        Ok(())
    }

    /// Processes a tag.
    fn tag(&mut self, tag: &'a Tag) {
        self.composer.work.tags.push(tag);
    }

    /// Generate items for pending tags.
    fn flush_tags(&mut self) {
        if !self.composer.work.tags.is_empty() {
            let tags = &mut self.composer.work.tags;
            self.items.extend(tags.iter().copied().map(Item::Tag));
            tags.clear();
        }
    }

    /// Processes relative spacing.
    fn rel(&mut self, amount: Rel<Abs>, weakness: u8, origin: Origin) {
        let amount = amount.relative_to(self.regions.base().y);
        if weakness > 0 && !self.keep_weak_rel_spacing(amount, weakness, origin) {
            return;
        }

        self.regions.size.y -= amount;
        self.items.push(Item::Abs(amount, weakness, origin));
    }

    /// Processes fractional spacing.
    fn fr(&mut self, fr: Fr, weakness: u8, origin: Origin) {
        if weakness > 0 && !self.keep_weak_fr_spacing(fr, weakness, origin) {
            return;
        }

        // If we decided to keep the fr spacing, it's safe to trim previous
        // spacing as no stronger fr spacing can exist.
        self.trim_spacing();

        self.items.push(Item::Fr(fr, weakness, Err(origin)));
    }

    /// Decides whether to keep weak spacing based on previous items. If there
    /// is a preceding weak spacing, it might be patched in place.
    fn keep_weak_rel_spacing(
        &mut self,
        amount: Abs,
        weakness: u8,
        origin: Origin,
    ) -> bool {
        for item in self.items.iter_mut().rev() {
            match *item {
                // When previous weak relative spacing exists that's at most as
                // weak, we reuse the old item, set it to the maximum of both,
                // and discard the new item.
                Item::Abs(prev_amount, prev_weakness @ 1.., _) => {
                    if weakness <= prev_weakness
                        && (weakness < prev_weakness || amount > prev_amount)
                    {
                        self.regions.size.y -= amount - prev_amount;
                        *item = Item::Abs(amount, weakness, origin);
                    }
                    return false;
                }
                // These are "peeked beyond" for spacing collapsing purposes.
                Item::Tag(_) | Item::Abs(_, 0, _) | Item::Placed(..) => {}
                // Any kind of fractional spacing destructs weak relative
                // spacing.
                Item::Fr(.., Err(_)) => return false,
                // These naturally support the spacing.
                Item::Frame(..) | Item::Fr(.., Ok(_)) => return true,
            }
        }
        false
    }

    /// Decides whether to keep weak fractional spacing based on previous items.
    /// If there is a preceding weak spacing, it might be patched in place.
    fn keep_weak_fr_spacing(&mut self, fr: Fr, weakness: u8, origin: Origin) -> bool {
        for item in self.items.iter_mut().rev() {
            match *item {
                // When previous weak fr spacing exists that's at most as weak,
                // we reuse the old item, set it to the maximum of both, and
                // discard the new item.
                Item::Fr(prev_fr, prev_weakness @ 1.., Err(_)) => {
                    if weakness <= prev_weakness
                        && (weakness < prev_weakness || fr > prev_fr)
                    {
                        *item = Item::Fr(fr, weakness, Err(origin));
                    }
                    return false;
                }
                // These are "peeked beyond" for spacing collapsing purposes.
                // Weak absolute spacing, in particular, will be trimmed once
                // we push the fractional spacing.
                Item::Tag(_) | Item::Abs(..) | Item::Placed(..) => {}
                // For weak + strong fr spacing, we keep both, same as for
                // weak + strong rel spacing.
                Item::Fr(.., Err(_)) => return true,
                // These naturally support the spacing.
                Item::Frame(..) | Item::Fr(.., Ok(_)) => return true,
            }
        }
        false
    }

    /// Trims trailing weak spacing from the items.
    fn trim_spacing(&mut self) {
        for (i, item) in self.items.iter().enumerate().rev() {
            match *item {
                Item::Abs(amount, 1.., _) => {
                    self.regions.size.y += amount;
                    self.items.remove(i);
                    break;
                }
                Item::Fr(_, 1.., Err(_)) => {
                    self.items.remove(i);
                    break;
                }
                Item::Tag(_) | Item::Abs(..) | Item::Placed(..) => {}
                Item::Frame(..) | Item::Fr(..) => break,
            }
        }
    }

    /// The amount of trailing weak spacing.
    fn weak_spacing(&mut self) -> Abs {
        for item in self.items.iter().rev() {
            match *item {
                Item::Abs(amount, 1.., _) => return amount,
                Item::Tag(_) | Item::Abs(..) | Item::Placed(..) => {}
                Item::Frame(..) | Item::Fr(..) => break,
            }
        }
        Abs::zero()
    }

    /// Processes a line of a paragraph.
    fn line(&mut self, line: &'b LineChild) -> FlowResult<()> {
        // If the line doesn't fit and a followup region may improve things,
        // finish the region.
        if !self.regions.size.y.fits(line.frame.height()) && self.regions.may_progress() {
            let need = Some(line.frame.height());
            return Err(self.block(RegionEndCause::Line, need, line.span()));
        }

        // If the line's need, which includes its own height and that of
        // following lines grouped by widow/orphan prevention, does not fit into
        // the current region, but does fit into the next region, finish the
        // region.
        let improvable = self
            .regions
            .iter()
            .nth(1)
            .is_some_and(|region| region.y.fits(line.need));
        if !self.regions.size.y.fits(line.need) && improvable {
            return Err(self.block(RegionEndCause::Lines, Some(line.need), line.span()));
        }

        // A footnote in this line must leave space for the full group of lines.
        // Otherwise, the group moves to the next region without the footnote.
        let height = line.frame.height();
        let need = if improvable && self.composer.corrects() {
            line.need.max(height)
        } else {
            height
        };

        // The footnote of the next line can move that line to the next region.
        // The lines that must stay with it then move too, like a sticky block.
        let sticky = self.composer.corrects()
            && line.group.is_some_and(|group| {
                self.regions.iter().nth(1).is_some_and(|region| region.y.fits(group))
            });
        let kind = FrameKind::Line;
        self.frame(line.frame.clone(), line.align, kind, sticky, false, need, line.span())
    }

    /// Processes an unbreakable block.
    fn single(&mut self, single: &'b SingleChild<'a>) -> FlowResult<()> {
        // Lay out the block.
        let frame = single.layout(
            self.composer.engine,
            Region::new(self.regions.base(), self.regions.expand),
        )?;

        // Handle fractionally sized blocks.
        if let Some(fr) = single.fr {
            self.footnotes(&frame, Abs::zero(), false, single.span())?;
            self.flush_tags();
            self.items.push(Item::Fr(fr, 0, Ok(single)));
            return Ok(());
        }

        // If the block doesn't fit and a followup region may improve things,
        // finish the region.
        if !self.regions.size.y.fits(frame.height()) && self.regions.may_progress() {
            let need = Some(frame.height());
            return Err(self.block(RegionEndCause::Block, need, single.span()));
        }

        let need = frame.height();
        let kind = if single.sticky { FrameKind::Sticky } else { FrameKind::Block };
        self.frame(frame, single.align, kind, single.sticky, false, need, single.span())
    }

    /// Processes a breakable block.
    fn multi(&mut self, multi: &'b MultiChild<'a>) -> FlowResult<()> {
        // Skip directly if the region is already (over)full. `line` and
        // `single` implicitly do this through their `fits` checks.
        if self.regions.is_full() {
            return Err(self.block(RegionEndCause::Block, None, multi.span()));
        }

        // Lay out the block.
        let (frame, spill) = multi.layout(self.composer.engine, self.regions)?;
        let empty =
            frame.is_empty() || (self.composer.corrects() && only_has_links(&frame));
        if empty
            && spill.as_ref().is_some_and(|s| s.exist_non_empty_frame)
            && self.regions.may_progress()
        {
            // If the first frame is empty, but there are non-empty frames in
            // the spill, the whole child should be put in the next region to
            // avoid any invisible orphans at the end of this region.
            return Err(self.block_start(&frame, multi.span()));
        }

        let need = frame.height();
        let explained = !frame.region_ends().is_empty();
        // A block that is too long for the next region is already before its next
        // part, so it must not move there.
        let sticky = multi.sticky
            && (spill.is_none()
                || !self.composer.corrects()
                || self.fits_next_region(multi)?);
        let kind = if multi.sticky { FrameKind::Sticky } else { FrameKind::Block };
        self.frame(frame, multi.align, kind, sticky, true, need, multi.span())?;

        // If the block didn't fully fit into the current region, save it into
        // the `spill` and finish the region.
        if let Some(spill) = spill {
            self.block_rest(explained, multi.span());
            self.composer.work.spill = Some(spill);
            self.composer.work.advance();
            return Err(Stop::Finish(false));
        }

        Ok(())
    }

    /// Whether the full block fits in the next region.
    fn fits_next_region(&mut self, multi: &MultiChild) -> SourceResult<bool> {
        let mut regions = self.regions;
        if !regions.may_progress() {
            return Ok(false);
        }
        regions.next();
        let (_, spill) = multi.layout(self.composer.engine, regions)?;
        Ok(spill.is_none())
    }

    /// Processes spillover from a breakable block.
    fn multi_spill(&mut self, spill: MultiSpill<'a, 'b>) -> FlowResult<()> {
        // Skip directly if the region is already (over)full.
        if self.regions.is_full() {
            self.composer.work.spill = Some(spill);
            return Err(Stop::Finish(false));
        }

        // Lay out the spilled remains.
        let align = spill.align();
        let span = spill.span();
        let (frame, rest, continues) =
            spill.clone().layout(self.composer.engine, self.regions)?;

        // If the frame doesn't continue the frame in the last region, put the
        // spill into a region that has the expected space.
        if !continues && self.composer.corrects() && self.regions.may_progress() {
            self.composer.work.spill = Some(spill);
            self.block_rest(false, span);
            return Err(Stop::Finish(false));
        }

        let need = frame.height();
        let explained = !frame.region_ends().is_empty();
        self.frame(frame, align, FrameKind::Block, false, true, need, span)?;

        // If there's still more, save it into the `spill` and finish the
        // region.
        if let Some(spill) = rest {
            self.block_rest(explained, span);
            self.composer.work.spill = Some(spill);
            return Err(Stop::Finish(false));
        }

        Ok(())
    }

    /// Processes an in-flow frame, generated from a line or block.
    ///
    /// The `need` is the height of the frame and of the content that must be in
    /// the same region.
    #[allow(clippy::too_many_arguments)]
    fn frame(
        &mut self,
        frame: Frame,
        align: Axes<FixedAlignment>,
        kind: FrameKind,
        sticky: bool,
        breakable: bool,
        need: Abs,
        span: Span,
    ) -> FlowResult<()> {
        if sticky {
            // If the frame is sticky and we haven't remembered a preceding
            // sticky element, make a checkpoint which we can restore should we
            // end on this sticky element.
            //
            // The first sticky block within consecutive sticky blocks
            // determines whether this group of sticky blocks has stickiness
            // disabled or not.
            //
            // The criteria used here is: if migrating this group of sticky
            // blocks together with the "attached" block can't improve the lack
            // of space, since we're at the start of the region, then we don't
            // do so, and stickiness is disabled (at least, for this region).
            // Otherwise, migration is allowed.
            //
            // Note that, since the whole region is checked, this ensures sticky
            // blocks at the top of a block - but not necessarily of the page -
            // can still be migrated.
            //
            // The footnotes of the sticky blocks move with them, so their space
            // doesn't count.
            let mut regions = self.regions;
            if self.composer.corrects() {
                regions.size.y += self.composer.footnote_space() + self.composer.reserved;
            }
            if self.sticky.is_none()
                && *self.stickable.get_or_insert_with(|| regions.may_progress())
            {
                self.sticky = Some(self.snapshot());
            }
        }

        // If the frame isn't sticky, we can forget a previous snapshot. We
        // interrupt a group of sticky blocks, if there was one, so we reset
        // the saved stickable check for the next group of sticky blocks.
        let interrupts = !sticky && !frame.is_empty();
        if interrupts && !self.composer.corrects() {
            self.sticky = None;
            self.stickable = None;
        }

        // Handle footnotes. If they don't fit, the frame moves to the next
        // region, and a preceding sticky block must move with it.
        self.footnotes(&frame, need, breakable, span)?;

        if interrupts {
            self.sticky = None;
            self.stickable = None;
        }

        // Push an item for the frame.
        self.regions.size.y -= frame.height();
        self.flush_tags();
        self.items.push(Item::Frame(frame, align, kind));
        Ok(())
    }

    /// Processes an absolutely or floatingly placed child.
    fn placed(&mut self, placed: &'b PlacedChild<'a>) -> FlowResult<()> {
        if placed.float {
            // If the element is floatingly placed, let the composer handle it.
            // It might require relayout because the area available for
            // distribution shrinks. We make the spacing occupied by weak
            // spacing temporarily available again because it can collapse if it
            // ends up at a break due to the float.
            let weak_spacing = self.weak_spacing();
            self.regions.size.y += weak_spacing;
            self.composer.float(
                placed,
                &self.regions,
                self.items.iter().any(|item| matches!(item, Item::Frame(..))),
                true,
            )?;
            self.regions.size.y -= weak_spacing;
        } else {
            let frame = placed.layout(self.composer.engine, self.regions.base())?;
            self.footnotes(&frame, Abs::zero(), true, Span::detached())?;
            self.flush_tags();
            self.items.push(Item::Placed(frame, placed));
        }
        Ok(())
    }

    /// Processes a float flush.
    fn flush(&mut self) -> FlowResult<()> {
        // If there are still pending floats, finish the region instead of
        // adding more content to it.
        if !self.composer.work.floats.is_empty() {
            return Err(self.block(RegionEndCause::Floats, None, Span::detached()));
        }
        Ok(())
    }

    /// Processes a column break.
    fn break_(&mut self, weak: bool) -> FlowResult<()> {
        // If there is a region to break into, break into it.
        if (!weak || !self.items.is_empty())
            && (!self.regions.backlog.is_empty() || self.regions.last.is_some())
        {
            self.composer.work.advance();
            self.block(RegionEndCause::Break, None, Span::detached());
            return Err(Stop::Finish(true));
        }
        Ok(())
    }

    /// Processes the footnotes in a frame that moves to the next region if they
    /// don't fit.
    fn footnotes(
        &mut self,
        frame: &Frame,
        need: Abs,
        breakable: bool,
        span: Span,
    ) -> FlowResult<()> {
        let result = self.composer.footnotes(&self.regions, frame, need, breakable, true);
        if let Err(Stop::Finish(_)) = result {
            return Err(self.block(RegionEndCause::Footnote, None, span));
        }
        result
    }

    /// Ends the region and keeps the reason.
    fn block(&mut self, cause: RegionEndCause, need: Option<Abs>, span: Span) -> Stop {
        self.blocked = Some(Blocked {
            cause,
            left: self.regions.size.y + self.composer.reserved,
            need,
            next: self.sources(span),
        });
        Stop::Finish(false)
    }

    /// Ends the region because the first part of a breakable block doesn't fit.
    /// The empty frame has the reason if the block contains text.
    fn block_start(&mut self, frame: &Frame, span: Span) -> Stop {
        let inner = frame.region_ends().last().map(|(_, end)| end.clone());
        let height = self.regions.size.y;
        let need = inner.as_ref().and_then(|end| Some(height + end.need? - end.size.y));
        let cause = inner.as_ref().map_or(RegionEndCause::Block, |end| end.cause);
        let stop = self.block(cause, need, span);
        if let (Some(blocked), Some(end)) = (&mut self.blocked, inner) {
            blocked.next.extend(end.next);
        }
        stop
    }

    /// Keeps the reason for the end of a region in a breakable block, if the
    /// frame of the block does not have it.
    fn block_rest(&mut self, explained: bool, span: Span) {
        if !explained {
            self.blocked = Some(Blocked {
                cause: RegionEndCause::Rest,
                left: self.regions.size.y + self.composer.reserved,
                need: None,
                next: eco_vec![span],
            });
        }
    }

    /// The sources of the elements that start before the next child, and of the
    /// child.
    fn sources(&self, child: Span) -> EcoVec<Span> {
        self.composer
            .work
            .tags
            .iter()
            .filter_map(|tag| match tag {
                Tag::Start(elem, _) => Some(elem.span()),
                Tag::End(..) => None,
            })
            .chain(std::iter::once(child))
            .filter(|span| !span.is_detached())
            .collect()
    }

    /// Arranges the produced items into an output frame.
    ///
    /// This performs alignment and resolves fractional spacing and blocks.
    fn finalize(
        mut self,
        region: Region,
        init: DistributionSnapshot<'a, 'b>,
        forced: bool,
    ) -> FlowResult<Frame> {
        let mut sticky = EcoVec::new();
        if forced {
            // If this is the very end of the flow, flush pending tags.
            self.flush_tags();
        } else if !self.items.is_empty() && self.items.iter().all(Item::migratable) {
            // Restore the initial state of all items are migratable.
            self.restore(init);
        } else {
            // If we ended on a sticky block, but are not yet at the end of
            // the flow, restore the saved checkpoint to move the sticky
            // suffix to the next region.
            if let Some(snapshot) = self.sticky.take() {
                self.restore(snapshot);
                let head = self.composer.work.head();
                sticky = self.sources(head.map_or(Span::detached(), Child::span));
            }
        }

        self.trim_spacing();

        let mut frs = Fr::zero();
        let mut used = Size::zero();
        let mut has_fr_child = false;
        let mut lines = 0;
        let counts_lines = self.composer.counts_lines();

        // Determine the amount of used space and the sum of fractionals.
        for item in &self.items {
            match item {
                Item::Abs(v, ..) => used.y += *v,
                Item::Fr(v, _, child) => {
                    frs += *v;
                    has_fr_child |= child.is_ok();
                }
                Item::Frame(frame, _, kind) => {
                    used.y += frame.height();
                    used.x.set_max(frame.width());
                    if counts_lines {
                        lines += kind.lines(frame);
                    }
                }
                Item::Tag(_) | Item::Placed(..) => {}
            }
        }

        // What the column has, and the height that it needs for the next content.
        let wanted = match &self.blocked {
            _ if forced => None,
            Some(Blocked { cause: RegionEndCause::Floats, .. }) => None,
            Some(Blocked { left, need: Some(need), .. }) => {
                Some(region.size.y - *left + *need)
            }
            _ => Some(used.y),
        };
        self.composer.text = ColumnText { lines, height: used.y, wanted };

        // When we have fractional spacing, occupy the remaining space with it.
        let mut fr_space = Abs::zero();
        if frs.get() > 0.0 && region.size.y.is_finite() {
            fr_space = region.size.y - used.y;
            used.y = region.size.y;
        }

        // Lay out fractionally sized blocks.
        let mut fr_frames = vec![];
        if has_fr_child {
            for item in &self.items {
                let Item::Fr(v, _, Ok(single)) = item else { continue };
                let length = v.share(frs, fr_space);
                let pod = Region::new(Size::new(region.size.x, length), region.expand);
                let frame = single.layout(self.composer.engine, pod)?;
                used.x.set_max(frame.width());
                fr_frames.push(frame);
            }
        }

        // Also consider the width of insertions for alignment.
        if !region.expand.x {
            used.x.set_max(self.composer.insertion_width());
        }

        // Determine the region's size.
        let size = region.expand.select(region.size, used.min(region.size));
        let free = size.y - used.y;
        let rest = region.size.y - used.y;

        let mut output = Frame::soft(size);
        let mut ruler = FixedAlignment::Start;
        let mut offset = Abs::zero();
        let mut fr_frames = fr_frames.into_iter();

        // Position all items.
        let mut baseline_set = false;
        for item in self.items {
            match item {
                Item::Tag(tag) => {
                    let y = offset + ruler.position(free);
                    let pos = Point::with_y(y);
                    output.push(pos, FrameItem::Tag(tag.clone()));
                }
                Item::Abs(v, _, origin) => {
                    let pos = Point::with_y(offset + ruler.position(free));
                    output.push_flow_space(pos, origin.space(v));
                    offset += v;
                }
                Item::Fr(v, _, single) => {
                    let length = v.share(frs, fr_space);
                    match single {
                        Ok(single) => {
                            let frame = fr_frames.next().unwrap();
                            let x = single.align.x.position(size.x - frame.width());
                            let pos = Point::new(x, offset);
                            output.push_frame(pos, frame);
                        }
                        Err(origin) => {
                            output.push_flow_space(
                                Point::with_y(offset),
                                origin.space(length),
                            );
                        }
                    }
                    offset += length;
                }
                Item::Frame(frame, align, _) => {
                    ruler = ruler.max(align.y);

                    let x = align.x.position(size.x - frame.width());
                    let y = offset + ruler.position(free);
                    let pos = Point::new(x, y);
                    offset += frame.height();

                    // The baseline of the whole region will be the set to the
                    // baseline of the first in-flow frame. For example, of the
                    // first paragraph, if there is more than one. But also,
                    // inside the paragraph itself, this will be the first line
                    // (since each line is laid out as a separate frame).
                    if !baseline_set {
                        if frame.has_baseline() {
                            output.set_baseline(y + frame.baseline());
                        }
                        baseline_set = true;
                    }

                    output.push_frame(pos, frame);
                }
                Item::Placed(frame, placed) => {
                    let x = placed.align_x.position(size.x - frame.width());
                    let y = match placed.align_y.unwrap_or_default() {
                        Some(align) => align.position(size.y - frame.height()),
                        _ => offset + ruler.position(free),
                    };

                    let pos = Point::new(x, y)
                        + placed.delta.zip_map(size, Rel::relative_to).to_point();

                    output.push_frame(pos, frame);
                }
            }
        }

        // Keep the reason for the free space at the end of the region.
        let end =
            self.composer.config.mode == FlowMode::Root && self.composer.work.done();
        if let Some(blocked) = self.blocked.or_else(|| end.then(Blocked::end))
            && ruler == FixedAlignment::Start
            && rest > Abs::zero()
            && rest.is_finite()
        {
            // The footnote of a reference that moved has no place here.
            let moved = self.composer.reserved > Abs::zero();
            let end = RegionEnd {
                size: Size::new(region.size.x, rest),
                need: blocked
                    .need
                    .filter(|_| !moved)
                    .map(|need| need + rest - blocked.left),
                cause: if moved { RegionEndCause::Footnote } else { blocked.cause },
                next: blocked.next,
                sticky,
            };
            output.push_region_end(Point::with_y(offset), end);
        }

        Ok(output)
    }

    /// Create a snapshot of the work and items.
    fn snapshot(&self) -> DistributionSnapshot<'a, 'b> {
        DistributionSnapshot {
            work: self.composer.work.clone(),
            items: self.items.len(),
        }
    }

    /// Restore a snapshot of the work and items.
    fn restore(&mut self, snapshot: DistributionSnapshot<'a, 'b>) {
        *self.composer.work = snapshot.work;
        self.items.truncate(snapshot.items);
    }
}
