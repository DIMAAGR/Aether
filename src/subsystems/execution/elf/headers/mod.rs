//! ELF consumers share a checked table decoder. The stream may ask how
//! much input it needs before it can decide whether the ABI is admissible.
//! Mapping remains the loader's responsibility after admission.
mod admission;
mod layout;

pub(super) use admission::verify_16k_wx_separation;
pub(super) use layout::{
    PT_GNU_RELRO, PT_LOAD, PT_NULL, ProgramHeaders, exec_scanners, executable_sections,
    header_table_end, parse, parse_compat_4k, parse_compat_4k_with_scs, parse_with_scs,
};
pub(crate) use layout::ScsScanner;

#[cfg(test)]
use super::{ElfError, ErrorKind, LoadSegment, PAGE_SIZE, SegmentFlags};
#[cfg(test)]
use admission::validate_load_impl;
#[cfg(test)]
use layout::{EHDR_SIZE, EM_AARCH64, ET_DYN, PF_R, PF_X, PHDR_SIZE, PT_INTERP};

#[cfg(test)]
fn validate_load(
    bytes: &[u8],
    segment: &LoadSegment,
    previous: Option<&LoadSegment>,
    granularity: u64,
) -> Result<(), ElfError> {
    validate_load_impl(bytes, bytes.len() as u64, segment, previous, granularity, None)
}

#[cfg(test)]
mod tests {
    use super::super::ElfImage;
    use super::*;

    #[test]
    fn rejects_non_elf_and_truncated_header() {
        assert_eq!(ElfImage::parse(b"").unwrap_err().kind, ErrorKind::Format);
        assert_eq!(
            ElfImage::parse(b"MZ\x90\x00").unwrap_err().kind,
            ErrorKind::Format
        );
        let err = ElfImage::parse(b"\x7fELF\x02\x01\x01").unwrap_err();
        assert_eq!(err.kind, ErrorKind::Format);
        assert!(err.message.contains("truncado"), "{err}");
    }

    fn header(class: u8, machine: u16, kind: u16) -> Vec<u8> {
        let mut h = vec![0u8; EHDR_SIZE];
        h[..4].copy_from_slice(b"\x7fELF");
        h[4] = class;
        h[5] = 1;
        h[6] = 1;
        h[16..18].copy_from_slice(&kind.to_le_bytes());
        h[18..20].copy_from_slice(&machine.to_le_bytes());
        h[20..24].copy_from_slice(&1u32.to_le_bytes());
        h[52..54].copy_from_slice(&(EHDR_SIZE as u16).to_le_bytes());
        h[54..56].copy_from_slice(&(PHDR_SIZE as u16).to_le_bytes());
        h
    }

    #[test]
    fn rejects_wrong_abi_before_reading_segments() {
        let x86_64 = header(2, 62, ET_DYN);
        let err = ElfImage::parse(&x86_64).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Abi);
        assert!(err.message.contains("x86-64"), "{err}");

        assert_eq!(
            ElfImage::parse(&header(1, EM_AARCH64, ET_DYN))
                .unwrap_err()
                .kind,
            ErrorKind::Abi
        );
        assert_eq!(
            ElfImage::parse(&header(2, EM_AARCH64, 2)).unwrap_err().kind,
            ErrorKind::Abi
        );
    }

    // PIE mínimo em memória com um PT_LOAD e um PT_INTERP.
    #[test]
    fn process_admission_validates_entry_and_interpreter_before_mapping() {
        let mut pie = header(2, EM_AARCH64, ET_DYN);
        pie.resize(256, 0);
        pie[24..32].copy_from_slice(&192u64.to_le_bytes());
        pie[32..40].copy_from_slice(&64u64.to_le_bytes());
        pie[56..58].copy_from_slice(&2u16.to_le_bytes());
        pie[64..68].copy_from_slice(&PT_LOAD.to_le_bytes());
        pie[68..72].copy_from_slice(&(PF_R | PF_X).to_le_bytes());
        pie[96..104].copy_from_slice(&256u64.to_le_bytes());
        pie[104..112].copy_from_slice(&256u64.to_le_bytes());
        pie[112..120].copy_from_slice(&PAGE_SIZE.to_le_bytes());
        pie[120..124].copy_from_slice(&PT_INTERP.to_le_bytes());
        pie[128..136].copy_from_slice(&200u64.to_le_bytes());
        pie[152..160].copy_from_slice(&4u64.to_le_bytes());
        pie[200..204].copy_from_slice(b"/ld\0");
        use super::super::ProcessImage;
        let image = ProcessImage::parse(&pie).unwrap();
        assert_eq!(
            (image.interpreter, image.entry, image.phdr),
            (Some("/ld"), 192, 64)
        );
        assert!(
            !ElfImage::parse(&pie)
                .unwrap_err()
                .message
                .contains("PT_INTERP")
        );
        for entry in [193u64, 256] {
            let mut broken = pie.clone();
            broken[24..32].copy_from_slice(&entry.to_le_bytes());
            assert!(ProcessImage::parse(&broken).is_err());
        }
        for name in [b"rel\0", b"/abc", b"/\0d\0"] {
            pie[200..204].copy_from_slice(name);
            assert!(ProcessImage::parse(&pie).is_err());
        }
        pie[128..136].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(ProcessImage::parse(&pie).is_err());
    }

    fn load(vaddr: u64, offset: u64, align: u64, flags: SegmentFlags) -> LoadSegment {
        LoadSegment {
            vaddr,
            memsz: 0x100,
            offset,
            filesz: 0x100,
            align,
            flags,
        }
    }

    const R: SegmentFlags = SegmentFlags {
        read: true,
        write: false,
        execute: false,
    };
    const RX: SegmentFlags = SegmentFlags {
        read: true,
        write: false,
        execute: true,
    };
    const RWX: SegmentFlags = SegmentFlags {
        read: true,
        write: true,
        execute: true,
    };

    #[test]
    fn load_admission_follows_16k_contract() {
        let file = vec![0u8; 0x1000];
        assert!(validate_load(&file, &load(0x4270, 0x270, 0x4000, RX), None, PAGE_SIZE).is_ok());

        let err =
            validate_load(&file, &load(0x1270, 0x270, 0x1000, RX), None, PAGE_SIZE).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Alignment);
        assert!(err.message.contains("4 KiB"), "{err}");

        let err =
            validate_load(&file, &load(0x4100, 0x200, 0x4000, RX), None, PAGE_SIZE).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Alignment);

        let err =
            validate_load(&file, &load(0x4000, 0, 0x4000, RWX), None, PAGE_SIZE).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Unsupported);

        let err =
            validate_load(&file, &load(0x4000, 0xf80, 0x4000, R), None, PAGE_SIZE).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Format);
        assert!(err.message.contains("truncado"), "{err}");
    }

    #[test]
    fn segments_must_not_share_a_host_page() {
        let file = vec![0u8; 0x1000];
        let first = load(0x0, 0x0, 0x4000, R);
        let second = load(0x200, 0x200, 0x4000, RX);
        let err = validate_load(&file, &second, Some(&first), PAGE_SIZE).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Alignment);
    }

    #[test]
    fn compat_4k_wx_separation_accepts_relro_boundary_and_rejects_mutable_overlap() {
        const RW: SegmentFlags = SegmentFlags {
            read: true,
            write: true,
            execute: false,
        };
        let rx = LoadSegment {
            vaddr: 0x0,
            memsz: 0x1200,
            offset: 0x0,
            filesz: 0x1200,
            align: 0x1000,
            flags: RX,
        };
        // RW starts on page 0 (0x2000), RELRO covers 0x2000..0x4000, mutable starts at 0x4000 (page 1).
        let rw = LoadSegment {
            vaddr: 0x2000,
            memsz: 0x3000,
            offset: 0x2000,
            filesz: 0x2800,
            align: 0x1000,
            flags: RW,
        };
        assert!(verify_16k_wx_separation(&[rx.clone(), rw.clone()], Some((0x2000, 0x2000))).is_ok());
        // Without RELRO, mutable RW at 0x2000 collides with RX on 16 KiB page 0 -> refused!
        let err = verify_16k_wx_separation(&[rx.clone(), rw.clone()], None).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Alignment);
        assert!(err.message.contains("conflito W^X"), "{err}");
        // Partial RELRO ending at 0x3000 leaves mutable RW at 0x3000..0x4000 on page 0 -> refused!
        assert!(verify_16k_wx_separation(&[rx, rw], Some((0x2000, 0x1000))).is_err());
    }
}
