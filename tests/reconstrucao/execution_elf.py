"""Isolated ELF admission and lookup. No library is mapped or executed."""
import re
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def exercise(case):
    def setup(directory):
        src = ROOT / "src"
        elf = src / "subsystems/execution/elf"
        for path in elf.rglob("*.rs"):
            body = path.read_text().split("#[cfg(test)]")[0]
            if path.name == "symbols.rs":
                for name, metric in [("gnu_lookup", "LOOKUPS"), ("read_symbol", "READS")]:
                    body, count = re.subn(
                        rf"(\bfn {name}\b[^{{]*\{{)",
                        rf"\1 super::{metric}.fetch_add(1, super::Relaxed);", body,
                    )
                    assert count == 1
            if path == elf / "mod.rs":
                body += COUNTERS + case
            dest = directory / "elf" / path.relative_to(elf)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(body)
        (directory / "units.rs").write_text((src / "core/constants/units/bytes.rs").read_text())
        (directory / "protection_display.rs").write_text((src / "shared/protection_display.rs").read_text())
        (directory / "le.rs").write_text((src / "shared/codecs/binary/little_endian.rs").read_text())

    pilot(FRESH_COUNTER + r'''
mod units;
mod le;
mod core {pub mod constants {pub mod units {pub(crate) use crate::units::*;}}}
pub(crate) mod protection_display;
mod shared {pub(crate) use crate::protection_display;pub mod codecs {pub mod binary {pub mod little_endian {pub(crate) use crate::le::*;}}}}
mod elf;
fn main(){elf::run()}
''', setup)


COUNTERS = r'''
use crate::{FRESH,Relaxed,AtomicUsize};
static READS:AtomicUsize=AtomicUsize::new(0);
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
fn segment(start:u64,len:u64,kind:u32)->LoadSegment{
    LoadSegment{vaddr:start,memsz:len,offset:start,filesz:len,align:4096,
        flags:SegmentFlags{read:true,write:kind==1,execute:kind==2}}
}
'''


class ExecutionElf(unittest.TestCase):
    def test_wx(self):
        exercise(r'''
fn reference(s:&[LoadSegment],relro:Option<(u64,u64)>)->Result<(),ElfError>{
    let (lo,hi)=match relro {
        Some((start,size)) if size>0=>(start,start.checked_add(size).ok_or_else(||format_err("PT_GNU_RELRO overflow"))?),
        _=>(u64::MAX,u64::MAX),
    };
    for w in s.iter().filter(|w|w.flags.write){
        for (start,end) in [(w.vaddr,w.end().min(lo)),(w.vaddr.max(hi),w.end())] {
            if start>=end{continue}
            for page in start/PAGE_SIZE..=(end-1)/PAGE_SIZE {
                let addr=page*PAGE_SIZE;
                if s.iter().any(|x| x.flags.execute && x.vaddr<addr+PAGE_SIZE && x.end()>addr) {
                    return Err(ElfError::new(ErrorKind::Alignment,format!(
                        "conflito W^X na página de 16 KiB {addr:#x}: código executável e dados mutáveis fora de PT_GNU_RELRO ({start:#x}..{end:#x}) compartilham a mesma página"
                    )))
                }
            }
        }
    }
    Ok(())
}
fn compare(s:&mut [LoadSegment],order:usize,spans:&[Option<(u64,u64)>])->usize{
    if order==s.len(){
        for &span in spans {
            assert_eq!(headers::verify_16k_wx_separation(s,span),reference(s,span),"{s:?} {span:?}");
        }
        return spans.len();
    }
    let mut n=0;
    for i in order..s.len(){
        s.swap(order,i);
        n+=compare(s,order+1,spans);
        s.swap(order,i);
    }
    n
}
pub fn run(){
    let mut spans=vec![None,Some((u64::MAX,0)),Some((u64::MAX,1)),Some((0,u64::MAX))];
    let cuts=[0,1,4096,8192,16383,16384,16385,20480,24576,28672];
    for (i,&start) in cuts.iter().enumerate(){
        for &end in &cuts[i..]{spans.push(Some((start,end-start)))}
    }
    let mut n=0;
    for mask in 0..81{
        let mut s=[segment(0,4096,mask%3),segment(4096,16384,mask/3%3),
                   segment(20480,4096,mask/9%3),segment(24576,4096,mask/27)];
        n+=compare(&mut s,0,&spans);
    }
    assert_eq!(n,81*24*spans.len());
    let large=[segment(0,MAX_IMAGE_SPAN-PAGE_SIZE,2),segment(MAX_IMAGE_SPAN-PAGE_SIZE,PAGE_SIZE,1)];
    FRESH.store(0,Relaxed);
    headers::verify_16k_wx_separation(&large,None).unwrap();
    let count=FRESH.load(Relaxed);
    eprintln!("{n} comparisons, {count} allocations");
    assert_eq!(count,0);
}
''')

    def test_symbols(self):
        exercise(r'''
fn image(bytes:&[u8])->ElfImage<'_>{
    ElfImage{bytes,segments:vec![segment(0,bytes.len() as u64,2)],
        tables:DynamicTables{symtab:160,strtab:128,strsz:12,gnu_hash:32},
        soname:None,needed:None,versioned_symbols:false,relocations:vec![],relro:None,
        executable_stack_requested:false,initializers:vec![],finalizers:vec![],compat_4k:false}
}
fn store(b:&mut [u8],at:usize,x:u32){b[at..at+4].copy_from_slice(&x.to_le_bytes())}
fn reset(){READS.store(0,Relaxed);LOOKUPS.store(0,Relaxed);}
fn counts()->(usize,usize){(READS.load(Relaxed),LOOKUPS.load(Relaxed))}
pub fn run(){
    let mut b=[0u8;512];
    // Bucket 0 selects an equal chain hash with another name before "exit".
    for (at,x) in [(32,1),(36,1),(40,1),(56,1),(60,0x7c967e3e),(64,0x7c967e3f)]{
        store(&mut b,at,x);
    }
    b[128..140].copy_from_slice(b"\0other\0exit\0");
    for (row,name) in [(184,1),(208,7)]{
        store(&mut b,row,name);
        b[row+4]=0x12;
        b[row+6]=1;
        store(&mut b,row+8,256);
        store(&mut b,row+16,4);
    }
    reset();
    let func=image(&b).find_function("exit").unwrap();
    assert_eq!((func.name(),func.value(),func.size()),("exit",256,4));
    let collision=counts();
    reset();
    assert_eq!(image(&b).absolute_symbol(2).unwrap(),RelocationSource::Defined(func.clone()));
    let absolute_collision=counts();
    store(&mut b,56,2);
    reset();
    assert_eq!(image(&b).absolute_symbol(2).unwrap(),RelocationSource::Defined(func.clone()));
    let absolute=counts();
    reset();
    assert_eq!(image(&b).find_function("exit").unwrap(),func);
    let direct=counts();
    assert_eq!(image(&b).find_function("missing").unwrap_err().kind,ErrorKind::Symbol);
    let mut changed=b;
    changed[214]=0;
    reset();
    assert_eq!(image(&changed).absolute_symbol(2).unwrap(),RelocationSource::Imported("exit".into()));
    assert_eq!(counts(),(1,0));
    assert!(image(&changed).find_function("exit").unwrap_err().message.contains("importado"));
    changed=b;
    store(&mut changed,56,1);
    store(&mut changed,184,7);
    let mismatch=image(&changed).absolute_symbol(2).unwrap_err();
    assert_eq!(mismatch.kind,ErrorKind::Format);
    assert!(mismatch.message.contains("inconsistente"));
    changed=b;
    store(&mut changed,36,3);
    assert!(image(&changed).find_function("exit").unwrap_err().message.contains("symoffset"));
    changed=b;
    store(&mut changed,208,12);
    assert!(image(&changed).absolute_symbol(2).unwrap_err().message.contains("tabela de strings"));
    changed=b;
    changed[212]=0x22;
    assert_eq!(image(&changed).absolute_symbol(2).unwrap_err().kind,ErrorKind::Unsupported);
    assert_eq!(image(&changed).find_function("exit").unwrap(),func);
    changed=b;
    store(&mut changed,216,510);
    assert!(image(&changed).absolute_symbol(2).unwrap_err().message.contains("fora de um segmento executável"));
    changed=b;
    changed[215]=0xff;
    assert!(image(&changed).absolute_symbol(2).unwrap_err().message.contains("reservado"));
    let observed=[direct,absolute,collision,absolute_collision];
    eprintln!("symbol reads and lookups {observed:?}");
    assert_eq!(observed,[(1,1),(1,1),(2,1),(2,1)]);
}
''')
