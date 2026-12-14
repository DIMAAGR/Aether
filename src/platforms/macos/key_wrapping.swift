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

    func decrypt(_ combined: Data, with sealed: Data, binding: Data) throws -> Data {
        // RFC 9180 DHKEM(P-256) uses an uncompressed 65-byte encapsulated key.
        guard sealed.count == 65 + 32 + 16, !binding.isEmpty else { throw Failure.invalidInput }
        var receiver = try HPKE.Recipient(privateKey: owner, ciphersuite: Self.suite, info: Self.info,
                                          encapsulatedKey: sealed.prefix(65),
                                          authenticatedBy: owner.publicKey)
        var material = try receiver.open(sealed.dropFirst(65), authenticating: binding)
        defer { material.resetBytes(in: 0..<material.count) }
        let box = try AES.GCM.SealedBox(combined: combined)
        return try AES.GCM.open(box, using: SymmetricKey(data: material))
    }
}
