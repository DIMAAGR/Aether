"""AET-249. Local AccountManager calls on disposable, synthetic indexes only."""
import unittest

from .facade_owners import mounted

from .account_choice import counter
from .facades import FIXTURE
from .selecao import ROOT, function, pilot
from .constant_modules import CORE
from .wire_text import HARNESS


ANDROID = ROOT / "src/subsystems/android"


def example(case, private=""):
    source = mounted(ANDROID / "facades/accounts").replace("fn read_account(", "pub(super) fn read_account(") + "\nuse protocol::read_account;\n"
    source = counter(source, "fn of(self, account_type: &str) -> Option<&'a Registered> {", "LOOKUPS")
    vault = mounted(ANDROID / "facades/accounts/vault").replace("fn told(", "pub(super) fn told(") + "\nuse revision::told;\n"
    # No accidental fallback to a user directory, even on a broken fixture.
    vault = vault.replace("std::env::home_dir()", "crate::no_home()")
    vault = counter(vault, "pub(in super::super) fn key(&self) -> (String, String) {", "KEYS")
    source = source.replace("mod vault;", "mod vault{\n" + vault + "\n" + private + "\n}")
    mock = FIXTURE.replace("mod android{", "mod android{\n" + TYPES)
    mock = mock.replace("pub mod binder{", "pub mod binder{\n" + BUNDLE)
    wire = (ANDROID / "binder/wire.rs").read_text()
    facade = (ANDROID / "facades/mod.rs").read_text()
    helpers = "\n".join(function(facade, name) for name in ["finish", "malformed"])
    helpers += """\nfn note(args: std::fmt::Arguments<'_>) { eprintln!("{args}"); }\n"""
    pilot(CORE + HARNESS.split("const VALUES:")[0] + "\nmod wire{\n" + wire + "\n}" + mock
          + helpers + MODEL + "\nmod accounts{\n" + source + HELPERS
          + "\npub fn run(){\n" + case + "\n}}\nfn main(){accounts::run()}")


TYPES = r"""
pub mod activity{pub mod authority{pub fn asks_authenticator(_:u32)->bool{false}}}
pub mod package{pub mod authenticator{
    #[derive(Default)]
    pub struct Type{pub account_type:String,pub package:String,pub label:i32,pub icon:i32,
        pub small_icon:i32,pub preferences:i32,pub custom_tokens:bool}
    #[derive(Default)]
    pub struct Registered{pub managed:bool,pub visible:bool,pub authenticator:Type}
}}
"""

BUNDLE = r"""
pub mod bundle{
    pub enum Extra{Text(String),Other}
    pub struct PrivateExtras;
    impl PrivateExtras{
        pub fn read(_:&mut crate::Reader<'_>)->std::io::Result<Option<Self>>{unreachable!()}
        pub fn whole_entries(&self)->std::io::Result<Vec<(String,Extra)>>{unreachable!()}
    }
}
"""

MODEL = r"""
const EX_ILLEGAL_STATE:i32=-5;
static KEYS:AtomicUsize=AtomicUsize::new(0);
fn no_home()->Option<std::path::PathBuf>{panic!("unexpected home lookup")}
struct Facades<'a,A:App>{
    app:&'a A,accounts:accounts::Accounts,account_types:Arc<[android::package::authenticator::Registered]>,
    account_listeners:accounts::Listeners,
}
"""

HELPERS = r"""
use std::{fs,path::Path};
fn record(kind:&str,name:&str)->AccountRecord{
    AccountRecord{account_type:kind.into(),name:name.into(),owner_package:"dev.owner".into(),
        ..Default::default()}
}
fn known_type(kind:&str,managed:bool)->Registered{
    let mut t=Registered::default();t.authenticator.account_type=kind.into();
    t.authenticator.package="dev.owner".into();t.managed=managed;t.visible=true;t
}
fn vault_at(path:&str)->Accounts{Accounts::at(Path::new(path).to_owned())}
fn write(path:&str,text:&[u8]){
    fs::create_dir_all(path).unwrap();
    let dir=Path::new(path);
    fs::write(dir.join("next"),text).unwrap();
    fs::rename(dir.join("next"),dir.join("index.tsv")).unwrap();
}
fn invoke(v:&mut Accounts,types:&[Registered],code:u32,args:&Writer,out:&mut Writer)->Result<(),Refusal>{
    answer(v,&mut vec![],types,&call(code,args,&[]),"dev.caller",&mut Reader::new(&args.bytes),out)
}
fn service<'a>(app:&'a Recorder,path:&str,types:Vec<Registered>)->Facades<'a,Recorder>{
    Facades{app,accounts:vault_at(path),account_types:types.into(),account_listeners:vec![]}
}
"""


class FacadeAccounts(unittest.TestCase):
    def test_refresh(self):
        example(r"""
    let mut left=vault_at("left");let mut right=vault_at("right");
    assert!(left.read().unwrap().is_empty());assert!(!Path::new("left").exists());
    write("left",&[255]);assert!(left.read().is_err());
    fs::remove_file("left/index.tsv").unwrap();
    assert!(left.read().unwrap().is_empty());
    write("right",b"kind\tB\tdev.owner\n");
    let key=("kind".to_owned(),"A".to_owned());
    write("left",b"kind\tA\tdev.owner\n");
    assert!(left.read().unwrap().contains_key(&key));
    assert!(!right.read().unwrap().contains_key(&key));
    left.take_news();
    let mut args=Writer::default();args.i32(-1).i32(1).i32(-1);
    let mut out=Writer::default();
    assert!(matches!(invoke(&mut left,&[],GET_ACCOUNTS_AS_USER,&args,&mut out),
        Err(Refusal::Exception(EX_SECURITY,_))));
    assert!(out.bytes.is_empty());
    fs::create_dir("left/index.tmp").unwrap();
    assert!(left.remove(&key).is_err());
    assert!(left.read().unwrap().contains_key(&key));assert!(left.take_news().is_empty());
    fs::remove_dir("left/index.tmp").unwrap();
    write("left",&[255]);assert!(left.read().is_err());assert!(left.read().is_err());
    write("left",b"kind\tC\tdev.owner\n");
    assert!(!left.read().unwrap().contains_key(&key));
    assert_eq!(left.take_news().len(),2);
    write("left",&[254]);assert!(left.read().is_err());
    fs::remove_file("left/index.tsv").unwrap();
    let stale=left.read().unwrap().len();
    println!("rows after failed refresh and absence {stale}");
    assert_eq!(stale,0);
    assert_eq!(left.take_news().len(),1);
    assert!(left.read().unwrap().is_empty());assert!(left.take_news().is_empty());
    assert_eq!(right.read().unwrap().len(),1);
    assert!(vault_at("left").read().unwrap().is_empty());
""")

    def test_news(self):
        example(r"""
    let news=vault::projected();
    let app=Recorder::default();let mut f=service(&app,"events",vec![known_type("kind",false)]);
    assert!(f.accounts.read().unwrap().is_empty());
    write("events",b"kind\tA\tdev.owner\tdev.caller=1\n");
    f.refresh_accounts();
    LOOKUPS.store(0,Relaxed);
    assert_eq!(f.account_news("dev.caller"),Some(false));
    let lookups=LOOKUPS.load(Relaxed);
    assert_eq!(f.account_news("dev.caller"),None);
    f.account_listeners.push(Some(vec!["kind".into()]));
    write("events",b"kind\tA\tdev.owner\tdev.caller=3\n");f.refresh_accounts();
    assert_eq!(f.account_news("dev.caller"),Some(true));
    f.accounts.touch(&("kind".to_owned(),"A".to_owned()));
    assert_eq!(f.account_news("dev.caller"),Some(false));
    println!("excess news fields {news}, lookups without listeners {lookups}");
    assert_eq!((news,lookups),(0,0));
""", r"""
pub(super) fn projected()->usize{
    let mut a=super::record("kind","A");
    a.password=Some(String::new());a.user_data.insert("x".into(),String::new());
    a.auth_tokens.insert("x".into(),String::new());a.previous_name=Some("B".into());
    a.authenticated_ms=5;a.token_grants.insert(("dev.caller".into(),"x".into()));
    a.visibility.insert("dev.caller".into(),1);
    let key=a.key();let mut store=Vault::default();
    store.records.insert(key.clone(),a.clone());store.touch(&key);
    let forced=store.take_news();assert_eq!(forced.len(),1);
    let n=&forced[0];assert!(n.key()==key&&n.visibility==a.visibility);
    let mut changed=store.records.clone();
    let r=changed.get_mut(&key).unwrap();r.authenticated_ms=7;r.user_data.clear();r.auth_tokens.clear();
    assert!(told(&store.records,&changed).is_empty());
    changed.get_mut(&key).unwrap().visibility.clear();
    let pair=told(&store.records,&changed);
    assert_eq!(pair.len(),2);
    assert!(pair[0].visibility==a.visibility&&pair[1].visibility.is_empty());
    assert!(pair.iter().all(|x|!x.has_secrets()&&x.token_grants.is_empty()));
    [n.has_secrets(),!n.token_grants.is_empty(),n.authenticated_ms!=0,n.previous_name.is_some(),
        !n.owner_package.is_empty()].into_iter().filter(|v|*v).count()
}
""")

    def test_visibility(self):
        example(r"""
    write("one",b"kind\tA\tdev.owner\tdev.caller=3\n");
    write("many",b"kind\tA\tdev.owner\tdev.caller=3\nkind\tB\tdev.owner\tdev.caller=3\nkind\tC\tdev.owner\tdev.caller=3\n");
    let app=Recorder::default();
    let mut cost=vec![];
    for dir in ["one","many"]{
        let mut f=service(&app,dir,vec![]);f.refresh_accounts();
        let (rows,c)=measured(||f.accounts_shown("kind","dev.caller",false,true));
        assert!(rows.unwrap().is_empty());cost.push(c);
    }
    write("shown",b"kind\tA\tdev.owner\tdev.caller=2\nkind\tB\tdev.owner\nother\tC\tdev.owner\tdev.caller=1\n");
    let mut f=service(&app,"shown",vec![]);
    assert_eq!(f.accounts_shown("kind","dev.caller",false,true).unwrap().len(),2);
    assert_eq!(f.accounts_shown("kind","dev.caller",false,false).unwrap().len(),1);
    assert_eq!(f.accounts_shown("kind","dev.caller",true,false).unwrap().len(),2);
    let mut args=Writer::default();args.i32(-1).i32(0).i32(-1);
    let mut out=Writer::default();
    LOOKUPS.store(0,Relaxed);
    invoke(&mut f.accounts,&[known_type("kind",false)],GET_ACCOUNTS_AS_USER,&args,&mut out).unwrap();
    let reads=LOOKUPS.load(Relaxed);
    let mut expected=Writer::default();expected.i32(1).i32(1).string("A").string("kind").i32(-1);
    assert!(out.bytes==expected.bytes);
    let mut add=Writer::default();add.i32(1).string("A").string("kind").i32(-1).i32(-1).i32(0).i32(-1);
    let mut v=vault_at("add");
    assert!(matches!(invoke(&mut v,&[known_type("kind",false)],ADD_ACCOUNT_EXPLICITLY,&add,
        &mut Writer::default()),Err(Refusal::Exception(EX_SECURITY,_))));
    assert!(!Path::new("add").exists());
    LOOKUPS.store(0,Relaxed);
    let mut out=Writer::default();
    invoke(&mut v,&[known_type("kind",true)],ADD_ACCOUNT_EXPLICITLY,&add,&mut out).unwrap();
    let adds=LOOKUPS.load(Relaxed);
    assert!(out.bytes==1i32.to_le_bytes());assert_eq!(v.read().unwrap().len(),1);
    for (target,expected) in [(LEGACY_VISIBLE,2),("dev.caller",1),("dev.else",4)]{
        let mut q=Writer::default();q.i32(1).string("A").string("kind").i32(-1).string(target);
        let mut out=Writer::default();
        invoke(&mut v,&[known_type("kind",true)],GET_ACCOUNT_VISIBILITY,&q,&mut out).unwrap();
        assert!(out.bytes==i32::to_le_bytes(expected));
    }
    println!("hidden costs {cost:?}, types as user {reads}, add {adds}");
    assert_eq!(cost[0],cost[1]);assert_eq!((reads,adds),(3,1));
""")

    def test_reply(self):
        example(r"""
    write("data","kind\tA\tdev.owner\tdev.caller=1,dev.z=3\nkind\t🙂\tdev.owner\tdev.caller=2\n".as_bytes());
    let mut v=vault_at("data");v.read().unwrap();
    let mut hidden=known_type("hidden",false);hidden.visible=false;
    let types=[hidden,known_type("kind",true)];
    let mut costs=vec![];
    let mut check=|code,args:&Writer,want:&Writer|{
        let mut reply=Writer{bytes:Vec::with_capacity(2048)};
        reply.i32(7);
        let (out,cost)=measured(||invoke(&mut v,&types,code,args,&mut reply));
        out.unwrap();
        assert!(reply.bytes[..4]==7i32.to_le_bytes()&&reply.bytes[4..]==want.bytes);
        costs.push(cost.0);
        let mut growing=Writer::default();
        invoke(&mut v,&types,code,args,&mut growing).unwrap();
        assert!(growing.bytes==want.bytes);
    };
    let mut args=Writer::default();args.i32(0);
    let mut want=Writer::default();want.i32(1).i32(1).string("kind").string("dev.owner");
    for _ in 0..5{want.i32(0);}
    check(GET_AUTHENTICATOR_TYPES,&args,&want);
    let mut args=Writer::default();args.i32(-1).i32(0).i32(-1);
    let mut want=Writer::default();want.i32(2);
    for name in ["A","🙂"]{want.i32(1).string(name).string("kind").i32(-1);}
    check(GET_ACCOUNTS_AS_USER,&args,&want);
    check(GET_ACCOUNTS_FOR_PACKAGE,&args,&want);
    let mut args=Writer::default();args.i32(1).string("A").string("kind").i32(-1);
    let mut want=Writer::default();want.i32(2);
    for (p,x) in [("dev.caller",1),("dev.z",3)]{want.i32(0).string(p).i32(1).i32(x);}
    check(GET_PACKAGES_AND_VISIBILITY,&args,&want);
    let mut args=Writer::default();args.i32(-1).string("kind");
    let mut want=Writer::default();want.i32(2);
    for name in ["A","🙂"]{
        let mut payload=Writer::default();
        payload.string("android.accounts.Account").string(name).string("kind").i32(-1);
        want.i32(4).i32(payload.bytes.len() as i32);want.bytes.extend(payload.bytes);
        want.i32(1).i32(4);
    }
    check(GET_ACCOUNTS_AND_VISIBILITY,&args,&want);
    let (_,read)=measured(||v.read().unwrap().len());
    let mut account=Reader::new(&args.bytes);
    let (_,decode)=measured(||{account.nullable_string().unwrap();account.string().unwrap()});
    let mut key=Writer::default();key.i32(1).string("A").string("kind").i32(-1);
    let mut request=Reader::new(&key.bytes);
    let (_,key_cost)=measured(||read_account(&mut request).unwrap());
    let allowed=[0,read.0,read.0,read.0+key_cost.0,read.0+decode.0];
    println!("answer allocations {costs:?}, input plus vault {allowed:?}");
    assert_eq!(costs,allowed);
    let mut malformed=Writer::default();malformed.bytes.extend(&args.bytes);malformed.i32(9);
    let mut partial=Writer::default();
    assert!(matches!(invoke(&mut v,&types,GET_ACCOUNTS_AND_VISIBILITY,&malformed,&mut partial),
        Err(Refusal::Exception(EX_BAD_PARCELABLE,_))));
    assert!(partial.bytes.is_empty());
    let mut reply=Writer::default();
    invoke(&mut vault_at("empty"),&types,GET_ACCOUNTS_AND_VISIBILITY,&args,&mut reply).unwrap();
    assert!(reply.bytes==0i32.to_le_bytes());
""")

    def test_index(self):
        example(r"""
    let home=Path::new("admin");
    let dir=vault::accounts_dir(home);
    let (small,large)=vault::write_cases(&dir);
    let text=fs::read_to_string(dir.join("index.tsv")).unwrap();
    assert!(text.starts_with("kind\tA\tdev.owner\tdev.a=2,dev.b=3\t41\told\tdev.a=x%25%2c%09%0a%0d🙂,dev.b=x\n"));
    assert!(text.ends_with("kind\tB\tdev.owner\t\t0\t\t\n"));
    KEYS.store(0,Relaxed);
    let grants=list_token_grants(home).unwrap();
    let calls=KEYS.load(Relaxed);
    assert_eq!(grants.len(),2);assert!(grants[0].token_type=="x%,\t\n\r🙂");
    assert!(grants[1].package=="dev.b");
    assert_eq!(list_public(home).unwrap().len(),2);
    assert!(!dir.join("secrets.bin").exists());
    println!("index allocations {small} {large}, owned keys {calls}");
    assert_eq!(calls,2);assert_eq!(small,large);
""", r"""
pub(super) fn write_cases(dir:&Path)->(usize,usize){
    let a=super::record("kind","A");let b=super::record("kind","B");
    let key=a.key();let mut records=Records::from([(key.clone(),a),(b.key(),b)]);
    ensure_private_dir(dir).unwrap();
    let (out,small)=crate::measured(||save_all(dir,&records));out.unwrap();
    let a=records.get_mut(&key).unwrap();a.authenticated_ms=41;a.previous_name=Some("old".into());
    a.visibility.insert("dev.b".into(),3);a.visibility.insert("dev.a".into(),2);
    a.token_grants.insert(("dev.b".into(),"x".into()));
    a.token_grants.insert(("dev.a".into(),"x%,\t\n\r🙂".into()));
    let (out,large)=crate::measured(||save_all(dir,&records));out.unwrap();
    (small.0,large.0)
}
""")

    def test_put(self):
        example(r"""
    let mut map:BTreeMap<String,String>=(0..MAX_ENTRIES).map(|n|(n.to_string(),String::new())).collect();
    let replacement=Some("x".to_owned());
    let (answer,cost)=measured(||put(&mut map,"0",replacement));answer.unwrap();
    assert!(map.get("0").is_some_and(|v|v=="x"));
    assert!(put(&mut map,"more",Some(String::new())).is_err());
    assert!(put(&mut map,"0",Some("x".repeat(MAX_SECRET_LEN+1))).is_err());
    assert!(map.get("0").is_some_and(|v|v=="x"));
    assert!(put(&mut map,"",Some(String::new())).is_err());
    assert!(put(&mut map,&"k".repeat(MAX_SECRET_LEN+1),Some(String::new())).is_err());
    put(&mut map,"0",None).unwrap();put(&mut map,"unknown",None).unwrap();
    assert_eq!(map.len(),MAX_ENTRIES-1);
    put(&mut map,"more",Some("x".repeat(MAX_SECRET_LEN))).unwrap();
    println!("existing entry at capacity {cost:?}");
    assert_eq!(cost,(0,0));
""")
