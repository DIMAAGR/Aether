"""AET-249. Probe the requested Layout, preflight and sensitive error path."""
import unittest

from .transport_buffer import check


def instrument(source):
    begin = "FRESH.fetch_add(1, Relaxed);"
    assert source.count(begin) == 1
    return ("static FIRST_SIZE:AtomicUsize=AtomicUsize::new(0);\n" + source.replace(
        begin, "if FRESH.fetch_add(1,Relaxed)==0 {FIRST_SIZE.store(layout.size(),Relaxed);}"
    ))


def interrupt(source):
    # Vec normally accepts the whole payload. Exercise the actual error edge
    # immediately after the first three synthetic bytes have entered the Vec.
    write = "stream.write_all(bytes)"
    assert source.count(write) == 1
    return source.replace(write, """
        stream.write_all(&bytes[..3])?;
        Err(io::ErrorKind::BrokenPipe.into())
    """)


class ParcelPlan(unittest.TestCase):
    def test_exact_layout(self):
        check(r'''
    #[derive(Default)]
    struct Short(Vec<u8>);
    impl Write for Short {
        fn write(&mut self, input:&[u8])->io::Result<usize> {
            let n=input.len().min(3);
            self.0.extend_from_slice(&input[..n]);
            Ok(n)
        }
        fn flush(&mut self)->io::Result<()>{Ok(())}
    }
    let mut excess=vec![];
    for (region,tag,suffix,credit) in [
        (None,0,vec![],false),
        (Some(Graphics(9)),6,9u64.to_le_bytes().to_vec(),false),
        (Some(Graphics(9)),10,9u64.to_le_bytes().to_vec(),true),
        (Some(Fonts(10)),2,10u64.to_le_bytes().to_vec(),false),
        (Some(Profile(42)),9,42u32.to_le_bytes().to_vec(),false),
        (Some(Drawing(11,7)),7,vec![11,0,0,0,0,0,0,0,7,0,0,0],false),
        (Some(Drawing(11,7)),11,vec![11,0,0,0,0,0,0,0,7,0,0,0],true),
        (Some(Settings([33;36])),4,vec![33;36],false),
    ] {
        let p=Parcel{region,file:region.map(|_|()),graphics_credit:credit.then_some(()),
            graphics_reader:matches!(region,Some(Graphics(_))).then_some(()),
            bytes:vec![0x7a;63],offsets:vec![8,32],..Default::default()};
        let mut expected=vec![2,tag];
        expected.extend(8u64.to_le_bytes());
        expected.extend(32u64.to_le_bytes());
        expected.extend(63u32.to_le_bytes());
        expected.extend([0x7a;63]);
        expected.extend(suffix);
        let mut stream=Short::default();
        parcel::write_parcel(&mut stream,&p).unwrap();
        assert_eq!(stream.0,expected);
        let mut request=vec![5,8,7,6,5,4,3,2,1];
        request.extend(HANDLE.to_le_bytes());
        request.extend(1u32.to_le_bytes());
        request.extend(0u32.to_le_bytes());
        request.extend(expected);
        let target=request.len();
        let remote=RemoteContext::fixture(request,0,&[],Some(&p));
        remote.submit_parcel(TID,false,HANDLE,1,0,&p).unwrap();
        assert_eq!(remote.seen.get(),Some((1,0)));
        excess.push(FIRST_SIZE.load(Relaxed) as isize-target as isize);
    }
    for tag in [1,5,12,13,14,15,16,17] {
        let p=Parcel{file:(tag!=13).then_some(()),input_channel:tag==5,
            document:tag==12||tag==14,write_only:tag==14,provided:tag==15,
            shared:tag==16,bridge:tag==17,withheld:tag==13,..Default::default()};
        let mut stream=Short::default();
        parcel::write_parcel(&mut stream,&p).unwrap();
        assert_eq!(stream.0,[0,tag,0,0,0,0]);
    }
    let mut buf=vec![];
    assert!(parcel::write_payload(&mut buf,&vec![1;MAX_PARCEL+1]).is_err());
    assert!(buf.is_empty());
    eprintln!("excess bytes {excess:?}");
    assert_eq!(excess,[0;8]);
''', instrument)

    def test_invalid_before_allocation(self):
        check(r'''
    let mut costs=vec![];
    for p in [
        Parcel{bytes:vec![0;MAX_PARCEL+1],..Default::default()},
        Parcel{offsets:vec![0;65],..Default::default()},
        Parcel{bytes:vec![0;MAX_PARCEL],region:Some(Graphics(1)),file:Some(()),..Default::default()},
        Parcel{graphics_credit:Some(()),..Default::default()},
        Parcel{graphics_reader:Some(()),..Default::default()},
        Parcel{withheld:true,file:Some(()),..Default::default()},
        Parcel{document:true,..Default::default()},
        Parcel{region:Some(Profile(7)),..Default::default()},
    ] {
        let mut stream=vec![];
        assert_eq!(parcel::write_parcel(&mut stream,&p).unwrap_err().kind(),io::ErrorKind::InvalidInput);
        assert!(stream.is_empty());
        let r=RemoteContext::fixture(vec![],0,&[],Some(&p));
        assert_eq!(r.submit_parcel(TID,false,HANDLE,1,0,&p).unwrap_err().kind(),io::ErrorKind::InvalidInput);
        assert_eq!(r.seen.get(),None);
        costs.push(cost());
    }
    eprintln!("rejected {costs:?}");
    assert_eq!(costs,[(0,0);8]);
''')

    def test_partial_write_cleanup(self):
        check(r'''
    let mut sizes=vec![];
    for (clear,flags) in [(false,0),(true,0),(false,32),(true,32)] {
        let p=Parcel{bytes:vec![0xa5;22],clear,..Default::default()};
        let r=RemoteContext::fixture(vec![],0,&[],Some(&p));
        let error=r.submit_parcel(TID,false,HANDLE,1,flags,&p).unwrap_err();
        assert_eq!(error.kind(),io::ErrorKind::BrokenPipe);
        assert_eq!(r.seen.get(),None);
        assert_eq!(p.bytes,[0xa5;22]);
        sizes.push(WIPED.load(Relaxed));
    }
    eprintln!("partial cleanup {sizes:?}");
    assert_eq!(sizes,[0,30,30,30]);
''', interrupt)
