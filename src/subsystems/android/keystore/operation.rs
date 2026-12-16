//! Android 15 KeyMint parameters for the one-shot, uncredentialed
//! LockSettings profile. No key bytes or authentication data in diagnostics.
use super::{Call, INVALID_ARGUMENT, PERMISSION_DENIED, Parcel, Reader, Store, import, malformed};

pub(super) const TOKEN: &str = "android.system.keystore2.IKeystoreOperation";
const INVALID_HANDLE: i32 = -28;
const VERIFY_FAILED: i32 = -30;
const NONCE: i32 = 0x9000_03e9u32 as i32;
const REQUIRED: [(i32, i32, i32); 5] = [
    (0x1000_0002, 1, 32),   // AES
    (0x2000_0001, 7, 1),    // DECRYPT
    (0x2000_0004, 2, 32),   // GCM
    (0x2000_0006, 3, 1),    // NONE
    (0x3000_03eb, 11, 128), // MAC_LENGTH
];

pub(super) struct Operation {
    pub node: u64,
    pid: u32,
    id: i64,
    alias: String,
    ciphertext: Vec<u8>,
}

fn decode(input: &mut Reader<'_>) -> std::io::Result<(i64, [u8; 12])> {
    use std::io::ErrorKind::InvalidData;
    input.interface(import::LEVEL)?;
    let id = input.parcelable(|d| {
        if d.i32()? != 4 {
            return Err(InvalidData.into());
        } // KEY_ID
        let id = d.i64()?;
        if matches!(id, 0 | -1) || d.i32()? != -1 || d.i32()? != -1 || !d.is_empty() {
            return Err(InvalidData.into());
        }
        Ok(id)
    })?;
    if input.i32()? != 6 {
        return Err(InvalidData.into());
    }
    let mut seen = [false; 5];
    let mut nonce = None;
    for _ in 0..6 {
        input.parcelable(|p| {
            let tag = p.i32()?;
            if p.i32()? != 1 {
                return Err(InvalidData.into());
            }
            let kind = p.i32()?;
            if tag == NONCE {
                if kind != 14 || nonce.is_some() || p.i32()? != 12 {
                    return Err(InvalidData.into());
                }
                nonce = Some(p.take(12)?.try_into().unwrap());
            } else {
                let value = p.i32()?;
                let index = REQUIRED
                    .iter()
                    .position(|v| *v == (tag, kind, value))
                    .ok_or(InvalidData)?;
                if seen[index] {
                    return Err(InvalidData.into());
                }
                seen[index] = true;
            }
            if !p.is_empty() {
                return Err(InvalidData.into());
            }
            Ok(())
        })?;
    }
    if input.i32()? != 0 || !input.is_empty() {
        return Err(InvalidData.into());
    } // no forced operation
    Ok((id, nonce.ok_or(InvalidData)?))
}

impl Store {
    pub(super) fn begin(&mut self, pid: u32, input: &mut Reader<'_>) -> Result<u64, i32> {
        let (id, nonce) = decode(input).map_err(malformed)?;
        let (client, issued, alias) = self.issued.as_ref().ok_or(PERMISSION_DENIED)?;
        if (*client, *issued) != (pid, id) || self.read(alias).map_err(super::error)?.0 != id {
            return Err(PERMISSION_DENIED);
        }
        if self.operation.is_some() {
            return Err(-31);
        }
        let node = self.next_operation;
        self.next_operation = node.checked_add(1).ok_or(-31)?;
        self.operation = Some(Operation {
            node,
            pid,
            id,
            alias: alias.clone(),
            ciphertext: nonce.to_vec(),
        });
        Ok(node)
    }

    pub(super) fn complete(
        &mut self,
        call: &Call<'_>,
        mut input: Reader<'_>,
    ) -> Result<Parcel, i32> {
        input.interface(TOKEN).map_err(malformed)?;
        let op = self.operation.as_ref().ok_or(INVALID_HANDLE)?;
        if op.node != call.node || op.pid != call.pid {
            return Err(INVALID_HANDLE);
        }
        // Abort, finish and rejected requests consume the
        // capability. No reuse after failure or tag mismatch.
        let mut op = self.operation.take().unwrap();
        if call.code == 4 && input.is_empty() {
            return Ok(Parcel::new(vec![0; 4], vec![]));
        }
        if !matches!(call.code, 2 | 3) {
            return Err(-100);
        }
        let size = match input.i32().map_err(malformed)? {
            -1 if call.code == 3 => 0,
            n => usize::try_from(n).map_err(|_| INVALID_ARGUMENT)?,
        };
        // Bound the aggregate for this fixture. Keep only ciphertext until
        // CryptoKit verifies the final GCM tag, even across multiple updates.
        if size > 1024 - (op.ciphertext.len() - 12) {
            return Err(21); // TOO_MUCH_DATA
        }
        op.ciphertext
            .extend_from_slice(input.take(size).map_err(malformed)?);
        if call.code == 2 {
            if !input.is_empty() {
                return Err(INVALID_ARGUMENT);
            }
            self.operation = Some(op);
            return Ok(Parcel::new(vec![0; 8], vec![]));
        }
        if input.i32().map_err(malformed)? != -1 || !input.is_empty() || op.ciphertext.len() <= 28 {
            return Err(INVALID_ARGUMENT);
        }
        let length = (op.ciphertext.len() - 28) as i32;
        let mut reply = Parcel::new(vec![0; 8 + (length as usize).next_multiple_of(4)], vec![]);
        reply.clear = true;
        reply.bytes[4..8].copy_from_slice(&length.to_le_bytes());
        self.open_message(
            &op.alias,
            op.id,
            &op.ciphertext,
            &mut reply.bytes[8..8 + length as usize],
        )
        .map_err(|_| VERIFY_FAILED)?;
        Ok(reply)
    }
}

#[cfg(test)]
pub(super) fn exercise(store: &mut Store, alias: &str, id: i64, change_owner: impl FnOnce()) {
    use super::{BACKEND, NODE, SERVICE, Service, Writer};
    let mut lookup = Writer::default();
    lookup.interface(SERVICE).parcelable(|d| {
        d.i32(2).i64(103).string(alias).i32(-1);
    });
    let mut call = Call {
        node: NODE,
        pid: 42,
        uid: 1000,
        security_context: b"u:r:system_server:s0\0",
        code: 2,
        parcel: &lookup.bytes,
        objects: &[],
    };
    store.dispatch(&call).unwrap();
    let request = |id, forced, purpose| {
        let mut w = Writer::default();
        w.interface(import::LEVEL).parcelable(|d| {
            d.i32(4).i64(id).i32(-1).i32(-1);
        });
        w.i32(6);
        for (tag, kind, value) in REQUIRED {
            w.parcelable(|p| {
                p.i32(tag)
                    .i32(1)
                    .i32(kind)
                    .i32(if kind == 7 { purpose } else { value });
            });
        }
        w.parcelable(|p| {
            p.i32(NONCE).i32(1).i32(14).i32(12).i64(0).i32(0);
        });
        w.i32(forced);
        w.bytes
    };
    call.node = BACKEND;
    call.code = 1;
    let valid = request(id, 0, 1);
    for end in 0..valid.len() {
        assert!(decode(&mut Reader::new(&valid[..end])).is_err());
    }
    for invalid in [request(id, 1, 1), request(id, 0, 0), request(id ^ 1, 0, 1)] {
        let mut negative = Call {
            node: BACKEND,
            pid: 42,
            uid: 1000,
            security_context: call.security_context,
            code: 1,
            parcel: &invalid,
            objects: &[],
        };
        assert!(store.dispatch(&negative).is_err());
        negative.pid = 99;
        negative.parcel = &valid;
        assert!(store.dispatch(&negative).is_err());
    }
    call.parcel = &valid;
    let mut finish = Writer::default();
    finish.interface(TOKEN).i32(32);
    // Public AES-256-GCM vector: zero key, IV and one all-zero block.
    finish.bytes.extend([
        0xce, 0xa7, 0x40, 0x3d, 0x4d, 0x60, 0x6b, 0x6e, 0x07, 0x4e, 0xc5, 0xd3, 0xba, 0xf3, 0x9d,
        0x18, 0xd0, 0xd1, 0xc8, 0xa7, 0x99, 0x99, 0x6b, 0xf0, 0x26, 0x5b, 0x98, 0xb5, 0xd4, 0x8a,
        0xb9, 0x19,
    ]);
    finish.i32(-1);
    let mut change_owner = Some(change_owner);
    for attempt in 0..6 {
        store.dispatch(&call).unwrap();
        let node = store.operation.as_ref().unwrap().node;
        assert_eq!(store.dispatch(&call).err(), Some(-31));
        let mut data = finish.bytes.clone();
        if attempt == 1 {
            let n = data.len();
            data[n - 5] ^= 1;
        }
        let mut end = Call {
            node,
            pid: 99,
            uid: 1000,
            security_context: call.security_context,
            code: 3,
            parcel: &data,
            objects: &[],
        };
        assert!(store.dispatch(&end).is_err());
        end.pid = 42;
        let mut last = Writer::default();
        if attempt >= 3 {
            end.code = 2;
            end.parcel = &data[..data.len() - 4];
            assert_eq!(store.dispatch(&end).unwrap().bytes, [0; 8]);
            last.interface(TOKEN).i32(-1).i32(-1);
            if attempt == 4 {
                last.bytes.truncate(last.bytes.len() - 8);
                last.i32(1024);
                end.parcel = &last.bytes;
                assert_eq!(store.dispatch(&end).err(), Some(21));
                assert!(store.dispatch(&end).is_err());
                continue;
            }
            end.parcel = &last.bytes;
            end.code = 3;
        }
        match attempt {
            5 => {
                change_owner.take().unwrap()();
                assert_eq!(store.dispatch(&end).err(), Some(PERMISSION_DENIED));
                assert!(store.dispatch(&call).is_err());
            }
            0 => store.released(node),
            1 => assert_eq!(store.dispatch(&end).err(), Some(VERIFY_FAILED)),
            _ => {
                let reply = store.dispatch(&end).unwrap();
                assert!(reply.clear);
                assert_eq!(reply.bytes.len(), 24);
                assert_eq!(reply.bytes[4..8], 16i32.to_le_bytes());
                assert_eq!(reply.bytes[8..], [0; 16]);
            }
        }
        assert!(store.dispatch(&end).is_err());
    }
}
