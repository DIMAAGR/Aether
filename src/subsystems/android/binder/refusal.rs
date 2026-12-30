//! Diagnostics for Android services that reply with a standard exception.
//! The service decides whether a call is admitted and what it may return.
//! No caller-supplied text, handle or session identity belongs in stderr.

use super::wire::Writer;
use std::{fmt, io::Write as _};

/// One line of a service in one write. stderr has no buffer, so a formatted
/// line would reach a log that several processes share piece by piece. A full
/// or closed log never ends the service that writes to it.
pub(crate) fn note(line: fmt::Arguments<'_>) {
    let mut line = line.to_string();
    line.push('\n');
    let _ = std::io::stderr().write_all(line.as_bytes());
}

/// Write a complete static diagnostic, including its newline, without formatting.
pub(crate) fn note_static(line: &'static [u8]) {
    let _ = std::io::stderr().write_all(line);
}

/// Answer with a standard exception that names the interface, after discarding
/// the success header and any partial value. The service words its own line.
pub(crate) fn reject(
    reply: &mut Writer,
    interface: &str,
    exception: i32,
    line: fmt::Arguments<'_>,
) {
    reply.bytes.clear();
    reply.i32(exception).string(interface).i32(0);
    note(line);
}

fn label(service: &'static str) -> (&'static str, &'static str) {
    match service {
        "activity" | "locale" | "uimode" | "permissionmgr" | "documents" | "document-grant"
        | "installer" | "media" | "broadcast" | "provider" | "cover" => ("activity", service),
        "display-manager" | "window-manager" | "window-session" | "facades"
        | "package-authority" => ("binder", service),
        _ => ("activity", "unknown"),
    }
}

pub(crate) fn report_refusal(service: &'static str, code: u32, exception: i32) {
    let (domain, service) = label(service);
    note(format_args!(
        "level=WARN event={domain}.refused service={service} code={code} exception={exception}"
    ));
}

/// Only the response carries the exception text. Its contents may include
/// a URI, a host error or an application value. Callers supply an empty
/// value writer after discarding any partial result and object offsets.
/// Native status codes and service-specific payloads have different layouts.
pub(crate) fn write_refusal(
    reply: &mut Writer,
    service: &'static str,
    code: u32,
    exception: i32,
    reason: &str,
) {
    reply.i32(exception).string(reason).i32(0);
    report_refusal(service, code, exception);
}

/// No exception payload is implied by a rejected notification or an
/// unknown transaction. The transport still owns the response flags.
pub(crate) fn notice(service: &'static str, code: u32) {
    let (_, service) = label(service);
    note(format_args!(
        "level=WARN event=binder.unanswered service={service} code={code}"
    ));
}

pub(crate) fn report_io(operation: &'static str, error: &std::io::Error) {
    let (domain, operation) = match operation {
        "media-watch" | "provider-release" | "thread-release" | "provider-type" | "mime-type" => {
            ("activity", operation)
        }
        "display-release-callback"
        | "window-first-draw"
        | "window-release-callback"
        | "facade-release-observer"
        | "facade-release-alarm"
        | "facade-release-clipboard"
        | "facade-release-device"
        | "facade-release-client" => ("binder", operation),
        _ => ("binder", "unknown"),
    };
    let kind = error.kind();
    note(format_args!(
        "level=WARN event={domain}.io operation={operation} kind={kind:?}"
    ));
}
