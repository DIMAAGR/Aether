use std::time::Instant;

// Benign benchmark of the same direct, prelinked C-ABI bridge: GETPID only.
// Save the caller's preserved registers, use the returned PID as the checksum.
std::arch::global_asm!(r#"
.text
.p2align 2
_quickcore_measure_getpid:
    stp x29, x30, [sp, #-16]!
    stp x19, x20, [sp, #-16]!
    mov x19, x0
    mov x20, #0
1:  mov x8, #172
    bl _aether_linux_svc_bridge
    add x20, x20, x0
    subs x19, x19, #1
    b.ne 1b
    mov x0, x20
    ldp x19, x20, [sp], #16
    ldp x29, x30, [sp], #16
    ret
"#);
unsafe extern "C" { fn quickcore_measure_getpid(count:u64)->u64; }
#[test]
fn getpid_bridge() {
    let count=500_000;
    let pid=std::process::id() as u64;
    let expect=count*pid;
    for i in 0..9 {
        let now=Instant::now();
        // SAFETY: count is positive. The routine follows AAPCS64 and calls
        // the existing guest GETPID bridge with a valid, aligned stack.
        let sum=unsafe {quickcore_measure_getpid(count)};
        let elapsed=now.elapsed().as_nanos();
        assert_eq!(sum,expect);
        println!("GETPID {i} {count} {pid} {sum} {elapsed}");
    }
}
