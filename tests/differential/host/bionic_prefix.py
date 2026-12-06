"""Observa somente o prefixo do linker fixado em bionic.lock, no filho do driver."""
import hashlib
import os
import re
import struct
import subprocess
from pathlib import Path

import lldb


def published_jit(pid, address):
    """AET-093: confere pelo vmmap, fora do processo, que a região `rwx` é a
    publicação MAP_JIT do Aether, com a marca 247 (App-Specific Tag 8)."""
    listing = subprocess.run(["vmmap", "-noCoalesce", str(pid)], capture_output=True,
                             text=True, check=True).stdout
    for line in listing.splitlines():
        span = re.search(r"\b([0-9a-f]+)-([0-9a-f]+)\b", line)
        if span and int(span[1], 16) <= address < int(span[2], 16):
            return line.startswith("App-Specific Tag 8 ") and " rwx/rwx " in line
    return False


def check_code_region(process, area, address):
    """A cópia RW → RX publica `r-x`. Com o build `jit-publication`, o kernel
    relata `rwx` e o W^X é por thread; o observador exige então a marca."""
    assert area.IsReadable() and area.IsExecutable()
    if os.environ.get("AETHER_OBSERVED_PUBLICATION") == "jit":
        assert area.IsWritable() and published_jit(process.GetProcessID(), address)
    else:
        assert not area.IsWritable()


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


def observe_adapted(debugger, count=False):
    """Dois breakpoints de hardware no filho. Entre eles a CPU executa o linker.
    Com `count`, cada sítio adaptado recebe um breakpoint de contagem."""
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
        area = lldb.SBMemoryRegionInfo()
        assert process.GetMemoryRegionInfo(base + tail, area).Success()
        check_code_region(process, area, base + tail)
        stubs = read(base + tail, area.GetRegionEnd() - base - tail)
        word = lambda at: int.from_bytes(stubs[at-tail:at-tail+4], "little")
        def destination(pc, word):
            assert word >> 26 == 5
            delta = word & 0x03ffffff
            if delta & 0x02000000:
                delta -= 0x04000000
            return pc + 4 * delta
        # Pool da estratégia de produção (ADR 011): descritor e thunk TLV.
        pool = 16
        names = [target.ResolveLoadAddress(int.from_bytes(stubs[i:i+8], "little")).GetSymbol().GetName()
                 for i in (0, 8)]
        assert names[0].strip("_") == "aether_guest_tp" and "tlv_get_addr" in names[1], names
        starts = [destination(pc, new) for pc, _, new in sites]
        assert starts[0] == tail + pool and starts == sorted(starts)
        inventory = bytearray()
        for j, (pc, old, new) in enumerate(sites):
            limit = starts[j+1] if j+1 < len(starts) else area.GetRegionEnd() - base
            at = starts[j]
            while word(at) >> 26 != 5 or destination(at, word(at)) != pc + 4:
                at += 4
                assert at < limit, f"stub de {pc:#x} sem retorno"
            assert j+1 == len(starts) or at + 4 == starts[j+1]
            inventory.extend(struct.pack("<II", pc, old))
        size = at + 4 - tail
        stubs = stubs[:size]
        assert all(int.from_bytes(stubs[i:i+4], "little") & ~31 != 0xd53bd060
                   for i in range(pool, size, 4)), "stub de produção lê TPIDRRO_EL0"
        normalized = bytes(pool) + stubs[pool:]
        sha = lambda data: hashlib.sha256(data).hexdigest()
        assert sha(inventory) == "cb086e7ba6ae6070343fbbe01d56644fef2c5a656539b0e54a53fa8cd2eab2ad"
        for offset in (0xaa6ac, 0xb9f24):
            cmd = lldb.SBCommandReturnObject()
            debugger.GetCommandInterpreter().HandleCommand(
                f"breakpoint set --hardware --address {base + offset:#x}", cmd)
            assert cmd.Succeeded(), cmd.GetError()
            bp = target.GetBreakpointAtIndex(target.GetNumBreakpoints() - 1)
            assert bp.IsHardware() and bp.GetNumLocations() == 1
        counters = []
        if count:
            for pc, old, _ in sites:
                bp = target.BreakpointCreateByAddress(base + pc)
                assert bp.IsValid() and bp.GetNumLocations() == 1
                bp.SetAutoContinue(True)
                counters.append((pc, old, bp))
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
        if count:
            hits = [(pc, old, bp.GetHitCount()) for pc, old, bp in counters]
            mrs = sum(h for _, old, h in hits if old & ~31 == 0xd53bd040)
            msr = sum(h for _, old, h in hits if old & ~31 == 0xd51bd040)
            hot = sorted((h, pc) for pc, _, h in hits if h)[::-1][:5]
            print(f"TLS_EXECUCOES mrs={mrs} msr={msr} sitios_executados={sum(1 for *_, h in hits if h)} "
                  f"mais_executados={','.join(f'{pc:#x}:{h}' for h, pc in hot)}")
        print("ADAPTED_BOUNDARY sites=664 tls_matches_x0=yes pc=0xb9f24 syscall=getpid x8=172 executed_svc=no")
    finally:
        process.Kill()


def observe_complete(debugger, strategy):
    """Conta as instruções da imagem original até o wait do worker."""
    target = debugger.GetSelectedTarget()
    process = target.GetProcess()
    thread = process.GetSelectedThread()
    assert thread.GetStopReason() == lldb.eStopReasonBreakpoint
    frame = thread.GetFrameAtIndex(0)
    assert "bionic_worker_boundary" in frame.GetFunctionName()
    entry = frame.FindVariable("entry").GetValueAsUnsigned()
    assert entry
    base = entry - 0x4c000
    original = Path("target/differential/bionic/linker64").read_bytes()
    assert hashlib.sha256(original).hexdigest() == Path("tests/differential/bionic.lock").read_text().split()[0]
    counters = []
    inventory = bytearray()
    expected = {0xd53bd040: "mrs", 0xd51bd040: "msr"}
    for pc in range(0x4c000, 0x15f908, 4):
        old = struct.unpack_from("<I", original, pc)[0]
        kind = expected.get(old & ~31)
        if kind:
            inventory.extend(struct.pack("<II", pc, old))
            bp = target.BreakpointCreateByAddress(base + pc)
            assert bp.IsValid() and bp.GetNumLocations() == 1
            bp.SetAutoContinue(True)
            counters.append((pc, kind, bp))
    assert len(counters) == 664
    assert hashlib.sha256(inventory).hexdigest() == "cb086e7ba6ae6070343fbbe01d56644fef2c5a656539b0e54a53fa8cd2eab2ad"
    assert process.Continue().Success()
    assert process.GetState() == lldb.eStateExited and process.GetExitStatus() == 40
    for pc, kind, bp in counters:
        print(f"TLS_SITIO {strategy} {pc:#x} {kind} {bp.GetHitCount()}")
    for kind in expected.values():
        print(f"TLS_TOTAL {strategy} {kind} {sum(bp.GetHitCount() for _, k, bp in counters if k == kind)}")
