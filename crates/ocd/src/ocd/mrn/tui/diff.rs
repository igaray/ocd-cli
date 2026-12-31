//! Display only. The editor never waits for or executes a diff.
use super::{App, view};
use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
};
use similar::{Algorithm, DiffTag, capture_diff_slices_deadline};
use std::{
    ops::Range,
    sync::{Arc, Weak, mpsc},
    time::{Duration, Instant},
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub(super) struct Marks(Vec<Range<usize>>);
#[derive(Default)]
pub(super) struct Pair {
    pub old: Marks,
    pub new: Marks,
}

impl Pair {
    pub fn between(old: &str, new: &str) -> Self {
        let mut pair = Self::default();
        if old == new {
            return pair;
        }
        let a: Vec<_> = old.graphemes(true).collect();
        let b: Vec<_> = new.graphemes(true).collect();
        let deadline = Instant::now().checked_add(Duration::from_millis(10));
        let mut left = 0;
        let mut right = 0;
        for op in capture_diff_slices_deadline(Algorithm::Myers, &a, &b, deadline) {
            let changed = op.tag() != DiffTag::Equal;
            pair.old.record(&a, op.old_range(), &mut left, changed);
            pair.new.record(&b, op.new_range(), &mut right, changed);
        }
        pair
    }
}
impl Marks {
    fn record(&mut self, text: &[&str], range: Range<usize>, cursor: &mut usize, changed: bool) {
        let start = *cursor;
        for g in text.get(range).unwrap_or_default() {
            *cursor = cursor.saturating_add(g.len());
        }
        if changed && *cursor > start {
            self.0.push(start..*cursor);
        }
    }

    pub fn paint(
        &self,
        text: &str,
        offset: usize,
        base: Style,
        color: Color,
    ) -> Vec<Span<'static>> {
        let marked = base
            .remove_modifier(Modifier::DIM)
            .fg(Color::White)
            .bg(color);
        let mut spans = Vec::new();
        let mut cursor = 0;
        for range in &self.0 {
            let start = range.start.saturating_sub(offset);
            let end = range.end.saturating_sub(offset).min(text.len());
            if start >= end {
                continue;
            }
            if cursor < start {
                spans.push(Span::styled(
                    text.get(cursor..start).unwrap_or_default().to_owned(),
                    base,
                ));
            }
            spans.push(Span::styled(
                text.get(start..end).unwrap_or_default().to_owned(),
                marked,
            ));
            cursor = end;
        }
        if let Some(tail) = text.get(cursor..).filter(|t| !t.is_empty()) {
            spans.push(Span::styled(tail.to_owned(), base));
        }
        spans
    }
}
pub(super) const REMOVED: Color = Color::Rgb(112, 36, 44);
pub(super) const ADDED: Color = Color::Rgb(24, 92, 54);

type Job = Box<dyn FnOnce() + Send>;
// Each submission replaces the only reply channel. Late replies cannot land
// on a different revision, and superseded work stops between filenames.
pub(super) struct Background<T> {
    jobs: Option<mpsc::Sender<Job>>,
    pending: Option<(Arc<()>, mpsc::Receiver<T>)>,
    pub result: Option<T>,
}
impl<T> Default for Background<T> {
    fn default() -> Self {
        Self {
            jobs: None,
            pending: None,
            result: None,
        }
    }
}
impl<T: Send + 'static> Background<T> {
    pub fn clear(&mut self) {
        self.pending = None;
        if let (Some(jobs), Some(old)) = (&self.jobs, self.result.take()) {
            let _ = jobs.send(Box::new(move || drop(old)));
        }
    }
    pub fn submit(&mut self, compute: impl FnOnce(&Weak<()>) -> T + Send + 'static) {
        self.clear();
        let jobs = self.jobs.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            std::thread::spawn(move || rx.into_iter().for_each(|job| job()));
            tx
        });
        let token = Arc::new(());
        let current = Arc::downgrade(&token);
        let (tx, rx) = mpsc::channel();
        self.pending = Some((token, rx));
        let _ = jobs.send(Box::new(move || {
            if current.strong_count() != 0 {
                let _ = tx.send(compute(&current));
            }
        }));
    }
    pub fn poll(&mut self) -> bool {
        let Some((_, rx)) = &self.pending else {
            return false;
        };
        match rx.try_recv() {
            Ok(result) => self.result = Some(result),
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {}
        }
        self.pending = None;
        true
    }
}

#[derive(Default)]
pub(super) struct Listing {
    pub since: Option<Instant>,
    pub work: Background<Vec<Pair>>,
}
impl App {
    pub(super) fn highlights(&mut self, now: Instant) -> bool {
        self.schedule(now) | self.listing.work.poll() | self.transition.poll()
    }
    fn schedule(&mut self, now: Instant) -> bool {
        if let Some(since) = self.listing.since
            && now.saturating_duration_since(since) >= Duration::from_millis(250)
            && let Some(preview) = &self.preview
        {
            self.listing.since = None;
            if let Some(plan) = &preview.plan {
                self.schedule_plan(plan.changes.clone());
            }
            return true;
        }
        false
    }
    fn schedule_plan(
        &mut self,
        changes: Arc<indexmap::IndexMap<std::path::PathBuf, crate::ocd::plan::PlannedChange>>,
    ) {
        let root = super::super::root(&self.config).to_owned();
        let compare = move |current: &Weak<()>| {
            changes
                .iter()
                .take_while(|_| current.strong_count() != 0)
                .map(|(src, dst)| {
                    Pair::between(
                        &view::relative(&root, src),
                        &view::relative(&root, &dst.destination),
                    )
                })
                .collect()
        };
        self.listing.work.submit(compare);
    }
}

#[cfg(test)]
mod tests {
    use super::{Pair, REMOVED, Style};

    #[test]
    fn whitespace_and_combining_sequences_are_indivisible() {
        let old = "雪e\u{301} x";
        let pair = Pair::between(old, "雪e_x");
        let spans = pair.old.paint(old, 0, Style::new(), REMOVED);
        assert_eq!(
            spans
                .iter()
                .filter(|s| s.style.bg == Some(REMOVED))
                .map(|s| s.content.as_ref())
                .collect::<String>(),
            "e\u{301} "
        );
        assert_eq!(pair.new.0, vec![3..5]);
    }

    #[test]
    fn pure_deletion_has_no_synthetic_characters() {
        let pair = Pair::between("old-A", "A");
        assert_eq!(pair.new.0.len(), 0);
        let spans = pair.old.paint("d-A", 2, Style::new(), REMOVED);
        assert_eq!(spans.first().unwrap().content, "d-");
        assert_eq!(spans.last().unwrap().content, "A");
    }
}
