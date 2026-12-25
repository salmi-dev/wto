//! Process runner for external tools used by the `wto` binary.
//!
//! Unix/Linux-only scope: signal classification uses Unix exit-status APIs.
//!
//! The module exposes a single execution entry point, [`run`], and a typed
//! invocation/result model that keeps working-directory, environment, and stdio policy explicit.
//!
//! Privacy policy: formatted errors intentionally avoid argv, environment values,
//! working-directory paths, and raw child diagnostics. Captured bytes remain available to callers
//! as data, not through `Display`/`Debug` text.

mod error;
mod invocation;
mod runner;

#[allow(unused_imports)] // Re-exported for a future command (#14) that needs to match specific
// failure kinds; this read-only status slice only checks success/failure via `Result::ok()`.
pub use error::{CapturedOutput, ProcessError, ProcessOutput};
pub use invocation::{Environment, InputStream, OutputStream, ProcessInvocation, WorkingDirectory};
pub use runner::run;

#[cfg(test)]
mod tests;
