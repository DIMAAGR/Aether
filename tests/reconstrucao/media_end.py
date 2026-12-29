"""AET-249. Closed media sessions and queue deliveries through their existing nodes."""
import unittest

from .audio_alarm import example


ROUTES = r"""
fn owner(number:u64, callback:u32, listener:u32) -> Session {
    Session {number,callback,controllers:vec![listener],..Session::default()}
}

fn route(ss:&mut Sessions, app:&Recorder, node:u64, code:u32, w:&Writer, objects:&[u64])
        -> Result<Parcel,Refusal> {
    let mut request=call(code,w,objects);
    request.node=node;
    ss.answer_session(app,&request,"demo")
}

fn read_queue(ss:&mut Sessions, app:&Recorder, node:u64)->Vec<u8>{
    let mut w=Writer::default();
    w.interface(CONTROLLER);
    route(ss,app,node,GET_QUEUE,&w,&[]).unwrap().bytes
}

fn send(ss:&mut Sessions, app:&Recorder, node:u64, w:&Writer){
    assert!(ss.serves(node,SEND_LIST));
    assert!(route(ss,app,node,SEND_LIST,w,&[]).unwrap().bytes.is_empty());
}

fn first(count:i32)->Writer {
    let mut w=Writer::default();
    w.i32(count).i32(1).string(QUEUE_ITEM).i64(42);
    if count>1 {w.i32(0);}
    w
}

fn last()->Writer {
    let mut w=Writer::default();
    w.i32(1).string(QUEUE_ITEM).i64(43);
    w
}

fn destroy(ss:&mut Sessions, app:&Recorder, player:u64) {
    let mut w=Writer::default();
    w.interface(SESSION);
    assert_eq!(route(ss,app,player,DESTROY_SESSION,&w,&[]).unwrap().bytes,[0;4]);
}

fn ended(ss:&Sessions, app:&Recorder, dead:bool){
    let s=&ss.known[0];
    assert!(s.ended && s.controllers.is_empty() && s.coming.is_none() && s.queue.is_none());
    let mut w=Writer::default();
    w.interface(CONTROLLER_CALLBACK);
    assert_eq!(app.sent.take(),[(8,ON_SESSION_DESTROYED,w.bytes)]);
    assert_eq!(app.events.take(),[(7,if dead {3} else {2}),(8,2)]);
}
"""


class MediaEnd(unittest.TestCase):
    def test_destroy(self):
        example("media_session", ROUTES + r"""
pub(super) fn run(){
    let app=Recorder::default();
    let mut ss=Sessions::default();
    let s=owner(1,7,8);
    let (player,q,c)=(s.node(0),s.node(QUEUE_PART),s.node(CONTROLLER_PART));
    ss.known.push(s);
    send(&mut ss,&app,q,&first(1));
    assert_eq!(app.sent.take().len(),1);
    assert_ne!(read_queue(&mut ss,&app,c),[0;8]);
    destroy(&mut ss,&app,player);
    ended(&ss,&app,false);
    assert_eq!(read_queue(&mut ss,&app,c),[0;8]);
    send(&mut ss,&app,q,&first(1));
    assert_eq!(read_queue(&mut ss,&app,c),[0;8],"closed controller leaked late item");
    let mut empty=Writer::default(); empty.i32(0);
    send(&mut ss,&app,q,&empty);
    assert_eq!(read_queue(&mut ss,&app,c),[0;8]);
    destroy(&mut ss,&app,player);
    assert!(ss.known[0].queue.is_none() && ss.known[0].coming.is_none());
    assert!(app.sent.take().is_empty() && app.events.take().is_empty());
}
""")

    def test_death(self):
        example("media_session", ROUTES + r"""
pub(super) fn run(){
    let app=Recorder::default();
    let mut ss=Sessions::default();
    let s=owner(1,7,8);
    let other=owner(2,9,10);
    let (q,q2)=(s.node(QUEUE_PART),other.node(QUEUE_PART));
    ss.known.extend([s,other]);
    for node in [q,q2]{send(&mut ss,&app,node,&first(2));}
    assert!(ss.known.iter().all(|s|s.coming.is_some()));
    assert!(ss.died(&app,7));
    ended(&ss,&app,true);
    send(&mut ss,&app,q,&first(2));
    assert!(ss.known[0].coming.is_none(),"closed session retained first fragment");
    // With no retained first part the tail alone cannot start a new list.
    assert!(matches!(route(&mut ss,&app,q,SEND_LIST,&last(),&[]),
        Err(Refusal::Exception(EX_BAD_PARCELABLE,_))));
    assert!(ss.known[0].queue.is_none());
    assert!(!ss.died(&app,7));
    assert!(app.sent.take().is_empty() && app.events.take().is_empty());
    send(&mut ss,&app,q2,&last());
    let mut expected=Writer::default();
    expected.interface(CONTROLLER_CALLBACK).i32(1).i32(2)
        .string(QUEUE_ITEM).i32(1).i64(42).i32(1).i64(43);
    assert_eq!(app.sent.take(),[(10,ON_QUEUE_CHANGED,expected.bytes)]);
    assert!(ss.known[1].coming.is_none() && !ss.known[1].ended);
    ss.release(&app).unwrap();
    assert!(ss.known.is_empty());
    assert_eq!(app.events.take(),[(9,2),(10,2)]);
}
""")

    def test_controls(self):
        example("media_session", ROUTES + r"""
pub(super) fn run(){
    let app=Recorder::default();
    let mut ss=Sessions::default();
    let s=owner(1,7,8);
    let (player,q,c)=(s.node(0),s.node(QUEUE_PART),s.node(CONTROLLER_PART));
    ss.known.push(s);
    assert!(!ss.serves(q,2));
    send(&mut ss,&app,q,&first(2));
    assert_eq!(read_queue(&mut ss,&app,c),[0;8]);
    send(&mut ss,&app,q,&last());
    let mut expected=Writer::default();
    expected.i32(0).i32(1).i32(2).string(QUEUE_ITEM).i32(1).i64(42).i32(1).i64(43);
    assert_eq!(read_queue(&mut ss,&app,c),expected.bytes);
    assert_eq!(app.sent.take().len(),1);
    for closed in [false,true]{
        if closed {destroy(&mut ss,&app,player);ended(&ss,&app,false);}
        let mut missing=Writer::default();missing.i32(2);
        for w in [Writer::default(),first(-1),first(MAX_QUEUE+1),first(0),missing,last()]{
            assert!(matches!(route(&mut ss,&app,q,SEND_LIST,&w,&[]),
                 Err(Refusal::Exception(EX_BAD_PARCELABLE,_))));
        }
        assert!(matches!(route(&mut ss,&app,q,SEND_LIST,&Writer::default(),&[0]),
            Err(Refusal::Exception(EX_UNSUPPORTED_OPERATION,_))));
        assert_eq!(ss.known[0].queue.is_none(),closed);
        assert!(ss.known[0].coming.is_none());
        assert!(app.sent.take().is_empty() && app.events.take().is_empty());
    }
    ss.release(&app).unwrap();
    assert!(!ss.serves(q,SEND_LIST));
    assert!(route(&mut ss,&app,q,SEND_LIST,&first(1),&[]).is_err());
}
""")
