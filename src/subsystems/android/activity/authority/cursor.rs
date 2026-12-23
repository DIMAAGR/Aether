//! `IBulkCursor` and `CursorWindow` of the providers this authority serves.
//!
//! An answer that fits one window needs no state: every such cursor is the
//! same node. A longer one stays here until the app closes it, and the app
//! asks for each window with `getWindow`.
use super::*;
use crate::platforms::table_query::Value;

/// The cursor of an answer that already went whole.
pub(super) const CURSOR_NODE: u64 = FIRST_FACADE_NODE - 1;
const OPEN: u64 = 64;
/// The cursors still held here, away from the Activity tokens.
pub(super) const FIRST_OPEN_NODE: u64 = FIRST_FACADE_NODE - 3 - OPEN;

const DESCRIPTOR: &str = "android.content.IBulkCursor";
const GET_WINDOW: u32 = 1;
const DEACTIVATE: u32 = 2;
const GET_EXTRAS: u32 = 5;
const CLOSE: u32 = 7;

/// What a window may take of a parcel of 28 KiB, beside the column names.
const WINDOW: usize = 20 * 1024;
const SLOT: usize = 16;

pub(super) type Row = Vec<Value>;

fn room(row: &[Value]) -> usize {
    row.iter().fold(0, |size, value| {
        size + SLOT
            + match value {
                Value::Text(text) => text.len() + 1,
                _ => 0,
            }
    })
}

/// `CursorWindow::writeToParcel`, inline. Strings grow from the start and the
/// slots from the end, the first column of the first row last.
fn push_window(reply: &mut Writer, rows: &[Row], columns: usize, start: usize) {
    let mut size = 0;
    let held = (rows.iter().skip(start))
        .take_while(|row| {
            size += room(row);
            size <= WINDOW
        })
        .count();
    let (mut data, mut slots) = (Vec::new(), Vec::new());
    for value in rows.iter().skip(start).take(held).flatten() {
        let (kind, value) = match value {
            Value::Null => (0i32, 0),
            Value::Integer(value) => (1, *value as u64),
            Value::Real(value) => (2, value.to_bits()),
            Value::Text(text) => {
                let at = data.len() as u64;
                data.extend_from_slice(text.as_bytes());
                data.push(0);
                (3, at | (text.len() as u64 + 1) << 32)
            }
        };
        let mut slot = [0u8; SLOT];
        slot[..4].copy_from_slice(&kind.to_le_bytes());
        slot[4..12].copy_from_slice(&value.to_le_bytes());
        slots.push(slot);
    }
    data.resize(data.len().next_multiple_of(4), 0);
    for slot in slots.iter().rev() {
        data.extend_from_slice(slot);
    }
    (reply.i32(start as i32).string8(Some("aether")))
        .i32(held as i32)
        .i32(columns as i32)
        .i32(data.len() as i32)
        .i32(0);
    reply.bytes.extend_from_slice(&data);
}

/// The cursors that the app has not closed.
#[derive(Default)]
pub(super) struct Cursors {
    open: Vec<(u64, usize, Vec<Row>)>,
}

impl Cursors {
    /// `BulkCursorDescriptor` of an answer, with its first window.
    pub(super) fn describe(
        &mut self,
        columns: &[String],
        rows: Vec<Row>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        if rows.iter().any(|row| room(row) > WINDOW) {
            return Err(unanswered("a row larger than a window"));
        }
        let whole = rows.iter().map(|row| room(row)).sum::<usize>() <= WINDOW;
        let node = if whole {
            CURSOR_NODE
        } else {
            (FIRST_OPEN_NODE..FIRST_OPEN_NODE + OPEN)
                .find(|node| self.open.iter().all(|(open, ..)| open != node))
                .ok_or_else(|| unanswered("too many open cursors"))?
        };
        reply.i32(1);
        push_binder(reply, offsets, node);
        reply.i32(columns.len() as i32);
        for column in columns {
            reply.string(column);
        }
        reply.i32(0).i32(rows.len() as i32).i32(1);
        push_window(reply, &rows, columns.len(), 0);
        if !whole {
            self.open.push((node, columns.len(), rows));
        }
        Ok(())
    }

    pub(super) fn owns(node: u64) -> bool {
        node == CURSOR_NODE || (FIRST_OPEN_NODE..FIRST_OPEN_NODE + OPEN).contains(&node)
    }

    pub(super) fn known(code: u32) -> bool {
        matches!(code, PING | INTERFACE) || (1..=7).contains(&code)
    }

    pub(super) fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        match call.code {
            PING => return Parcel::new(Vec::new(), Vec::new()),
            INTERFACE => {
                reply.string(DESCRIPTOR);
                return Parcel::new(reply.bytes, Vec::new());
            }
            _ => {}
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        if !request.descriptor().is_ok_and(|name| name == DESCRIPTOR) {
            return refuse_cursor(call.code);
        }
        match call.code {
            GET_WINDOW => {
                let held = self.open.iter().find(|(node, ..)| *node == call.node);
                let start = request.i32().ok().and_then(|at| usize::try_from(at).ok());
                let (Some((_, columns, rows)), Some(start)) = (held, start) else {
                    return refuse_cursor(call.code);
                };
                if start >= rows.len() {
                    // `AbstractCursor` never asks past the last row.
                    return refuse_cursor(call.code);
                }
                reply.i32(0).i32(1);
                push_window(&mut reply, rows, *columns, start);
            }
            DEACTIVATE | CLOSE => {
                self.open.retain(|(node, ..)| *node != call.node);
                reply.i32(0);
            }
            GET_EXTRAS => {
                reply.i32(0).i32(0);
            }
            code => return refuse_cursor(code),
        }
        Parcel::new(reply.bytes, Vec::new())
    }
}

fn refuse_cursor(code: u32) -> Parcel {
    eprintln!("cursor: unanswered code={code}");
    let mut reply = Writer::default();
    reply.i32(EX_SECURITY).string("cursor operation").i32(0);
    Parcel::new(reply.bytes, Vec::new())
}
