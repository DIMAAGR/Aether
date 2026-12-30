//! Standalone AET-243 pilot. Compile the real parser, without loading an
//! Android image or starting the runtime. Run only the named pilot.
#![allow(dead_code, unused_imports)]

#[path = "../../src/shared/codecs/binary/little_endian.rs"]
pub(crate) mod little_endian;
#[path = "../../src/core/constants/units/bytes.rs"]
pub(crate) mod units;
mod core {
    pub mod constants {
        pub(crate) use crate::units;
    }
}
#[path = "../../src/shared/protection_display.rs"]
pub(crate) mod protection_display;
mod shared {
    pub(crate) use crate::protection_display;
    pub mod codecs {
        pub mod binary {
            pub(crate) use crate::little_endian;
        }
    }
}
#[path = "../../src/subsystems/execution/elf/mod.rs"]
mod elf;

fn image() -> [u8; 176] {
    let mut b = [0; 176];
    b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    b[16] = 3;
    b[18] = 183;
    b[20] = 1;
    b[32] = 64;
    b[52] = 64;
    b[54] = 56;
    b[56] = 2;
    // PT_NULL then PT_LOAD. The scanner must reach the last exact row.
    b[120] = 1;
    b[124] = 5;
    b[152] = 176;
    b[160] = 176;
    b[168..176].copy_from_slice(&16384u64.to_le_bytes());
    b
}

#[test]
fn prefix_and_admission_have_distinct_contracts() {
    use elf::{ErrorKind, LibraryCompatibility, header_table_end, inspect_library_compatibility};
    let mut b = image();
    assert_eq!(header_table_end(&b[..63]), None);
    assert_eq!(header_table_end(&b[..64]), Some(176));
    assert_eq!(
        inspect_library_compatibility(&b[..175]).unwrap_err().kind,
        ErrorKind::Format
    );
    assert_eq!(
        inspect_library_compatibility(&b),
        Ok(LibraryCompatibility::Native16k(1))
    );
    b[18] = 62;
    assert_eq!(header_table_end(&b[..64]), Some(176));
    assert_eq!(
        inspect_library_compatibility(&b[..64]).unwrap_err().kind,
        ErrorKind::Abi
    );
    b[56] = 64;
    assert_eq!(header_table_end(&b), Some(64 + 64 * 56));
    for count in [0, 65] {
        b[56] = count;
        assert_eq!(header_table_end(&b), None);
    }
    b[56] = 1;
    b[32..40].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(header_table_end(&b), None);

    let mut b = image();
    b[168..176].copy_from_slice(&4096u64.to_le_bytes());
    assert!(matches!(
        inspect_library_compatibility(&b),
        Ok(LibraryCompatibility::Compat4kWxSafe { .. })
    ));
    b[124] = 7;
    assert_eq!(
        inspect_library_compatibility(&b).unwrap_err().kind,
        ErrorKind::Unsupported
    );

    // A green behavioral baseline alone would miss a second table parser.
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/subsystems/execution/elf");
    assert!(
        !root.join("headers.rs").exists(),
        "layout and load policy still share headers.rs"
    );
    let read = |name: &str| std::fs::read_to_string(root.join("headers").join(name)).unwrap();
    let layout = read("layout.rs");
    let admission = read("admission.rs");
    let facade = read("mod.rs");
    assert!(
        layout.contains("fn header_table_end(") && layout.contains("fn parse_with_granularity(")
    );
    assert!(
        admission.contains("fn validate_load_impl(")
            && admission.contains("fn verify_16k_wx_separation(")
    );
    assert!(facade.contains("mod layout;") && facade.contains("mod admission;"));
    assert_eq!(layout.matches("u64_at(bytes, 32)").count(), 1);
    assert_eq!(layout.matches("chunks_exact(PHDR_SIZE)").count(), 1);
}

#[test]
fn package_cache_covers_header_sources() {
    // A split cannot silently drop a source from the installation verdict.
    let code = include_str!("../../src/subsystems/android/package/contents.rs");
    let rules = code
        .split_once("const RULES: u64 = {")
        .unwrap()
        .1
        .split_once("};")
        .unwrap()
        .0;
    let steps: String = rules
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::split_whitespace)
        .collect();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/subsystems/execution/elf/headers");
    for entry in root.read_dir().unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            let file = path.file_name().unwrap().to_str().unwrap();
            let step = format!(
                r#"lethash=digest(hash,include_bytes!("../../execution/elf/headers/{file}"));"#
            );
            assert_eq!(steps.matches(&step).count(), 1, "{file}");
        }
    }
    assert!(!steps.contains("elf/headers.rs"));
}
