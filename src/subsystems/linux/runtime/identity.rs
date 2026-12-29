use super::write_result;
use crate::platforms::memory::copy;
use crate::subsystems::linux::errno::EFAULT;
use crate::subsystems::linux::{Pending, SPACE};
use std::{
    cell::Cell,
    sync::{Mutex, OnceLock},
};

static PROCESS_NAME: Mutex<[u8; 16]> = Mutex::new([0; 16]);
static CWD: OnceLock<Vec<u8>> = OnceLock::new();

thread_local! {
    static NAME: Cell<[u8; 16]> = const { Cell::new([0; 16]) };
}

pub(in crate::subsystems::linux) fn set_cwd(value: &str) -> Result<(), Pending> {
    if !value.starts_with('/') || value.as_bytes().contains(&0) {
        return Err(Pending("diretório corrente convidado inválido"));
    }
    CWD.set([value.as_bytes(), &[0]].concat())
        .map_err(|_| Pending("diretório corrente já configurado"))
}

pub(in crate::subsystems::linux) fn child_of_cwd(name: &[u8]) -> Option<Vec<u8>> {
    if matches!(name, b"" | b"." | b"..") || name.contains(&b'/') {
        return None;
    }
    let cwd = CWD.get()?.strip_suffix(&[0])?;
    let parent = cwd.strip_suffix(b"/").unwrap_or(cwd);
    Some([parent, b"/", name].concat())
}

pub(in crate::subsystems::linux) fn getcwd(address: usize, size: u64) -> Result<i64, Pending> {
    let cwd = CWD
        .get()
        .ok_or(Pending("diretório corrente fora da sessão Linux"))?;
    if size == 0 {
        return Ok(-22);
    }
    if size < cwd.len() as u64 {
        return Ok(-34);
    }
    write_result(address, cwd, cwd.len() as i64)
}

/// A captura atravessa o spawn de clone_bionic. O filho e report_abort
/// consomem só o prefixo até NUL, sem emprestar a TLS da thread de origem.
/// PR_GET_NAME continua entregando o campo inteiro, inclusive o padding.
pub(in crate::subsystems::linux) struct ThreadName([u8; 16]);

impl std::ops::Deref for ThreadName {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        let end = self.0.iter().position(|&b| b == 0).unwrap_or(self.0.len());
        &self.0[..end]
    }
}

pub(in crate::subsystems::linux) fn name() -> ThreadName {
    ThreadName(NAME.get())
}

pub(in crate::subsystems::linux) fn process_name() -> [u8; 16] {
    *PROCESS_NAME.lock().unwrap_or_else(|e| e.into_inner())
}

pub(in crate::subsystems::linux) fn set_name(name: &[u8]) {
    let mut value = [0; 16];
    let length = name.len().min(15);
    value[..length].copy_from_slice(&name[..length]);
    NAME.set(value);
    if crate::platforms::process::is_initial_thread() {
        *PROCESS_NAME.lock().unwrap_or_else(|e| e.into_inner()) = value;
    }
}

pub(in crate::subsystems::linux) fn thread_name(args: [u64; 6]) -> Result<i64, Pending> {
    let [option, address, ..] = args;
    let address = address as usize;
    if option == 16 {
        return write_result(address, &NAME.get(), 0);
    }
    // Um NUL na última posição acessível encerra um nome válido. Ler
    // antecipadamente os 15 bytes poderia cruzar a próxima proteção.
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = [0; 15];
    for (index, byte) in data.iter_mut().enumerate() {
        let Some(at) = address.checked_add(index) else {
            return Ok(-EFAULT);
        };
        if !space.accessible(at, 1, false)? || !copy::read(at, std::slice::from_mut(byte)) {
            return Ok(-EFAULT);
        }
        if *byte == 0 {
            break;
        }
    }
    set_name(&data);
    Ok(0)
}
