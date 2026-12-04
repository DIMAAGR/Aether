"""Observa somente o prefixo do linker fixado em bionic.lock, no filho do driver."""
import hashlib
import struct
from pathlib import Path

import lldb


def observe(debugger, through_tls=False):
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
        tls_written = False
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
                if not through_tls:
                    print(f"TLS_BOUNDARY instructions={count} entry=0x4c000 pc=0xaa6ac "
                          f"opcode=d51bd040 tcb_on_stack=yes executed_msr=no")
                    return
            if through_tls and offset == 0xb9f24:
                assert tls_written and word == bytes.fromhex("010000d4")
                assert frame.FindRegister("x8").GetValueAsUnsigned() == 172
                print(f"SYSCALL_BOUNDARY instructions={count} pc=0xb9f24 "
                      "executed_msr=yes syscall=getpid x8=172 executed_svc=no")
                return
            insn = target.ReadInstructions(target.ResolveLoadAddress(pc), 1).GetInstructionAtIndex(0)
            assert insn.IsValid()
            if offset != 0xaa6ac:
                assert insn.GetMnemonic(target) not in ("svc", "msr", "mrs")
            thread.StepInstruction(False)
            if offset == 0xaa6ac:
                assert thread.GetFrameAtIndex(0).GetPC() == pc + 4
                tls_written = True
            assert thread.GetStopReason() in (lldb.eStopReasonPlanComplete, lldb.eStopReasonTrace)
        raise RuntimeError("limite de instruções atingido")
    finally:
        process.Kill()


def observe_adapted(debugger):
    """Dois breakpoints de hardware no filho. Entre eles a CPU executa o linker."""
    target = debugger.GetSelectedTarget()
    process = target.GetProcess()
    thread = process.GetSelectedThread()
    frame = thread.GetFrameAtIndex(0)
    try:
        assert thread.GetStopReason() == lldb.eStopReasonBreakpoint
        assert "bionic_boundary" in frame.GetFunctionName()
        entry = frame.FindVariable("entry").GetValueAsUnsigned()
        sp = frame.FindVariable("sp").GetValueAsUnsigned()
        cell = frame.FindVariable("cell").GetValueAsUnsigned()
        assert entry and sp and cell and sp % 16 == 0
        base = entry - 0x4c000
        original = Path("target/differential/bionic/linker64").read_bytes()
        assert hashlib.sha256(original).hexdigest() == Path("tests/differential/bionic.lock").read_text().split()[0]
        error = lldb.SBError()

        def read(address, size):
            data = process.ReadMemory(address, size, error)
            assert error.Success() and len(data) == size
            return data

        # Inclui o padding e a IPLT. Cada diferença tem de ser MRS/MSR → B.
        first, end = 0x4c000, 0x15f9e0
        mapped = read(base + first, end - first)
        sites = []
        for i in range(0, len(mapped), 4):
            old = int.from_bytes(original[first+i:first+i+4], "little")
            new = int.from_bytes(mapped[i:i+4], "little")
            if new != old:
                assert old & ~31 in (0xd53bd040, 0xd51bd040) and new >> 26 == 5
                sites.append((first+i, old, new))
        assert len(sites) == 664
        tail = 0x188000  # fim do último PT_LOAD da revisão fixada, arredondado a 16 KiB
        size = 40 * len(sites)
        stubs = read(base + tail, size)
        normalized = bytearray(stubs)
        inventory = bytearray()
        def destination(pc, word):
            assert word >> 26 == 5
            delta = word & 0x03ffffff
            if delta & 0x02000000:
                delta -= 0x04000000
            return pc + 4 * delta
        for j,(pc, old, new) in enumerate(sites):
            slot = 40*j
            assert destination(pc,new) == tail+slot
            back = int.from_bytes(stubs[slot+24:slot+28], "little")
            assert destination(tail+slot+24,back) == pc+4
            address = int.from_bytes(stubs[slot+32:slot+40], "little")
            sym = target.ResolveLoadAddress(address).GetSymbol()
            assert sym.IsValid() and sym.GetName().strip("_") == "aether_tls_slot_bridge"
            normalized[slot+32:slot+40] = bytes(8)
            inventory.extend(struct.pack("<II",pc,old))
        for page in range(0, size, 16384):
            region = lldb.SBMemoryRegionInfo()
            assert process.GetMemoryRegionInfo(base+tail+page,region).Success()
            assert region.IsReadable() and region.IsExecutable() and not region.IsWritable()
            assert region.GetRegionEnd() >= base+tail+page+16384
        sha = lambda data: hashlib.sha256(data).hexdigest()
        assert sha(inventory) == "cb086e7ba6ae6070343fbbe01d56644fef2c5a656539b0e54a53fa8cd2eab2ad"
        for offset in (0xaa6ac, 0xb9f24):
            cmd = lldb.SBCommandReturnObject()
            debugger.GetCommandInterpreter().HandleCommand(
                f"breakpoint set --hardware --address {base + offset:#x}", cmd)
            assert cmd.Succeeded(), cmd.GetError()
            bp = target.GetBreakpointAtIndex(target.GetNumBreakpoints() - 1)
            assert bp.IsHardware() and bp.GetNumLocations() == 1
        assert frame.FindRegister("sp").SetValueFromCString(hex(sp)) and frame.SetPC(entry)
        assert process.Continue().Success()
        assert thread.GetStopReason() == lldb.eStopReasonBreakpoint
        frame = thread.GetFrameAtIndex(0)
        assert frame.GetPC() == base + 0xaa6ac
        expected = frame.FindRegister("x0").GetValueAsUnsigned()
        assert sp - 4*16384 < expected < sp
        assert process.Continue().Success()
        assert thread.GetStopReason() == lldb.eStopReasonBreakpoint
        frame = thread.GetFrameAtIndex(0)
        assert frame.GetPC() == base + 0xb9f24
        assert read(frame.GetPC(),4) == bytes.fromhex("010000d4")
        assert frame.FindRegister("x8").GetValueAsUnsigned() == 172
        assert int.from_bytes(read(cell,8), "little") == expected
        print(f"TLS_HASHES elf={sha(original)} original_rx={sha(original[first:end])} "
              f"adapted_rx={sha(mapped)} inventory={sha(inventory)} "
              f"stubs_aslr={sha(stubs)} stubs_normalized={sha(normalized)}")
        print("ADAPTED_BOUNDARY sites=664 tls_matches_x0=yes pc=0xb9f24 syscall=getpid x8=172 executed_svc=no")
    finally:
        process.Kill()
