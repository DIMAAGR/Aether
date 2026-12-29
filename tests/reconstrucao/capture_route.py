"""Inert command construction. Only explicit synthetic environment entries."""
import unittest

from .session_transfer import run


PUBLIC = "AETHER_BINDER_CAPTURE"
INTERNAL = "AETHER_TEST_BINDER_CAPTURE"
CONTROL = "AETHER_TEST_BINDER_CAPTURE_ACTIVITY_ONLY"
SELECT = "android.synthetic.IRoute:1,2"


def cases(*values):
    for value in values:
        env = {PUBLIC: value, INTERNAL: "android.synthetic.IPoison:7",
               CONTROL: "1", "AETHER_BINDER_COUNT": "1"}
        yield env
        yield dict(reversed(list(env.items())))


CHECK = r'''
fn check(phase:Phase,full:bool,hosted:bool,eligible:bool,valid:bool){
    reset(&[]);
    assert_eq!(go(phase,full,hosted),Ok(true));
    assert_eq!(argument("AETHER_TEST_BINDER_CAPTURE_ACTIVITY_ONLY"),Some(None));
    let spec=if eligible&&valid{Some("android.synthetic.IRoute:1,2".into())}else{None};
    assert_eq!(argument("AETHER_TEST_BINDER_CAPTURE"),Some(spec));
    assert_eq!(argument("AETHER_TEST_BINDER_COUNT"),eligible.then(||Some("1".into())));
    assert_eq!(argument("AETHER_BINDER_CAPTURE"),Some(None),"public selector still inherited");
}
'''


class CaptureRoute(unittest.TestCase):
    def test_scope(self):
        run(CHECK + r'''
fn main(){
    check(launch(Window::Background),true,true,true,true);
    check(launch(Window::Background),false,true,false,true);
    check(Phase::Install,true,true,false,true);
    check(Phase::Prepare,true,true,false,true);
    check(Phase::Preview(None,None),true,false,false,true);
}
''', scenarios=cases(SELECT))

    def test_rejected(self):
        run(CHECK + r'''
fn main(){
    check(launch(Window::Background),true,true,true,false);
}
''', scenarios=cases("a" * 1025, "android.synthetic.I:5!", b"bad\xff"))
