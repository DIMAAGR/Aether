"""Standalone lzip decoder. Synthetic members from the independent Python encoder."""
import lzma
import struct
import unittest
import zlib

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def member(data, bits):
    stream = lzma.compress(data, format=lzma.FORMAT_RAW, filters=[{
        "id": lzma.FILTER_LZMA1, "dict_size": 1 << bits, "lc": 3, "lp": 0, "pb": 2,
    }])
    return (b"LZIP\x01" + bytes([bits]) + stream
            + struct.pack("<IQQ", zlib.crc32(data), len(data), len(stream) + 26))


def setup(directory):
    first = bytes(range(256)) * 97
    second = b"abccba12345" * 900
    (directory / "first").write_bytes(member(first, 15))
    (directory / "second").write_bytes(member(second, 12))
    (directory / "empty").write_bytes(member(b"", 12))
    (directory / "plain").write_bytes(first + second)


def decoder():
    src = ROOT / "src/shared"
    checksum = (src / "algorithms/checksum.rs").read_text().split("/// Incremental Adler")[0]
    lzip = (src / "codecs/lzip.rs").read_text().split("#[cfg(test)]")[0]
    # Count only the model layout, including frees after success or error.
    counter = FRESH_COUNTER.replace(
        "FRESH.fetch_add(1, Relaxed);",
        "if layout.size()==std::mem::size_of::<Models>() { FRESH.fetch_add(1, Relaxed); }",
    ).replace(
        "unsafe { System.dealloc(ptr, layout) }",
        """if layout.size()==std::mem::size_of::<Models>() { FREED.fetch_add(1,Relaxed); }
        unsafe { System.dealloc(ptr, layout) }""",
    )
    return ("mod shared { pub mod algorithms { pub mod checksum {\n" + checksum
            + "\n}}}\nmod decoder {\n" + lzip + counter + r'''
static FREED:AtomicUsize=AtomicUsize::new(0);
const A:&[u8]=include_bytes!("first");
const B:&[u8]=include_bytes!("second");
const EMPTY:&[u8]=include_bytes!("empty");
const PLAIN:&[u8]=include_bytes!("plain");
const LIMITS: Limits=Limits{dictionary:1<<15,output:1<<24,ratio:200};
fn reset(){
    FRESH.store(0,Relaxed);
    FREED.store(0,Relaxed);
}
fn released(){
    assert_eq!(FRESH.load(Relaxed),FREED.load(Relaxed));
}
''')


class SharedCodecs(unittest.TestCase):
    def test_members(self):
        pilot(decoder() + r'''
pub fn run(){
    let stream=[A,EMPTY,B].concat().repeat(16);
    let expected=PLAIN.repeat(16);
    assert!(stream.len()<INPUT);
    let mut blocks=[0;2];
    for (index,step) in [1,65536].into_iter().enumerate(){
        let mut reader=LzipReader::new(&stream[..],LIMITS);
        let mut out=vec![0;step];
        let mut at=0;
        reset();
        assert_eq!(reader.read(&mut []).unwrap(),0);
        assert_eq!(FRESH.load(Relaxed),0);
        loop {
            let n=reader.read(&mut out).unwrap();
            if n==0 {break;}
            assert_eq!(&out[..n],&expected[at..at+n]);
            at+=n;
        }
        assert_eq!(at,expected.len());
        assert_eq!(reader.input.consumed,stream.len() as u64);
        released();
        blocks[index]=FRESH.load(Relaxed);
    }
    // No lookahead is available across members when input arrives byte by byte.
    let mut source=std::io::Read::chain(A,B);
    struct Fragment<T>(T);
    impl<T:Read> Read for Fragment<T> {
        fn read(&mut self,out:&mut [u8])->io::Result<usize>{
            let n=out.len().min(1);
            self.0.read(&mut out[..n])
        }
    }
    let mut fragmented=LzipReader::new(Fragment(&mut source),LIMITS);
    let mut out=Vec::new();
    fragmented.read_to_end(&mut out).unwrap();
    assert_eq!(out,PLAIN);
    eprintln!("model bytes {}, buffered allocations {blocks:?}",std::mem::size_of::<Models>());
    assert_eq!(blocks,[1,1]);
}
}
fn main(){decoder::run()}
''', setup)

    def test_isolation(self):
        pilot(decoder() + r'''
fn rejected(bytes:&[u8],limits:Limits,kind:ErrorKind,why:&str)->usize{
    let mut reader=LzipReader::new(bytes,limits);
    let mut scratch=[0u8;65536];
    reset();
    let error=loop{
        match reader.read(&mut scratch){
            Ok(0)=>panic!("unexpected success"),
            Ok(_)=>continue,
            Err(e)=>break e,
        }
    };
    assert_eq!(error.kind(),kind);
    assert!(error.to_string().contains(why),"{error}");
    // An active corrupt member can be held until Drop as before.
    if reader.member.is_none(){released();}
    assert_eq!(reader.read(&mut []).unwrap_err().kind(),ErrorKind::InvalidData);
    drop(reader);
    released();
    FRESH.load(Relaxed)
}
pub fn run(){
    use ErrorKind::*;
    let mut bad=B.to_vec();
    bad[B.len()-20]^=1;
    let cost=rejected(&[A,EMPTY,&bad].concat(),LIMITS,InvalidData,"CRC-32");
    for n in 1..B.len(){
        rejected(&[A,&B[..n]].concat(),LIMITS,UnexpectedEof,"truncado");
    }
    bad=B.to_vec();
    bad[B.len()-1]^=1;
    rejected(&[A,&bad].concat(),LIMITS,InvalidData,"tamanho");
    rejected(&[EMPTY,b"foreign"].concat(),LIMITS,InvalidData,"depois");
    rejected(&[EMPTY,A].concat(),Limits{dictionary:4096,..LIMITS},FileTooLarge,"dicionário");
    rejected(&[A,B,EMPTY].concat(),Limits{output:PLAIN.len() as u64-1,..LIMITS},FileTooLarge,"mais de");
    assert_eq!(cost,1);
}
}
fn main(){decoder::run()}
''', setup)
