//! Structured diagnostics through `tracing` (issue #36).
//!
//! The `Verbosity` levels map onto `tracing` levels:
//!
//! | Verbosity | tracing level |
//! |-----------|---------------|
//! | `Debug`   | `DEBUG`       |
//! | everything else | filtered out (no subscriber installed) |
//!
//! Events are rendered as plain `message` lines on stderr, keeping the
//! historical output format of the ad-hoc `eprintln!` diagnostics. Spans
//! wrap the main phases (parse, list, evaluate, execute) so a future TUI
//! subscriber can hook into them without touching call sites.

use crate::ocd::options::Verbosity;
use tracing_subscriber::filter::EnvFilter;
use tracing_subscriber::fmt;

/// Installs the global tracing subscriber when debug diagnostics are asked
/// for. Returns `true` when a subscriber was installed.
///
/// The formatter writes only the event message, which matches the previous
/// `eprintln!` output. An `RUST_LOG`-style filter still applies through
/// `EnvFilter`, so callers can narrow the output further without a code
/// change.
pub fn init(verbosity: Verbosity) -> bool {
    if verbosity < Verbosity::Debug {
        return false;
    }
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("debug"));
    let subscriber = fmt::Subscriber::builder()
        .with_env_filter(filter)
        // Diagnostics go to stderr, like the previous eprintln! output.
        .with_writer(std::io::stderr)
        // Only the event message, matching the historical eprintln! format.
        .event_format(MessageOnly)
        .finish();
    tracing::subscriber::set_global_default(subscriber).is_ok()
}

/// A [`FormatEvent`] that writes only the event's `message` field, with no
/// level, target, span context, ANSI or time. This keeps the diagnostic
/// output byte-identical to the previous ad-hoc `eprintln!` calls while
/// still routing everything through `tracing`.
#[derive(Debug)]
struct MessageOnly;

/// A [`tracing::field::Visit`] that captures only the `message` field.
struct MessageVisitor(Option<String>);

impl MessageVisitor {
    fn record(&mut self, field: &tracing::field::Field, value: String) {
        if field.name() != "message" {
            return;
        }
        self.0 = Some(value);
    }
}

impl tracing::field::Visit for MessageVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.record(field, format!("{value:?}"));
    }
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.record(field, value.to_owned());
    }
}

impl<S, N> fmt::FormatEvent<S, N> for MessageOnly
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
    N: for<'a> fmt::FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        _ctx: &fmt::FmtContext<'_, S, N>,
        mut writer: fmt::format::Writer<'_>,
        event: &tracing::Event<'_>,
    ) -> std::fmt::Result {
        let mut visitor = MessageVisitor(None);
        event.record(&mut visitor);
        if let Some(message) = visitor.0 {
            writeln!(writer, "{message}")?;
        }
        Ok(())
    }
}

/// Runs `body` inside a `tracing` span.
///
/// The span is only visible when a subscriber is installed (i.e. at
/// `Verbosity::Debug`); otherwise this is a pass-through. The span name
/// must be a literal because `tracing` requires constant callsite names.
#[macro_export]
macro_rules! with_span {
    ($name:literal, $body:expr) => {{
        let span = ::tracing::info_span!($name);
        let _enter = span.enter();
        $body
    }};
}
