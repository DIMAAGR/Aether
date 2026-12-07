//! Pontes estáticas da ABI Linux no hospedeiro ARM64 Darwin.

std::arch::global_asm!(
    include_str!("../../../../platforms/macos/thread_pointer/bridge_frame.S"),
    include_str!("linux_entry.S")
);

#[cfg(feature = "localized-clock-diagnostics")]
std::arch::global_asm!(
    include_str!("../../../../platforms/macos/thread_pointer/bridge_frame.S"),
    "
.text
.p2align 2
aether_save_frame _aether_diagnostic_clock_bridge
    mov x0, sp
    bl _aether_diagnostic_clock
    str x0, [sp]
aether_restore_frame
"
);

#[cfg(feature = "vdso-clock-diagnostics")]
std::arch::global_asm!(
    include_str!("../../../../platforms/macos/thread_pointer/bridge_frame.S"),
    "
.text
.p2align 2
aether_save_frame _aether_diagnostic_vdso_bridge
    mov x0, sp
    bl _aether_diagnostic_vdso_clock
    str x0, [sp]
aether_restore_frame
"
);
