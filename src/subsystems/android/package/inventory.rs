use super::{DexHeader, LIBRARY_ALIGNMENT, Manifest};

/// ABIs do NDK. Outras pastas em `lib/` são relatadas como desconhecidas.
pub(super) const KNOWN_ABIS: &[&str] = &[
    "arm64-v8a",
    "armeabi-v7a",
    "x86",
    "x86_64",
    "riscv64",
    "armeabi",
    "mips",
    "mips64",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DexFile {
    pub name: String,
    pub header: DexHeader,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeLibrary {
    pub abi: String,
    pub known_abi: bool,
    pub path: String,
    pub size: u64,
    /// Sem compressão no APK.
    pub stored: bool,
    /// Offset dos dados no APK.
    pub data_offset: u64,
    pub sha256: String,
}

impl NativeLibrary {
    /// Pode ser mapeada diretamente do APK em páginas de 16 KiB.
    pub fn page_aligned(&self) -> bool {
        self.stored && self.data_offset % LIBRARY_ALIGNMENT == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    pub size: u64,
    pub sha256: String,
    pub entries: usize,
    pub manifest: Manifest,
    pub dex: Vec<DexFile>,
    pub native: Vec<NativeLibrary>,
}

impl Inventory {
    /// ABIs com bibliotecas, em ordem alfabética.
    pub fn abis(&self) -> Vec<&str> {
        let mut abis: Vec<&str> = self.native.iter().map(|l| l.abi.as_str()).collect();
        abis.sort_unstable();
        abis.dedup();
        abis
    }
}

/// `lib/<abi>/<nome>.so`, exatamente três componentes.
pub(super) fn native_abi(name: &str) -> Option<&str> {
    let mut parts = name.split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("lib"), Some(abi), Some(file), None) if file.ends_with(".so") => Some(abi),
        _ => None,
    }
}

/// `classes.dex` primeiro, depois `classes2.dex`, `classes3.dex`...
pub(super) fn dex_order(name: &str) -> u64 {
    name.trim_start_matches("classes")
        .trim_end_matches(".dex")
        .parse()
        .unwrap_or(1)
}
