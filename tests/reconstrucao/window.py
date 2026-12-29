"""Isolate the real window state machine and count searches without a live screen."""
from pathlib import Path
base = Path(__file__).resolve().parents[2] / "src/platforms/macos/window"
state_source = (base / "state/mod.rs").read_text().split("#[cfg(test)]\nmod tests;")[0]
for child in ("panels", "presentation"):
    body = (base / "state" / (child + ".rs")).read_text()
    state_source = state_source.replace(f"mod {child};", f"mod {child} {{\n{body}\n}}")
state=state_source.replace("f.number == number","{ crate::VISITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed); f.number == number }")
src='''
#![allow(dead_code)]
static VISITS: std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
mod pacing {
'''+(base/"pacing.rs").read_text()+'''
}
mod state {
'''+state+'''
mod reconstrucao_eventos {
use super::*;
use Action::*;
fn count()->usize {crate::VISITS.swap(0,std::sync::atomic::Ordering::Relaxed)}
#[test]
fn sinal_unico_e_retirada_ordenada() {
    let now=Now{at:100.,visible:true,asleep:false,locked:false,key:true,refresh:1./60.};
    let image=|number| Event::Image{number,size:[600,800],shared:true};
    let draw=|number|Event::Drawn{number,done:true};
    let gpu=|number|Event::Gpu{number,success:true};
    let display=|number|Event::Display{number,at:100.};
    let shown=|number|Shown{number,at:100.};
    let ready=||{
        let mut s=State::new(None,false,99.);
        assert_eq!(s.step(image(1),now),[Size([600,800]),Open,Draw(1)]);
        assert!(s.step(draw(1),now).is_empty());
        assert!(s.step(gpu(1),now).is_empty());
        assert_eq!(s.step(display(1),now),[Send(1),shown(1)]);
        assert_eq!(s.step(image(2),now),[Draw(2)]);
        assert!(s.step(draw(2),now).is_empty());
        s
    };
    let mut s=ready();
    assert_eq!(s.step(gpu(2),now),[Send(FRAME|2)]);
    assert_eq!(s.step(image(3),now),[Draw(3)]);
    assert!(s.step(draw(3),now).is_empty());
    count();
    assert!(s.step(display(3),now).is_empty());
    let screen=count();
    assert_eq!(s.step(gpu(3),now),[Send(FRAME|3)]);
    let device=count();
    assert_eq!(s.step(display(2),now),[Send(2),shown(2),Send(3),shown(3)]);
    for bad in [gpu(99),display(99),Event::Gpu{number:2,success:false},Event::Display{number:2,at:f64::NAN}] {
        let mut s=ready();
        assert_eq!(s.step(bad,now),[End{well:false}]);
        assert!(s.step(Event::Close,now).is_empty());
    }
    let mut s=ready();
    assert!(s.step(display(2),now).is_empty());
    assert_eq!(s.step(display(2),now),[End{well:false}]);
    let mut s=ready();
    let fit=||Event::Fit{size:[480,500],half:false};
    assert_eq!(s.step(fit(),now),[Send(code(8,500<<16|480))]);
    assert_eq!(s.step(Event::Input(7),now),[Send(i64::MIN|7)]);
    assert_eq!(s.step(Event::Close,now),[StopInput,Send(code(9,0))]);
    for event in [fit(),Event::Close,Event::Input(7),Event::Ended,gpu(2)] {
        assert!(s.step(event,now).is_empty());
    }
    assert_eq!(s.step(display(2),now),[shown(2),End{well:true}]);
    assert!(s.step(Event::Ended,now).is_empty());
    println!("visits display={screen} gpu={device}");
    assert_eq!([screen,device],[2,2]);
}
}
}
'''
