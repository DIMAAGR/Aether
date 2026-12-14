// Android 15 r1 keystore2/src/super_key.rs::initialize_user, v2 path.
// Persist a single authenticated generation for the three keys. Never expose
// plaintext or the password through the result, a filename or diagnostics.
import CryptoKit
import Foundation

private final class UserKeys {
    let afterFirstUnlock: SymmetricKey
    let unlocked: SymmetricKey
    let agreement: P521.KeyAgreement.PrivateKey

    init() {
        afterFirstUnlock = SymmetricKey(size: .bits256)
        unlocked = SymmetricKey(size: .bits256)
        agreement = P521.KeyAgreement.PrivateKey(compactRepresentable: false)
    }

    init(reopening raw: Data) throws {
        guard raw.count == 130 else { throw KeyWrapping.Failure.invalidInput }
        afterFirstUnlock = SymmetricKey(data: raw.prefix(32))
        unlocked = SymmetricKey(data: raw.dropFirst(32).prefix(32))
        agreement = try P521.KeyAgreement.PrivateKey(rawRepresentation: raw.suffix(66))
    }

    private static func derive(_ password: SymmetricKey, _ salt: Data) -> SymmetricKey {
        HKDF<SHA256>.deriveKey(inputKeyMaterial: password, salt: salt, info: Data(),
                               outputByteCount: 32)
    }

    func seal(_ password: SymmetricKey, _ binding: Data) throws -> Data {
        var raw = Data(capacity: 130)
        defer { raw.resetBytes(in: 0..<raw.count) }
        afterFirstUnlock.withUnsafeBytes { raw.append(contentsOf: $0) }
        unlocked.withUnsafeBytes { raw.append(contentsOf: $0) }
        var scalar = agreement.rawRepresentation
        defer { scalar.resetBytes(in: 0..<scalar.count) }
        raw.append(scalar)
        let salt = SymmetricKey(size: .bits128).withUnsafeBytes { Data($0) }
        let box = try AES.GCM.seal(raw, using: Self.derive(password, salt), authenticating: binding)
        guard let combined = box.combined else { throw KeyWrapping.Failure.invalidInput }
        return salt + combined
    }

    static func open(_ record: Data, _ password: SymmetricKey, _ binding: Data) throws -> UserKeys {
        let box = try AES.GCM.SealedBox(combined: record.dropFirst(16))
        var raw = try AES.GCM.open(box, using: derive(password, record.prefix(16)),
                                   authenticating: binding)
        defer { raw.resetBytes(in: 0..<raw.count) }
        return try UserKeys(reopening: raw)
    }
}

// password and binding are borrowed only for this call. The 174-byte record
// is either an input (reopen) or an exclusive output (create).
@_cdecl("aether_user_keys")
public func userKeys(_ raw: UnsafePointer<UInt8>, _ length: Int,
                     _ aad: UnsafePointer<UInt8>, _ size: Int,
                     _ record: UnsafeMutablePointer<UInt8>, _ create: Int) -> UnsafeMutableRawPointer? {
    do {
        let password = SymmetricKey(data: UnsafeRawBufferPointer(start: raw, count: length))
        let binding = Data(bytes: aad, count: size)
        let keys: UserKeys
        if create == 1 {
            keys = UserKeys()
            let sealed = try keys.seal(password, binding)
            guard sealed.count == 174 else { return nil }
            let check = try UserKeys.open(sealed, password, binding)
            guard check.afterFirstUnlock == keys.afterFirstUnlock, check.unlocked == keys.unlocked,
                  check.agreement.publicKey.rawRepresentation == keys.agreement.publicKey.rawRepresentation
            else { return nil }
            sealed.copyBytes(to: record, count: 174)
        } else {
            keys = try UserKeys.open(Data(bytes: record, count: 174), password, binding)
        }
        return Unmanaged.passRetained(keys).toOpaque()
    } catch { return nil }
}

@_cdecl("aether_release_user_keys")
public func releaseUserKeys(_ pointer: UnsafeMutableRawPointer) {
    Unmanaged<UserKeys>.fromOpaque(pointer).release()
}
