"""AET-250. Isolate the actual Shell::turn without creating an AppKit window."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


BASE = ROOT / "src/platforms/macos/window"


def run(machine, boundary, case):
    shell = (BASE / "shell.rs").read_text()
    start = shell.index("    fn turn(&mut self,")
    turn = shell[start:shell.index("\n    }", start) + 6]
    pilot(FRESH_COUNTER + machine + r"""
use std::collections::VecDeque;
static SAMPLES:AtomicUsize=AtomicUsize::new(0);
static CLOCK:AtomicUsize=AtomicUsize::new(1);
static READS:AtomicUsize=AtomicUsize::new(0);
fn uptime()->f64 {
    READS.fetch_add(1,Relaxed);
    CLOCK.load(Relaxed) as f64
}
struct Shell {
    state:State,tick:Option<f64>,wakes:Vec<(f64,f64)>,actions:Vec<Action>,links:Vec<bool>
}
impl Shell {
    fn new(state:State)->Self {
        Self{state,tick:None,wakes:Vec::with_capacity(16),
             actions:Vec::with_capacity(24),links:Vec::with_capacity(16)}
    }
    fn follow(&mut self,wanted:bool) { self.links.push(wanted); }
    fn wake_at(&mut self,due:f64,now:f64) { self.wakes.push((due,now)); }
""" + boundary + turn + "\n}\nfn main(){\n" + case + "\n}\n")


class WindowPacket(unittest.TestCase):
    def test_turn_work(self):
        state = (BASE / "state.rs").read_text().split("#[cfg(test)]\nmod tests;")[0]
        machine = ("\nmod pacing {\n" + (BASE / "pacing.rs").read_text()
                   + "\n}\nmod state {\n" + state + "\n}\nuse state::*;\n")
        run(machine, r"""
    fn now(&self)->Now {
        SAMPLES.fetch_add(1,Relaxed);
        Now{at:uptime(),visible:true,asleep:false,locked:false,key:true,refresh:1./60.}
    }
    fn act(&mut self,action:Action)->Option<Event> {
        self.actions.push(action);
        if let Action::Draw(number)=action {Some(Event::Drawn{number,done:true})}else{None}
    }
""", r"""
    use Action::*;
    let mut s=Shell::new(State::new(None,false,0.));
    let before=FRESH.load(Relaxed);
    s.turn(Event::Sight);
    let init=FRESH.load(Relaxed)-before;
    assert_eq!(s.wakes,[(60.,1.)]);
    let before=FRESH.load(Relaxed);
    s.turn(Event::Sight);
    let idle=FRESH.load(Relaxed)-before;
    assert_eq!(s.wakes.len(),1);
    let clock=READS.load(Relaxed);
    let image=|number|Event::Image{number,size:[600,800],shared:false};
    let gpu=|number|Event::Gpu{number,success:true};
    let display=|number|Event::Display{number,at:1.};
    s.turn(image(1));
    s.turn(gpu(1));
    s.turn(display(1));
    assert_eq!(s.tick,None);
    s.turn(image(2));
    s.turn(Event::Close);
    s.turn(Event::Ended);
    assert!(!s.state.reads());
    s.turn(gpu(2));
    s.turn(display(2));
    assert_eq!(s.tick,None);
    assert_eq!(s.wakes,[(60.,1.),(13.,1.)]);
    assert_eq!(s.actions,[Size([600,800]),Open,Draw(1),Send(1),Shown{number:1,at:1.},
        Draw(2),StopInput,Send(i64::MIN|9<<32),Shown{number:2,at:1.},End{well:true}]);
    assert_eq!(s.links,[false;10]);
    assert_eq!((init,idle,clock,SAMPLES.load(Relaxed)),(0,0,3,12));
""")

    def test_turn_order(self):
        run(r"""
type Action=u8;
type Event=u8;
struct State { seen:Vec<(Event,f64)>, due:Option<f64> }
impl State {
    fn step(&mut self,event:Event,now:Now)->Vec<Action> {
        self.seen.push((event,now.at));
        match event {
            1=>vec![2,3],2=>vec![4,5],3=>vec![6],4=>vec![7],
            7=>{self.due=Some(40.);vec![0]},
            8=>{self.due=None;vec![]},
            _=>vec![]
        }
    }
    fn deadline(&self)->Option<f64>{self.due}
    fn refreshes(&self)->bool{self.due.is_some()}
}
struct Now {at:f64}
""", r"""
    fn now(&self)->Now {
        SAMPLES.fetch_add(1,Relaxed);
        Now{at:uptime()}
    }
    fn act(&mut self,action:Action)->Option<Event> {
        self.actions.push(action);
        CLOCK.fetch_add(1,Relaxed);
        (action!=0).then_some(action)
    }
""", r"""
    let mut s=Shell::new(State{seen:vec![],due:Some(15.)});
    s.turn(1);
    assert_eq!(s.state.seen,[(1,1.),(2,3.),(3,5.),(4,6.),(5,7.),(6,7.),(7,7.)]);
    assert_eq!(s.actions,[2,3,4,5,6,7,0]);
    assert_eq!(s.wakes,[(40.,8.)]);
    assert_eq!(s.tick,Some(40.));
    s.turn(8);
    assert_eq!(s.tick,None);
    assert_eq!(s.links,[true,false]);
    assert_eq!(s.wakes.len(),1);
    assert_eq!((SAMPLES.load(Relaxed),READS.load(Relaxed)),(8,9));
""")
