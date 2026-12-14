// Two invocations, one private scratch directory. Only device-bound representations
// and ciphertext cross the process boundary. No material in arguments or logs.
import CryptoKit
import Foundation

@main
struct Probe {
    enum Failure: Error { case probe }
    static func reject(_ operation: () throws -> Void) throws {
        do { try operation() } catch { return }
        throw Failure.probe
    }
    static func main() throws {
        let folder = URL(fileURLWithPath: CommandLine.arguments[2], isDirectory: true)
        func file(_ name: String) -> URL { folder.appendingPathComponent(name) }
        let binding = Data("Aether test environment A / UID 1000 / decrypt-only / v1".utf8)
        let message = Data("Aether test payload".utf8)
        if CommandLine.arguments[1] == "create" {
            let owner = try KeyWrapping()
            let key = SymmetricKey(size: .bits256)
            let wrapped = try key.withUnsafeBytes { try owner.seal(Data($0), binding: binding) }
            let ciphertext = try AES.GCM.seal(message, using: key)
            guard let combined = ciphertext.combined else { throw Failure.probe }
            try owner.representation.write(to: file("owner"), options: .withoutOverwriting)
            try wrapped.write(to: file("wrapped"), options: .withoutOverwriting)
            try combined.write(to: file("ciphertext"), options: .withoutOverwriting)
            print("provisioned device-bound owner and protected AES key")
            return
        }
        let owner = try KeyWrapping(reopening: Data(contentsOf: file("owner")))
        let wrapped = try Data(contentsOf: file("wrapped"))
        let ciphertext = try Data(contentsOf: file("ciphertext"))
        guard try owner.decrypt(ciphertext, with: wrapped, binding: binding) == message else {
            throw Failure.probe
        }
        let other = try KeyWrapping()
        try reject { _ = try other.decrypt(ciphertext, with: wrapped, binding: binding) }
        try reject { _ = try owner.decrypt(ciphertext, with: wrapped, binding: binding + Data([0])) }
        try reject { _ = try owner.decrypt(ciphertext, with: wrapped.dropLast(), binding: binding) }
        var changed = wrapped
        changed[70] ^= 1
        try reject { _ = try owner.decrypt(ciphertext, with: changed, binding: binding) }
        var invalid = ciphertext
        invalid[0] ^= 1
        try reject { _ = try owner.decrypt(invalid, with: wrapped, binding: binding) }
        guard try owner.decrypt(ciphertext, with: wrapped, binding: binding) == message else {
            throw Failure.probe
        }
        print("reopened and decrypted twice, denied wrong owner, binding, length and both mutations")
    }
}
