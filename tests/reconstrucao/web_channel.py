"""The window's writer and the end of its descriptor. No page, view or WebKit."""
from pathlib import Path
import subprocess
import tempfile
import unittest

from .selecao import ROOT


SWIFT = ROOT / "src/platforms/macos/web_pages.swift"

HARNESS = r"""
import Darwin
import Dispatch
import Foundation

typealias Body = [String: Any]
let pieceLimit = 60_000
final class Stub { func end() {}; func removeFromSuperview() {} }
final class Pages {
    private let fd: Int32
    private var source: DispatchSourceRead?
    let writer = DispatchQueue(label: "aether.web.writer")
    var pages: [Int: Stub] = [:]
    var held: [Int]? = []
    let root = Stub()
    static func json(_ body: Body) -> String? { body["text"] as? String }
    init(_ fd: Int32) {
        self.fd = fd
        let source = DispatchSource.makeReadSource(fileDescriptor: fd, queue: .main)
        source.setEventHandler {}
        self.source = source
        source.resume()
    }
METHODS
}
func check(_ good: Bool, _ what: String) {
    if !good { FileHandle.standardError.write(Data((what + "\n").utf8)); exit(1) }
}
func pair() -> [Int32] {
    var ends: [Int32] = [0, 0]
    check(socketpair(AF_UNIX, SOCK_STREAM, 0, &ends) == 0, "socketpair")
    var limit = timeval(tv_sec: 2, tv_usec: 0)
    setsockopt(ends[1], SOL_SOCKET, SO_RCVTIMEO, &limit, socklen_t(MemoryLayout<timeval>.size))
    return ends
}
func turn(_ seconds: Double) { RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds)) }
func closed(_ fd: Int32) -> Bool { fcntl(fd, F_GETFD) < 0 && errno == EBADF }
/// Bytes until the end, or nil if the end does not come.
func drain(_ fd: Int32) -> Int? {
    var all = 0, buffer = [UInt8](repeating: 0, count: 65536)
    while true {
        let size = read(fd, &buffer, buffer.count)
        if size < 0 { return nil }
        if size == 0 { return all }
        all += size
    }
}
signal(SIGPIPE, SIG_IGN)
"""


def methods():
    text = SWIFT.read_text()
    send = text[text.index("    func send(_ kind: Int, _ page: Int"):text.index("    func stop(_ reason: String) {")]
    stop = text[text.index("    func stop(_ reason: String) {"):text.index("/// Takes the channel. Called once")]
    return send + stop[:stop.rindex("}")]


def pilot(body):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "main.swift"
        path.write_text(HARNESS.replace("METHODS", methods()) + body)
        subprocess.run(["swiftc", "-Onone", "-module-cache-path", tmp, str(path), "-o", tmp + "/pilot"],
                       check=True, cwd=tmp)
        subprocess.run([tmp + "/pilot"], check=True, cwd=tmp, timeout=20)


class WebChannel(unittest.TestCase):
    def test_recycled(self):
        pilot(r"""
let ends = pair()
let pages = Pages(ends[0])
// The writer is behind when the window closes.
pages.writer.suspend()
pages.send(1, 1, 1, ["text": "private"])
pages.stop("closed")
turn(0.2)
// Whoever opens a descriptor next must not receive what was queued.
let next = pair()
let mine = next.contains(ends[0])
pages.writer.resume()
pages.writer.sync {}
turn(0.2)
for end in next {
    var byte = UInt8(0)
    check(recv(end, &byte, 1, MSG_DONTWAIT) < 0, "a queued message reached a new descriptor")
}
check(!mine, "the number was free while a write was queued")
pages.writer.sync {}
check(closed(ends[0]), "the descriptor was kept")
check(drain(ends[1]) == 0, "the session still waits for the end")
pages.send(1, 1, 1, ["text": "late"])
pages.stop("again")
turn(0.1)
check(next.allSatisfy { !closed($0) }, "a second stop closed another descriptor")
""")

    def test_blocked(self):
        pilot(r"""
for half in [false, true] {
    let ends = pair()
    let pages = Pages(ends[0])
    pages.send(1, 1, 1, ["text": String(repeating: "x", count: 4 << 20)])
    pages.send(1, 1, 1, ["text": "after"])
    turn(0.1)
    if half { shutdown(ends[1], SHUT_WR) }
    pages.stop("closed")
    let done = DispatchSemaphore(value: 0)
    pages.writer.async { done.signal() }
    check(done.wait(timeout: .now() + 2) == .success, "the writer is still asleep")
    turn(0.2)
    pages.writer.sync {}
    check(closed(ends[0]), "the descriptor was kept")
    check((drain(ends[1]) ?? .max) < 4 << 20, "the session still waits for the end")
    Darwin.close(ends[1])
}
""")
