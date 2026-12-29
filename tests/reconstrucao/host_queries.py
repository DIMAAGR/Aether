"""Count materializations and exercise authorization on an isolated in-memory table."""
import unittest

from .selecao import ROOT, pilot


MODULE = ROOT / "src/platforms/macos/table_query.rs"


def instrument(main, *, small=False):
    code = MODULE.read_text().split("#[cfg(test)]", 1)[0]

    def replace(old, new):
        nonlocal code
        assert code.count(old) == 1, old
        code = code.replace(old, new)

    if small:
        replace("const MAX_ANSWER: usize = 64 << 20;", "const MAX_ANSWER: usize = 64;")
    replace("fn column(&self, at: c_int) -> Value {",
            "fn column(&self, at: c_int) -> Value { CELLS.fetch_add(1, Relaxed);")
    replace("let text = CString::new(sql)",
            "if sql == REQUEST { REQUESTS.fetch_add(1, Relaxed); }\nlet text = CString::new(sql)")
    replace("sqlite3_set_authorizer(db.0,", "register(db.0,")
    for old, counter in [
        ("let connection = Self(db);", "OPENED"),
        ("let prepared = Statement(statement, self);", "PREPARED"),
        ("unsafe { sqlite3_close(self.0) };", "CLOSED"),
        ("unsafe { sqlite3_finalize(self.0) };", "FINALIZED"),
    ]:
        replace(old, old + f" {counter}.fetch_add(1, Relaxed);")
    pilot("mod isolated {\n" + code + COUNTERS + "\npub fn run() {\n" + main +
          "\n}\n}\nfn main() { isolated::run() }\n")


COUNTERS = r"""
use std::sync::atomic::{AtomicUsize, AtomicBool, Ordering::Relaxed};
static CELLS: AtomicUsize = AtomicUsize::new(0);
static REQUESTS: AtomicUsize = AtomicUsize::new(0);
static OPENED: AtomicUsize = AtomicUsize::new(0);
static CLOSED: AtomicUsize = AtomicUsize::new(0);
static PREPARED: AtomicUsize = AtomicUsize::new(0);
static FINALIZED: AtomicUsize = AtomicUsize::new(0);
static REJECT: AtomicBool = AtomicBool::new(false);
static REGISTERED: AtomicUsize = AtomicUsize::new(0);
const REQUEST: &str = "SELECT label FROM files WHERE id = ?";
const SCHEMA: [(&str,Kind);2] = [("id",Kind::Integer),("label",Kind::Text)];

unsafe fn register(db:*mut Database, auth:Option<Authorizer>, data:*mut c_void) -> c_int {
    assert!(auth.is_some());
    REGISTERED.fetch_add(1,Relaxed);
    if REJECT.load(Relaxed) { return 1; }
    // Same live connection and authorizer as the real call site.
    unsafe {sqlite3_set_authorizer(db,auth,data)}
}

fn query(sql:&str, args:&[Value]) -> Result<Answer, Failure> {
    let rows = [vec![Value::Integer(1),Value::Text("Ação".into())],
                vec![Value::Integer(2),Value::Null]];
    let result = select(&SCHEMA, rows, sql, args);
    assert_eq!(OPENED.load(Relaxed),CLOSED.load(Relaxed));
    assert_eq!(PREPARED.load(Relaxed),FINALIZED.load(Relaxed));
    result
}
"""


class HostQueries(unittest.TestCase):
    def test_answer_budget(self):
        instrument(r"""
    use Value::*;
    assert!(query("SELECT 1,2,3,4,5 WHERE 0",&[]).unwrap().1.is_empty());
    let full = "é".repeat(24);
    assert_eq!(query("SELECT ? AS label",&[Text(full.clone())]).unwrap(),
               (vec!["label".to_owned()],vec![vec![Text(full)]]));
    assert_eq!(query("SELECT 1, NULL, 1.5, ''",&[]).unwrap().1,
               [vec![Integer(1),Null,Real(1.5),Text(String::new())]]);
    assert_eq!(query("SELECT ?, NULL",&[Text("a\0b".into())]).unwrap().1,
               [vec![Text("a\0b".into()),Null]]);
    assert_eq!(query("SELECT X'FF'",&[]).unwrap().1,[vec![Text("�".into())]]);
    let over = |sql:&str, args:&[Value]| {
        CELLS.store(0,Relaxed);
        let result = query(sql,args);
        assert!(matches!(result,Err(Failure::Statement(ref reason))
                         if reason == "the answer is too large"));
        CELLS.load(Relaxed)
    };
    let work = [
        over("SELECT 1,2,3,4,5",&[]),
        over("SELECT ?,2,3",&[Text("a".repeat(17))]),
        over("SELECT id,id FROM files UNION ALL SELECT 3,3",&[]),
        over("SELECT ?,X'FF',1",&[Text("x".repeat(14))]),
    ];
    println!("cells {work:?}");
    assert_eq!(work,[0,1,4,2]);
""", small=True)

    def test_authorizer_registration(self):
        instrument(r"""
    assert_eq!(MAX_ANSWER,64<<20);
    assert_eq!(MAX_BYTES,1<<20);
    assert_eq!(query(REQUEST,&[Value::Integer(1)]).unwrap().1,[vec![Value::Text("Ação".into())]]);
    assert!(query(REQUEST,&[]).unwrap().1.is_empty());
    for query_text in ["UPDATE files SET id=1","SELECT id FROM files; SELECT 2"] {
        assert!(matches!(query(query_text,&[]),Err(Failure::Statement(_))));
    }
    assert_eq!(REQUESTS.swap(0,Relaxed),2);
    assert_eq!(REGISTERED.swap(0,Relaxed),4);
    REJECT.store(true,Relaxed);
    let denied = query(REQUEST,&[Value::Integer(1)]);
    let work = (REGISTERED.load(Relaxed),REQUESTS.load(Relaxed),
                matches!(denied,Err(Failure::Host(_))));
    println!("registration {work:?}");
    assert_eq!(work,(1,0,true));
""")
