//! Pontes estáticas da ABI Linux no hospedeiro ARM64 Darwin.

std::arch::global_asm!(
    include_str!("../../../../platforms/macos/thread_pointer/bridge_frame.S"),
    include_str!("linux_entry.S")
);
