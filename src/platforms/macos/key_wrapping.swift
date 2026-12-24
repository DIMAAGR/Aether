// The Secure Enclave holds only the non-exportable P-256 key. AES material
// passes through software. Never describe an imported key as hardware-backed.
import CryptoKit
import Foundation

struct KeyWrapping {
    private typealias Owner = SecureEnclave.P256.KeyAgreement.PrivateKey
    private let owner: Owner
    private static let suite = HPKE.Ciphersuite.P256_SHA256_AES_GCM_256
    private static let info = Data("Aether private key wrapping v1".utf8)
    enum Failure: Error { case invalidInput }

    init() throws { owner = try Owner() }
    init(reopening representation: Data) throws {
        owner = try Owner(dataRepresentation: representation)
    }
    var representation: Data { owner.dataRepresentation }

    // A local sender also authenticates with the environment key. Knowledge
    // of the public key alone must not authorize installing a replacement.
    func seal(_ material: Data, binding: Data) throws -> Data {
        guard material.count == 32, !binding.isEmpty else { throw Failure.invalidInput }
        var sender = try HPKE.Sender(recipientKey: owner.publicKey, ciphersuite: Self.suite,
                                     info: Self.info, authenticatedBy: owner)
        return sender.encapsulatedKey + (try sender.seal(material, authenticating: binding))
    }

    private func recover(_ sealed: Data, binding: Data) throws -> Data {
        // RFC 9180 DHKEM(P-256) uses an uncompressed 65-byte encapsulated key.
        guard sealed.count == 65 + 32 + 16, !binding.isEmpty else { throw Failure.invalidInput }
        var receiver = try HPKE.Recipient(privateKey: owner, ciphersuite: Self.suite, info: Self.info,
                                          encapsulatedKey: sealed.prefix(65),
                                          authenticatedBy: owner.publicKey)
        return try receiver.open(sealed.dropFirst(65), authenticating: binding)
    }

    func verify(_ sealed: Data, binding: Data) throws -> Bool {
        var material = try recover(sealed, binding: binding)
        defer { material.resetBytes(in: 0..<material.count) }
        return material.count == 32
    }

    func encrypt(_ plain: Data, with sealed: Data, binding: Data) throws -> Data {
        var material = try recover(sealed, binding: binding)
        defer { material.resetBytes(in: 0..<material.count) }
        let box = try AES.GCM.seal(plain, using: SymmetricKey(data: material))
        guard let combined = box.combined else { throw Failure.invalidInput }
        return combined
    }

    func decrypt(_ combined: Data, with sealed: Data, binding: Data) throws -> Data {
        var material = try recover(sealed, binding: binding)
        defer { material.resetBytes(in: 0..<material.count) }
        let box = try AES.GCM.SealedBox(combined: combined)
        return try AES.GCM.open(box, using: SymmetricKey(data: material))
    }
}

// C ABI used only by the private custodian. All buffers are borrowed for the
// duration of the call. No pointer escapes, including on CryptoKit errors.
@_cdecl("aether_owner_create")
public func createOwner(_ out: UnsafeMutablePointer<UInt8>, _ capacity: Int) -> Int {
    do {
        let data = try KeyWrapping().representation
        guard !data.isEmpty, data.count <= capacity else { return 0 }
        data.copyBytes(to: out, count: data.count)
        return data.count
    } catch { return 0 }
}

@_cdecl("aether_owner_seal")
public func sealKey(_ owner: UnsafePointer<UInt8>, _ size: Int,
                    _ binding: UnsafePointer<UInt8>, _ count: Int,
                    _ raw: UnsafePointer<UInt8>, _ out: UnsafeMutablePointer<UInt8>) -> Int {
    do {
        let key = try KeyWrapping(reopening: Data(bytes: owner, count: size))
        // CryptoKit reads the borrowed immutable parcel synchronously.
        let input = Data(bytesNoCopy: UnsafeMutableRawPointer(mutating: raw), count: 32,
                         deallocator: .none)
        let wrapped = try key.seal(input, binding: Data(bytes: binding, count: count))
        guard wrapped.count == 113 else { return 0 }
        wrapped.copyBytes(to: out, count: wrapped.count)
        return wrapped.count
    } catch { return 0 }
}

@_cdecl("aether_owner_verify")
public func verifyKey(_ owner: UnsafePointer<UInt8>, _ size: Int,
                      _ binding: UnsafePointer<UInt8>, _ count: Int,
                      _ sealed: UnsafePointer<UInt8>) -> Int {
    do {
        let key = try KeyWrapping(reopening: Data(bytes: owner, count: size))
        return try key.verify(Data(bytes: sealed, count: 113),
                              binding: Data(bytes: binding, count: count)) ? 1 : 0
    } catch { return 0 }
}

// Authenticated, single-part GCM sealing. Overhead is 28 bytes (12 nonce + 16 tag).
@_cdecl("aether_owner_seal_message")
public func sealMessage(_ owner: UnsafePointer<UInt8>, _ size: Int,
                        _ binding: UnsafePointer<UInt8>, _ count: Int,
                        _ sealed: UnsafePointer<UInt8>, _ plain: UnsafePointer<UInt8>,
                        _ length: Int, _ out: UnsafeMutablePointer<UInt8>, _ capacity: Int) -> Int {
    guard length > 0, length + 28 == capacity else { return 0 }
    do {
        let key = try KeyWrapping(reopening: Data(bytes: owner, count: size))
        let combined = try key.encrypt(Data(bytes: plain, count: length),
                                       with: Data(bytes: sealed, count: 113),
                                       binding: Data(bytes: binding, count: count))
        guard combined.count == capacity else { return 0 }
        combined.copyBytes(to: out, count: capacity)
        return capacity
    } catch { return 0 }
}

// Authenticated, single-part GCM only. No output on a failed tag.
@_cdecl("aether_owner_open_message")
public func openMessage(_ owner: UnsafePointer<UInt8>, _ size: Int,
                        _ binding: UnsafePointer<UInt8>, _ count: Int,
                        _ sealed: UnsafePointer<UInt8>, _ combined: UnsafePointer<UInt8>,
                        _ length: Int, _ out: UnsafeMutablePointer<UInt8>, _ capacity: Int) -> Int {
    guard length > 28, length - 28 == capacity else { return 0 }
    do {
        let key = try KeyWrapping(reopening: Data(bytes: owner, count: size))
        var clear = try key.decrypt(Data(bytes: combined, count: length),
                                    with: Data(bytes: sealed, count: 113),
                                    binding: Data(bytes: binding, count: count))
        defer { clear.resetBytes(in: 0..<clear.count) }
        guard clear.count == capacity else { return 0 }
        clear.copyBytes(to: out, count: capacity)
        return capacity
    } catch { return 0 }
}
