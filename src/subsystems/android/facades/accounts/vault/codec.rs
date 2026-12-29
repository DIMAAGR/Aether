//! Keep the public index encoding separate from the optional protected payload.
use super::*;

/// Any text as a part of the index, without what separates the others.
pub(super) fn escape(out: &mut String, text: &str) {
    use std::fmt::Write;
    for c in text.chars() {
        match c {
            '%' | ',' | '\t' | '\n' | '\r' => {
                write!(out, "%{:02x}", c as u32).expect("writing into a String")
            }
            _ => out.push(c),
        }
    }
}

pub(super) fn unescape(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut out = parts.next()?.to_owned();
    for part in parts {
        let code = u8::from_str_radix(part.get(..2)?, 16).ok()?;
        out.push(code as char);
        out.push_str(&part[2..]);
    }
    Some(out)
}

impl AccountRecord {
    pub(in super::super) fn key(&self) -> (String, String) {
        (self.account_type.clone(), self.name.clone())
    }

    // Both ordinary and forced notifications need only the identity and
    // visibility seen by account_news. Never hold credentials in the queue.
    pub(super) fn notice(&self) -> Self {
        Self {
            account_type: self.account_type.clone(),
            name: self.name.clone(),
            visibility: self.visibility.clone(),
            ..Default::default()
        }
    }

    pub(super) fn has_secrets(&self) -> bool {
        self.password.is_some() || !self.user_data.is_empty() || !self.auth_tokens.is_empty()
    }
}

pub(in super::super) fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_FIELD_LEN
        && !value
            .bytes()
            .any(|b| matches!(b, 0 | b'\n' | b'\r' | b'\t'))
}

fn encode_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_str(out: &mut Vec<u8>, s: &str) {
    encode_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

fn decode_u32(buf: &mut &[u8]) -> io::Result<u32> {
    if buf.len() < 4 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (head, rest) = buf.split_at(4);
    *buf = rest;
    Ok(u32::from_le_bytes(head.try_into().unwrap()))
}

fn decode_str(buf: &mut &[u8]) -> io::Result<String> {
    let len = decode_u32(buf)? as usize;
    if len > MAX_SECRET_LEN || buf.len() < len {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (head, rest) = buf.split_at(len);
    *buf = rest;
    String::from_utf8(head.to_vec()).map_err(|_| io::ErrorKind::InvalidData.into())
}

pub(super) fn serialize_secrets(records: &Records) -> Vec<u8> {
    let mut out = Vec::new();
    let with_secrets: Vec<&AccountRecord> = records.values().filter(|r| r.has_secrets()).collect();
    encode_u32(&mut out, 1); // format version
    encode_u32(&mut out, with_secrets.len() as u32);
    for rec in with_secrets {
        encode_str(&mut out, &rec.account_type);
        encode_str(&mut out, &rec.name);
        match &rec.password {
            Some(pw) => {
                encode_u32(&mut out, 1);
                encode_str(&mut out, pw);
            }
            None => encode_u32(&mut out, 0),
        }
        encode_u32(&mut out, rec.user_data.len() as u32);
        for (k, v) in &rec.user_data {
            encode_str(&mut out, k);
            encode_str(&mut out, v);
        }
        encode_u32(&mut out, rec.auth_tokens.len() as u32);
        for (k, v) in &rec.auth_tokens {
            encode_str(&mut out, k);
            encode_str(&mut out, v);
        }
    }
    out
}

pub(super) fn deserialize_secrets(bytes: &[u8], records: &mut Records) -> io::Result<()> {
    let mut cur = bytes;
    if decode_u32(&mut cur)? != 1 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let count = decode_u32(&mut cur)? as usize;
    if count > MAX_ACCOUNTS {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for _ in 0..count {
        let account_type = decode_str(&mut cur)?;
        let name = decode_str(&mut cur)?;
        let has_pw = decode_u32(&mut cur)?;
        let password = if has_pw == 1 {
            Some(decode_str(&mut cur)?)
        } else {
            None
        };
        let ud_count = decode_u32(&mut cur)? as usize;
        let mut user_data = BTreeMap::new();
        if ud_count > MAX_ENTRIES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for _ in 0..ud_count {
            let k = decode_str(&mut cur)?;
            let v = decode_str(&mut cur)?;
            user_data.insert(k, v);
        }
        let tok_count = decode_u32(&mut cur)? as usize;
        let mut auth_tokens = BTreeMap::new();
        if tok_count > MAX_ENTRIES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for _ in 0..tok_count {
            let k = decode_str(&mut cur)?;
            let v = decode_str(&mut cur)?;
            auth_tokens.insert(k, v);
        }
        if let Some(rec) = records.get_mut(&(account_type, name)) {
            rec.password = password;
            rec.user_data = user_data;
            rec.auth_tokens = auth_tokens;
        }
    }
    Ok(())
}

#[cfg(feature = "keystore")]
fn load_or_create_keys(
    dir: &Path,
) -> io::Result<(Vec<u8>, crate::platforms::key_wrapping::Envelope)> {
    use crate::platforms::key_wrapping;
    let owner_path = dir.join("owner.key");
    let env_path = dir.join("wrap.env");
    if owner_path.is_file() && env_path.is_file() {
        let owner = fs::read(&owner_path)?;
        let env_bytes = fs::read(&env_path)?;
        let env: key_wrapping::Envelope = env_bytes
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidData)?;
        key_wrapping::verify(&owner, SECRETS_BINDING, &env)?;
        return Ok((owner, env));
    }
    let owner = key_wrapping::create()?;
    let mut raw = [0u8; 32];
    crate::platforms::process::entropy(&mut raw)?;
    let env = key_wrapping::seal(&owner, SECRETS_BINDING, &raw)?;
    raw.fill(0);
    write_private(&owner_path, &owner)?;
    write_private(&env_path, &env)?;
    Ok((owner, env))
}

#[cfg(feature = "keystore")]
pub(super) fn encrypt_secrets(dir: &Path, plain: &[u8]) -> io::Result<Vec<u8>> {
    let (owner, env) = load_or_create_keys(dir)?;
    crate::platforms::key_wrapping::seal_message(&owner, SECRETS_BINDING, &env, plain)
}

#[cfg(feature = "keystore")]
pub(super) fn decrypt_secrets(dir: &Path, combined: &[u8]) -> io::Result<Vec<u8>> {
    let owner = fs::read(dir.join("owner.key"))?;
    let env_bytes = fs::read(dir.join("wrap.env"))?;
    let env: crate::platforms::key_wrapping::Envelope = env_bytes
        .try_into()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let plain_len = combined
        .len()
        .checked_sub(28)
        .filter(|&n| n > 0)
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut out = vec![0u8; plain_len];
    crate::platforms::key_wrapping::open_message(
        &owner,
        SECRETS_BINDING,
        &env,
        combined,
        &mut out,
    )?;
    Ok(out)
}
