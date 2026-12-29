//! Read-only SQL over one table that lives in memory for a single statement,
//! with the SQLite of macOS. The statement comes from an application, so it
//! reaches nothing else: no file, no other database, no schema change.
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    io,
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Integer,
    Text,
}

#[derive(Debug)]
pub(crate) enum Failure {
    /// SQLite refused the statement. The reason is about the SQL alone.
    Statement(String),
    Host(io::Error),
}

/// The column names and the rows of an answer.
pub(crate) type Answer = (Vec<String>, Vec<Vec<Value>>);

const OK: c_int = 0;
const DENY: c_int = 1;
const ROW: c_int = 100;
const DONE: c_int = 101;
const OPEN_READWRITE: c_int = 0x2;
const OPEN_CREATE: c_int = 0x4;
const OPEN_MEMORY: c_int = 0x80;
const OPEN_NOMUTEX: c_int = 0x8000;
const LIMIT_LENGTH: c_int = 0;
const LIMIT_ATTACHED: c_int = 7;
/// Authorizer actions: read a column, start a SELECT, call a function.
const ACTION_READ: c_int = 20;
const ACTION_SELECT: c_int = 21;
const ACTION_FUNCTION: c_int = 31;

const MAX_BYTES: usize = 1 << 20;
/// Virtual machine steps between two checks, and how many checks.
const STEPS: c_int = 100_000;
const CHECKS: u32 = 1_000;
const MAX_ANSWER: usize = 64 << 20;
const TABLE: &CStr = c"files";

#[repr(C)]
struct Database {
    _opaque: [u8; 0],
}
#[repr(C)]
struct Prepared {
    _opaque: [u8; 0],
}

type Authorizer = unsafe extern "C" fn(
    *mut c_void,
    c_int,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
) -> c_int;

#[link(name = "sqlite3")]
unsafe extern "C" {
    fn sqlite3_open_v2(
        name: *const c_char,
        db: *mut *mut Database,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut Database) -> c_int;
    fn sqlite3_limit(db: *mut Database, id: c_int, value: c_int) -> c_int;
    fn sqlite3_set_authorizer(
        db: *mut Database,
        check: Option<Authorizer>,
        data: *mut c_void,
    ) -> c_int;
    fn sqlite3_progress_handler(
        db: *mut Database,
        steps: c_int,
        check: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
        data: *mut c_void,
    );
    fn sqlite3_prepare_v2(
        db: *mut Database,
        sql: *const c_char,
        size: c_int,
        statement: *mut *mut Prepared,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_errmsg(db: *mut Database) -> *const c_char;
    fn sqlite3_finalize(statement: *mut Prepared) -> c_int;
    fn sqlite3_step(statement: *mut Prepared) -> c_int;
    fn sqlite3_reset(statement: *mut Prepared) -> c_int;
    fn sqlite3_bind_parameter_count(statement: *mut Prepared) -> c_int;
    fn sqlite3_bind_null(statement: *mut Prepared, at: c_int) -> c_int;
    fn sqlite3_bind_int64(statement: *mut Prepared, at: c_int, value: i64) -> c_int;
    fn sqlite3_bind_double(statement: *mut Prepared, at: c_int, value: f64) -> c_int;
    fn sqlite3_bind_text(
        statement: *mut Prepared,
        at: c_int,
        value: *const c_char,
        size: c_int,
        // SQLITE_TRANSIENT, -1: SQLite copies the text before it returns.
        destructor: isize,
    ) -> c_int;
    fn sqlite3_column_count(statement: *mut Prepared) -> c_int;
    fn sqlite3_column_name(statement: *mut Prepared, at: c_int) -> *const c_char;
    fn sqlite3_column_type(statement: *mut Prepared, at: c_int) -> c_int;
    fn sqlite3_column_int64(statement: *mut Prepared, at: c_int) -> i64;
    fn sqlite3_column_double(statement: *mut Prepared, at: c_int) -> f64;
    fn sqlite3_column_text(statement: *mut Prepared, at: c_int) -> *const u8;
    fn sqlite3_column_bytes(statement: *mut Prepared, at: c_int) -> c_int;
}

/// Only SELECT, only over the one table, and no function that reaches out.
unsafe extern "C" fn authorize(
    _: *mut c_void,
    action: c_int,
    first: *const c_char,
    second: *const c_char,
    _: *const c_char,
    _: *const c_char,
) -> c_int {
    // SAFETY: SQLite passes null or a terminated string that lives for the call.
    let is = |name: *const c_char, wanted: &CStr| unsafe {
        !name.is_null() && CStr::from_ptr(name).to_bytes() == wanted.to_bytes()
    };
    let allowed = match action {
        ACTION_SELECT => true,
        ACTION_READ => is(first, TABLE),
        ACTION_FUNCTION => !is(second, c"load_extension"),
        _ => false,
    };
    if allowed { OK } else { DENY }
}

unsafe extern "C" fn spend(left: *mut c_void) -> c_int {
    // SAFETY: `select` passes its own counter and outlives every step.
    let left = unsafe { &mut *left.cast::<u32>() };
    *left = left.saturating_sub(1);
    c_int::from(*left == 0)
}

struct Connection(*mut Database);

impl Drop for Connection {
    fn drop(&mut self) {
        // SAFETY: the connection is closed once, after its statements.
        unsafe { sqlite3_close(self.0) };
    }
}

impl Connection {
    fn open() -> Result<Self, Failure> {
        let mut db = std::ptr::null_mut();
        let flags = OPEN_READWRITE | OPEN_CREATE | OPEN_MEMORY | OPEN_NOMUTEX;
        // SAFETY: the name is terminated and `db` receives the connection,
        // which SQLite may hand out even when it fails.
        let status =
            unsafe { sqlite3_open_v2(c":memory:".as_ptr(), &mut db, flags, std::ptr::null()) };
        let connection = Self(db);
        if status != OK || db.is_null() {
            return Err(Failure::Host(io::ErrorKind::OutOfMemory.into()));
        }
        Ok(connection)
    }

    fn failure(&self) -> Failure {
        // SAFETY: the connection is live and the message is copied at once.
        let reason = unsafe { CStr::from_ptr(sqlite3_errmsg(self.0)) };
        Failure::Statement(reason.to_string_lossy().into_owned())
    }

    fn prepare(&self, sql: &str) -> Result<Statement<'_>, Failure> {
        let text = CString::new(sql).map_err(|_| Failure::Statement("NUL in the SQL".into()))?;
        let (mut statement, mut tail) = (std::ptr::null_mut(), std::ptr::null());
        // SAFETY: the text is terminated and lives through the call. `tail`
        // points into it.
        let status =
            unsafe { sqlite3_prepare_v2(self.0, text.as_ptr(), -1, &mut statement, &mut tail) };
        let prepared = Statement(statement, self);
        if status != OK {
            return Err(self.failure());
        }
        // SAFETY: a successful call leaves `tail` inside the terminated text.
        let rest = unsafe { CStr::from_ptr(tail) }.to_bytes();
        if statement.is_null() || !rest.trim_ascii().is_empty() {
            return Err(Failure::Statement("not a single statement".into()));
        }
        Ok(prepared)
    }
}

struct Statement<'a>(*mut Prepared, &'a Connection);

impl Drop for Statement<'_> {
    fn drop(&mut self) {
        // SAFETY: finalized once, before the connection. Null is accepted.
        unsafe { sqlite3_finalize(self.0) };
    }
}

impl Statement<'_> {
    fn bind(&self, at: usize, value: &Value) -> Result<(), Failure> {
        let at = at as c_int + 1;
        // SAFETY: the statement is live and SQLite copies the text.
        let status = unsafe {
            match value {
                Value::Null => sqlite3_bind_null(self.0, at),
                Value::Integer(value) => sqlite3_bind_int64(self.0, at, *value),
                Value::Real(value) => sqlite3_bind_double(self.0, at, *value),
                Value::Text(value) => {
                    let size = c_int::try_from(value.len())
                        .map_err(|_| Failure::Statement("argument too long".into()))?;
                    sqlite3_bind_text(self.0, at, value.as_ptr().cast(), size, -1)
                }
            }
        };
        if status == OK {
            Ok(())
        } else {
            Err(self.1.failure())
        }
    }

    /// Whether there is a row.
    fn step(&self) -> Result<bool, Failure> {
        // SAFETY: the statement is live and used by this thread alone.
        match unsafe { sqlite3_step(self.0) } {
            ROW => Ok(true),
            DONE => Ok(false),
            _ => Err(self.1.failure()),
        }
    }

    fn column(&self, at: c_int) -> Value {
        // SAFETY: a row is current and `at` is below the column count. The
        // text is read before its size, as SQLite asks, and copied at once.
        unsafe {
            match sqlite3_column_type(self.0, at) {
                1 => Value::Integer(sqlite3_column_int64(self.0, at)),
                2 => Value::Real(sqlite3_column_double(self.0, at)),
                3 | 4 => {
                    let text = sqlite3_column_text(self.0, at);
                    let size = usize::try_from(sqlite3_column_bytes(self.0, at)).unwrap_or(0);
                    if text.is_null() || size == 0 {
                        return Value::Text(String::new());
                    }
                    let bytes = std::slice::from_raw_parts(text, size);
                    Value::Text(String::from_utf8_lossy(bytes).into_owned())
                }
                _ => Value::Null,
            }
        }
    }
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b == b'_' || b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// The answer of `sql`, one SELECT over the table `files` made of `rows`.
/// `columns` come from this program.
pub(crate) fn select(
    columns: &[(&str, Kind)],
    rows: impl IntoIterator<Item = Vec<Value>>,
    sql: &str,
    arguments: &[Value],
) -> Result<Answer, Failure> {
    if columns.is_empty() || !columns.iter().all(|(name, _)| plain(name)) {
        return Err(Failure::Host(io::ErrorKind::InvalidInput.into()));
    }
    let db = Connection::open()?;
    // SAFETY: the connection is live and takes plain values.
    unsafe {
        sqlite3_limit(db.0, LIMIT_LENGTH, MAX_BYTES as c_int);
        sqlite3_limit(db.0, LIMIT_ATTACHED, 0);
    }
    let names: Vec<_> = columns
        .iter()
        .map(|(name, kind)| match kind {
            Kind::Integer => format!("{name} INTEGER"),
            Kind::Text => format!("{name} TEXT"),
        })
        .collect();
    db.prepare(&format!("CREATE TABLE files ({})", names.join(",")))?
        .step()?;
    db.prepare("BEGIN")?.step()?;
    {
        let insert = db.prepare(&format!(
            "INSERT INTO files VALUES ({})",
            vec!["?"; columns.len()].join(",")
        ))?;
        for row in rows {
            if row.len() != columns.len() {
                return Err(Failure::Host(io::ErrorKind::InvalidInput.into()));
            }
            for (at, value) in row.iter().enumerate() {
                insert.bind(at, value)?;
            }
            insert.step()?;
            // SAFETY: the statement is live. Its status was already read.
            unsafe { sqlite3_reset(insert.0) };
        }
    }
    db.prepare("COMMIT")?.step()?;
    let mut left = CHECKS;
    // SAFETY: `left` outlives the statement below, and the progress handler
    // runs only inside a step or a prepare of this thread.
    unsafe {
        // Never prepare application SQL without the per-connection read policy.
        if sqlite3_set_authorizer(db.0, Some(authorize), std::ptr::null_mut()) != OK {
            return Err(Failure::Host(io::Error::other("authorizer unavailable")));
        }
        sqlite3_progress_handler(db.0, STEPS, Some(spend), (&raw mut left).cast());
    }
    let statement = db.prepare(sql)?;
    // SAFETY: the statement is live.
    let (wanted, count) = unsafe {
        (
            sqlite3_bind_parameter_count(statement.0),
            sqlite3_column_count(statement.0),
        )
    };
    // As SQLiteProgram: too many is an error, a missing one stays null.
    if arguments.len() > usize::try_from(wanted).unwrap_or(0) {
        return Err(Failure::Statement(format!(
            "Too many bind arguments.  {} arguments were provided but the statement needs {wanted} arguments.",
            arguments.len()
        )));
    }
    for (at, value) in arguments.iter().enumerate() {
        statement.bind(at, value)?;
    }
    let names: Vec<_> = (0..count)
        .map(|at| {
            // SAFETY: `at` is below the column count and the name is copied.
            let name = unsafe { sqlite3_column_name(statement.0, at) };
            if name.is_null() {
                return Err(Failure::Host(io::ErrorKind::OutOfMemory.into()));
            }
            // SAFETY: a name that is not null is terminated and still live.
            Ok(unsafe { CStr::from_ptr(name) }
                .to_string_lossy()
                .into_owned())
        })
        .collect::<Result<_, _>>()?;
    let too_large = || Failure::Statement("the answer is too large".into());
    // Charge the fixed slots only for actual rows, before copying any cells.
    // Text is charged after UTF-8 conversion, which can expand invalid input.
    let slots = names.len().checked_mul(16).ok_or_else(too_large)?;
    let mut remaining = MAX_ANSWER;
    let mut found = Vec::new();
    while statement.step()? {
        remaining = remaining.checked_sub(slots).ok_or_else(too_large)?;
        let mut row = Vec::with_capacity(names.len());
        for at in 0..count {
            let value = statement.column(at);
            if let Value::Text(text) = &value {
                remaining = remaining.checked_sub(text.len()).ok_or_else(too_large)?;
            }
            row.push(value);
        }
        found.push(row);
    }
    Ok((names, found))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMNS: [(&str, Kind); 2] = [("_id", Kind::Integer), ("_data", Kind::Text)];

    fn ask(sql: &str, arguments: &[&str]) -> Result<Answer, Failure> {
        let rows = [(1, "/a/um.JPG"), (2, "/a/ação.png"), (3, "/b/três.txt")];
        let arguments: Vec<_> = (arguments.iter())
            .map(|text| Value::Text((*text).into()))
            .collect();
        select(
            &COLUMNS,
            rows.map(|(id, path)| vec![Value::Integer(id), Value::Text(path.into())]),
            sql,
            &arguments,
        )
    }

    fn ids(sql: &str, arguments: &[&str]) -> Vec<Value> {
        (ask(sql, arguments).unwrap().1.into_iter())
            .map(|mut row| row.remove(0))
            .collect()
    }

    #[test]
    fn a_selection_filters_orders_and_binds() {
        assert_eq!(
            ids("SELECT _id FROM files WHERE _data LIKE ?", &["%.jpg"]),
            [Value::Integer(1)]
        );
        // The column gives a text argument its number.
        assert_eq!(
            ids("SELECT _id FROM files WHERE _id = ?", &["2"]),
            [Value::Integer(2)]
        );
        assert_eq!(
            ids("SELECT _id FROM files ORDER BY _id DESC LIMIT 2", &[]),
            [Value::Integer(3), Value::Integer(2)]
        );
        let (names, rows) = ask("SELECT COUNT(*), MAX(_data) AS last FROM files", &[]).unwrap();
        assert_eq!(names, ["COUNT(*)", "last"]);
        assert_eq!(
            rows,
            [[Value::Integer(3), Value::Text("/b/três.txt".into())]]
        );
        assert!(ids("SELECT _id FROM files WHERE _id = ?", &[]).is_empty());
    }

    #[test]
    fn a_statement_reaches_nothing_else() {
        for sql in [
            "DELETE FROM files",
            "UPDATE files SET _id = 1",
            "INSERT INTO files VALUES (4, 'x')",
            "DROP TABLE files",
            "CREATE TABLE other (a)",
            "ATTACH DATABASE '/tmp/x' AS other",
            "PRAGMA database_list",
            "SELECT * FROM pragma_database_list",
            "SELECT * FROM sqlite_master",
            "SELECT load_extension('x')",
            "SELECT _id FROM files; SELECT 1",
            "SELECT nope FROM files",
            "",
        ] {
            assert!(
                matches!(ask(sql, &[]), Err(Failure::Statement(_))),
                "{sql:?}"
            );
        }
        assert!(ask("SELECT _id FROM files", &["extra"]).is_err());
    }

    #[test]
    fn an_endless_statement_is_stopped() {
        let sql = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) \
                   SELECT COUNT(*) FROM n";
        assert!(matches!(ask(sql, &[]), Err(Failure::Statement(_))));
        let row = |id| vec![Value::Integer(id), Value::Text(String::new())];
        let joined = "SELECT COUNT(*) FROM files a, files b, files c, files d";
        assert!(select(&COLUMNS, (0..1000).map(row), joined, &[]).is_err());
    }
}
