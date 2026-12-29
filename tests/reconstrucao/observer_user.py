"""AET-249. Per-user content notifications at dispatch, cache and forwarding."""
import unittest

from .activity_owners import method, unit
from .facades import example


FIXTURE = r"""
const URI:&str="content://notes/item";
fn message(user:i32,package:Option<&str>,target:i32)->Writer{
    let mut w=Writer::default();
    w.interface(DESCRIPTOR).i32(1).i32(1).i32(1).string8(Some(URI));
    w.null_binder();w.i32(0).i32(1).i32(user).i32(target);
    if let Some(p)=package{w.string(p);}else{w.i32(-1);}
    w
}
fn observed(app:&Recorder)->Facades<'_,Recorder>{
    let mut f=Facades::fixture(app);
    f.admit_authority(URI);
    f.uri_observers.push(UriObserver{uri:URI.into(),handle:3,descendants:false});
    f
}
"""


class ObserverUser(unittest.TestCase):
    def test_scope(self):
        example("content", FIXTURE + r"""
pub(super) fn run(){
    let app=Recorder::default();
    let mut f=observed(&app);
    for (user,package,target) in [(0,Some("demo"),35),(-2,Some("demo"),35),
            (0,Some("other"),26),(0,None,25)]{
        let w=message(user,package,target);
        assert_eq!(f.selected(&call(NOTIFY,&w,&[]),"demo").unwrap(),[0;4]);
        let mut expected=Writer::default();
        expected.interface("android.database.IContentObserver").i32(0)
            .i32(1).i32(1).i32(1).string8(Some(URI)).i32(1).i32(0);
        assert_eq!(app.sent.take(),[(3,ON_CHANGE_ETC,expected.bytes)]);
    }
    for (user,status) in [(1,EX_SECURITY),(-1,EX_SECURITY),(-3,EX_ILLEGAL_ARGUMENT),
                         (i32::MIN,EX_ILLEGAL_ARGUMENT),(i32::MAX,EX_SECURITY)]{
        let w=message(user,Some("demo"),35);
        let result=f.selected(&call(NOTIFY,&w,&[]),"demo");
        assert!(matches!(result,Err(Refusal::Exception(n,_)) if n==status),
            "unexpected status for {user}: {result:?}");
        assert!(app.sent.take().is_empty());
    }
    assert!(app.events.take().is_empty());
}
""", dispatch=True)

    def test_refusal(self):
        example("content", FIXTURE + r"""
pub(super) fn run(){
    let app=Recorder::default();
    let mut f=observed(&app);
    let mut malformed=message(-3,Some("demo"),35);
    malformed.i32(0);
    for (context,status) in [(b"visual".as_slice(),EX_BAD_PARCELABLE),(b"outside",EX_SECURITY)]{
        let mut c=call(NOTIFY,&malformed,&[]);
        c.security_context=context;
        assert!(matches!(f.selected(&c,"demo"),Err(Refusal::Exception(n,_)) if n==status));
    }
    let mut w=Writer::default();w.interface(DESCRIPTOR).i32(2);
    for u in [URI,"content://absent"]{w.i32(1).i32(1).string8(Some(u));}
    w.null_binder();w.i32(0).i32(1).i32(0).i32(35).string("demo");
    assert!(matches!(f.selected(&call(NOTIFY,&w,&[]),"demo"),
        Err(Refusal::Exception(EX_SECURITY,_))));
    let mut empty=Writer::default();empty.interface(DESCRIPTOR).i32(0);
    empty.null_binder();empty.i32(0).i32(1).i32(-3).i32(35).string("demo");
    assert_eq!(f.selected(&call(NOTIFY,&empty,&[]),"demo").unwrap(),[0;4]);
    assert!(app.sent.take().is_empty() && app.events.take().is_empty());
}
""", dispatch=True)

    def test_admission(self):
        session = unit("authority", "session")
        example("content", FIXTURE + r"""
struct Start{uid:u32,pid:u32}
impl Start{fn check_display(&self)->io::Result<()>{Ok(())}}
struct Client{start:Start,companions:Pids}
struct Pids;
impl Pids{fn contains(&self,pid:u32)->bool{pid==18}}
mod identity {
    use super::*;
    pub(super) struct Call<'a>{pub uid:u32,pub pid:u32,pub _data:&'a [u8]}
    impl Client{
        fn active(&self)->bool{true}
""" + method(session, "own_process") + "\npub(super) " + method(session, "session_client") + r"""
    }
}
pub(super) fn run(){
    let client=Client{start:Start{uid:10042,pid:17},companions:Pids};
    for (uid,pid,ok) in [(10042,17,true),(10042,18,true),(10042,19,false),
                         (110042,17,false),(110042,18,false)]{
        assert_eq!(client.session_client(&identity::Call{uid,pid,_data:&[]}),ok);
    }
    for (user,context,eligible) in [(0,b"visual".as_slice(),true),(-2,b"visual",true),
            (1,b"visual",false),(-3,b"visual",false),(0,b"outside",false)]{
        let app=Recorder::default();
        let mut f=Facades::fixture(&app);
        let w=message(user,Some("demo"),35);
        let mut c=call(NOTIFY,&w,&[]);
        c.uid=10042;c.security_context=context;
        // The provider is known to the app. A rejected notice must not even
        // present a name to find_observed or a payload to tell_neighbors.
        for uri in named(&c).unwrap_or_default(){f.admit_authority(&uri);}
        assert_eq!(f.knows_authority(URI),eligible,"admission for user {user}");
        assert_eq!(Notice::read(&c).is_ok(),eligible);
        assert_eq!(f.selected(&c,"demo").is_ok(),eligible);
        assert!(app.sent.take().is_empty());
    }
}
""", dispatch=True)
