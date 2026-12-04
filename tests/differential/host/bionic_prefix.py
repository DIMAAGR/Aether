"""Observa somente o prefixo do linker fixado em bionic.lock, no filho do driver."""
import hashlib
from pathlib import Path

import lldb


def observe(debugger):
    target = debugger.GetSelectedTarget()
    process = target.GetProcess()
    thread = process.GetSelectedThread()
    frame = thread.GetFrameAtIndex(0)
    try:
        assert thread.GetStopReason() == lldb.eStopReasonBreakpoint
        assert "bionic_boundary" in frame.GetFunctionName()
        entry = frame.FindVariable("entry").GetValueAsUnsigned()
        sp = frame.FindVariable("sp").GetValueAsUnsigned()
        assert entry and sp and sp % 16 == 0
        original = Path("target/differential/bionic/linker64").read_bytes()
        expected = Path("tests/differential/bionic.lock").read_text().split()[0]
        assert hashlib.sha256(original).hexdigest() == expected
        # Nesta revisão, p_offset == p_vaddr em todo o segmento RX.
        base = entry - 0x4c000
        assert frame.FindRegister("sp").SetValueFromCString(hex(sp))
        assert frame.SetPC(entry)
        for count in range(2048):
            frame = thread.GetFrameAtIndex(0)
            pc = frame.GetPC()
            offset = pc - base
            assert 0x4c000 <= offset < 0x15f9e0
            error = lldb.SBError()
            word = process.ReadMemory(pc, 4, error)
            assert error.Success() and word == original[offset:offset + 4]
            if offset == 0xaa6ac:
                assert word == bytes.fromhex("40d01bd5")
                tcb = frame.FindRegister("x0").GetValueAsUnsigned()
                assert sp - 4 * 16384 < tcb < sp
                print(f"TLS_BOUNDARY instructions={count} entry=0x4c000 pc=0xaa6ac "
                      f"opcode=d51bd040 tcb_on_stack=yes executed_msr=no")
                return
            insn = target.ReadInstructions(target.ResolveLoadAddress(pc), 1).GetInstructionAtIndex(0)
            assert insn.IsValid() and insn.GetMnemonic(target) not in ("svc", "msr", "mrs")
            thread.StepInstruction(False)
            assert thread.GetStopReason() in (lldb.eStopReasonPlanComplete, lldb.eStopReasonTrace)
        raise RuntimeError("limite de instruções atingido")
    finally:
        process.Kill()
