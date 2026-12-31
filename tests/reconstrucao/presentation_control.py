"""The controller and compositor must agree with the original 13-byte wire format."""
import unittest

from .selecao import ROOT, function, pilot


class PresentationControl(unittest.TestCase):
    def test_packets(self):
        core = ROOT / "src/core"
        presenter = core / "app/activity/binder_domain/direct/presenter"
        sf = ROOT / "src/subsystems/android/display/surface_flinger/presentation"
        contract = core / "contracts/presentation.rs"
        control = function((presenter / "orders.rs").read_text(), "control")
        definitions = f'#[path="{contract}"] mod presentation; use presentation::{{Control, PACKET_SIZE}};'
        resize = function((sf / "control.rs").read_text(), "resize").replace("pub(super) ", "")
        encoder = """
fn encode(action:u8, pid:u32, size:[i32;2]) -> [u8;13] {
    match action {
        7 => Control::Presented,
        8 => Control::Resize(size),
        9 => Control::Close,
        _ => unreachable!(),
    }.packet(pid)
}
"""
        pilot("use std::io;\n" + definitions + control.replace("pub(super) ", "") + resize + encoder + r"""
fn main() {
    use io::ErrorKind::{PermissionDenied, InvalidData};
    let message = |width| ((0x80000008u64 << 32) | (480 << 16) | width) as i64;
    let (extent,packet) = resize(message(240),0x01020304,[240,480]).unwrap();
    assert_eq!(extent,[240,480]);
    assert_eq!(packet,[8,1,2,3,4,0,0,0,240,0,0,1,224]);
    assert_eq!(control(&packet,0x01020304,true).unwrap(),Control::Resize(extent));
    assert!(resize(message(239),0x01020304,[240,480]).is_none());
    assert!(resize(message(241),0x01020304,[240,480]).is_none());
    assert!(resize(message(240),0,[240,480]).is_none());
    for pid in [0x10203040u32,u32::MAX] {
        for action in 0..=u8::MAX {
            for [w,h] in [[0i32,0],[1,0],[0,2],[320,480],[i32::MIN,-1],[1,i32::MAX]] {
                let mut packet=[0;13];
                packet[0]=action;
                packet[1..5].copy_from_slice(&pid.to_be_bytes());
                packet[5..9].copy_from_slice(&w.to_be_bytes());
                packet[9..].copy_from_slice(&h.to_be_bytes());
                if action==8 || (matches!(action,7|9) && [w,h]==[0,0]) {
                    assert_eq!(encode(action,pid,[w,h]),packet);
                }
                for shown in [false,true] {
                    let valid = match action {
                        7 => !shown && (w,h)==(0,0),
                        8 => shown && w!=0 && h!=0,
                        9 => (w,h)==(0,0),
                        _ => false,
                    };
                    let result=control(&packet,pid,shown);
                    if valid {
                        let expected = match action {
                            7 => Control::Presented,
                            8 => Control::Resize([w,h]),
                            9 => Control::Close,
                            _ => unreachable!(),
                        };
                        assert_eq!(result.unwrap(),expected);
                    }
                    else { assert_eq!(result.unwrap_err().kind(),InvalidData); }
                    for other in [0,pid-1] {
                        assert_eq!(control(&packet,other,shown).unwrap_err().kind(),PermissionDenied);
                    }
                }
            }
        }
    }
    assert_eq!(control(&[0;13],0,false).unwrap_err().kind(),PermissionDenied);
}
""")
        self.assertNotIn("fn resize_packet(", (sf / "control.rs").read_text())
        self.assertNotIn("[0u8; 13]", (sf / "coordinator.rs").read_text())
