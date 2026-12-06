"""Observa os dois SweepWalk da APEX r1 com breakpoints de hardware."""

import hashlib
import json
from pathlib import Path

import lldb


ART = Path("target/differential/art/high-heap-apex/files/apex/com.android.art/lib64")
# Arquivos e segmentos RX auditados. Nesta build p_vaddr é igual a p_offset.
IMAGES = {
    (0x200000, 0x79C000): ("libart.so", "ed263281cf9b0aad51e6d974aa15bfc2cbb9fce08e9e87d2def02a5e21b55a69"),
    (0x24000, 0x2C000): ("libartbase.so", "4bc3be40f731bc9c966190da8fc55b5e1db3815028716e29b898d5a11e6f5e16"),
}
SITES = {0x5FF114: 8, 0x5FE764: 4096}
HEAP_BASE = 0x549D0


def snapshot(process, frame, alignment, images):
    def read(at, size):
        error = lldb.SBError()
        data = process.ReadMemory(at, size, error)
        assert error.Success() and len(data) == size, (hex(at), error)
        return data

    def word(at):
        return int.from_bytes(read(at, 8), "little")

    def region(at):
        info = lldb.SBMemoryRegionInfo()
        assert process.GetMemoryRegionInfo(at, info).Success()
        return [info.GetRegionBase(), info.GetRegionEnd(),
                info.IsReadable(), info.IsWritable(), info.IsExecutable()]

    def name(at):
        # libc++ desta APEX, string curta inline ou longa com ponteiro em +16.
        data = read(at, 24)
        if data[0] & 1:
            error = lldb.SBError()
            result = process.ReadCStringFromMemory(word(at + 16), 256, error)
            assert error.Success(), error
            return result
        return data[1:1 + (data[0] >> 1)].decode()

    def bitmap(at):
        data, size, begin, limit = (word(at + i) for i in range(0x48, 0x68, 8))
        return dict(data=data, size=size, begin=begin, limit=limit, name=name(at + 0x68),
                    mapping=region(data))

    live, mark, begin, end, callback, ctx = (
        frame.FindRegister(f"x{i}").GetValueAsUnsigned() for i in range(6))
    space = word(ctx + 8)
    base = word(images["libartbase.so"] + HEAP_BASE)
    art_bias = images["libart.so"]
    live = bitmap(live)
    mark = bitmap(mark)
    assert live["begin"] == mark["begin"] and live["size"] == mark["size"]
    assert base >= 1 << 32 and base % (1 << 32) == 0 and base < begin < end < base + (1 << 32)
    return dict(elf_pc=frame.GetPC() - art_bias, alignment=alignment,
                caller=frame.FindRegister("lr").GetValueAsUnsigned() - art_bias,
                callback=callback - art_bias, space=name(space + 8),
                arena=base, begin=begin, end=end,
                begin_ref=begin & 0xFFFFFFFF, end_ref=(end - 1) & 0xFFFFFFFF,
                begin_mapping=region(begin), end_mapping=region(end - 1),
                live=live, mark=mark, words=live["size"] // 8,
                observed_index=(end - live["begin"] - 1) // (alignment * 64),
                arena_index=(end - base - 1) // (alignment * 64))


def observe(debugger):
    for name, digest in IMAGES.values():
        assert hashlib.sha256((ART / name).read_bytes()).hexdigest() == digest
    debugger.SetAsync(False)
    target = debugger.GetSelectedTarget()
    host = target.BreakpointCreateByLocation("library.rs", 118)
    assert host.GetNumLocations() == 1
    process = target.LaunchSimple(["linux-launch", "dex-high-heap", "references"], None,
                                  str(Path.cwd()))
    assert process.IsValid()
    images = {}
    stops = {}
    alignments = set()
    try:
        while process.GetState() == lldb.eStateStopped:
            thread = next(t for t in process if t.GetStopReason() == lldb.eStopReasonBreakpoint)
            frame = thread.GetFrameAtIndex(0)
            if frame.GetPC() in stops:
                data = snapshot(process, frame, stops[frame.GetPC()], images)
                alignments.add(data["alignment"])
                if data["alignment"] == 4096:
                    assert data["live"]["begin"] == 0 and data["words"] == 16384
                    assert data["observed_index"] >= data["words"] > data["arena_index"]
                print("SWEEP", json.dumps(data), flush=True)
            else:
                offset, length, address = (
                    frame.FindVariable(key).GetValueAsUnsigned()
                    for key in ("offset", "len", "address"))
                if (offset, length) in IMAGES:
                    images[IMAGES[(offset, length)][0]] = address - offset
                if len(images) == len(IMAGES):
                    for relative, alignment in SITES.items():
                        address = images["libart.so"] + relative
                        stops[address] = alignment
                        result = lldb.SBCommandReturnObject()
                        debugger.GetCommandInterpreter().HandleCommand(
                            f"breakpoint set --hardware --address {address:#x}", result)
                        assert result.Succeeded(), result.GetError()
                    host.SetEnabled(False)
            error = process.Continue()
            assert error.Success(), error
        assert alignments == {8, 4096} and process.GetExitStatus() == 3
    finally:
        if process.GetState() == lldb.eStateStopped:
            process.Kill()
