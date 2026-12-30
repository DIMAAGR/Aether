"""Check both published color files and the allocation count of the idmap."""
import unittest

from .constant_modules import pilot
from .properties_area import METER
from .selecao import ROOT


class DynamicColors(unittest.TestCase):
    def test_layout(self):
        package = ROOT / "src/subsystems/android/package"
        pilot(METER + f'#[path="{package}/dynamic_colors.rs"] mod colors;\n'
              + f'const TABLE:&str = include_str!("{package}/dynamic_colors.tsv");\n'
              + r"""
fn main() {
    let (bytes, allocations) = measured(colors::idmap);
    println!("idmap bytes={} allocations and growth={allocations:?}", bytes.len());
    let mut expected = vec![0u8; 3672];
    let rows:Vec<_> = TABLE.lines().map(|line| {
        let (id, value) = line.split_once(' ').unwrap();
        (u32::from_str_radix(id,16).unwrap(), u32::from_str_radix(value,16).unwrap())
    }).collect();
    assert_eq!(rows.len(), 142);
    fn word(dst:&mut [u8], at:usize, value:u32) {
        dst[at..at+4].copy_from_slice(&value.to_le_bytes());
    }
    expected[..4].copy_from_slice(b"IDMP");
    word(&mut expected,4,9);
    word(&mut expected,16,0x13);
    word(&mut expected,20,1);
    let mut at = 24;
    for text in [crate::core::constants::android::apk::FRAMEWORK_RES_APK,
                 colors::OVERLAY, "dynamic", ""] {
        word(&mut expected,at,text.len() as u32);
        expected[at+4..at+4+text.len()].copy_from_slice(text.as_bytes());
        at += 4 + text.len().next_multiple_of(4);
    }
    assert_eq!(at,144);
    for (at,value) in [(148,142),(152,142),(156,1),(3576,64),
                       (3640,28),(3644,0x001c0001),(3648,28),(3660,256),(3664,28)] {
        word(&mut expected,at,value);
    }
    for (i, (key,value)) in rows.into_iter().enumerate() {
        word(&mut expected,168+i*12,key);
        word(&mut expected,172+i*12,i as u32);
        word(&mut expected,176+i*12,1);
        word(&mut expected,1876+i*12,0x1c000008);
        word(&mut expected,1880+i*12,value);
    }
    assert_eq!(bytes.iter().zip(&expected).position(|(a,b)|a!=b),None);
    assert_eq!(bytes.len(),expected.len());
    assert_eq!(colors::overlay(),b"FRRO\x03\0\0\0\0\0\0\0\0\0\0\0");
    assert_eq!(allocations,(1,0));
}
""")
