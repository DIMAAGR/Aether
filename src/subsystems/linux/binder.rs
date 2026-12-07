//! Adaptação da UAPI Linux. Ponteiros convidados nunca atravessam o subsistema.
use super::errno::{EBADF, EINVAL};
use super::{FILES, Pending, SPACE};
use crate::{platforms::memory::copy, subsystems::android::binder::VERSION};

// linux/android/binder.h e asm-generic/ioctl.h, ARM64.
const BINDER_VERSION: u32 = 0xc004_6209;
const BINDER_SET_MAX_THREADS: u32 = 0x4004_6205;
const ENOTTY: i64 = 25;

pub(super) fn ioctl(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, request, address, ..] = args;
    let request = request as u32;
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(binder) = files.binder(fd as i32) else {
        // Preserve o diagnóstico de outros ioctls fora do perfil.
        if !files.binder_admitted() || !matches!(request, BINDER_VERSION | BINDER_SET_MAX_THREADS) {
            return Err(Pending("ioctl fora do contrato"));
        }
        return Ok(if files.fcntl(fd as i32, 1) == Ok(-EBADF) {
            -EBADF
        } else {
            -ENOTTY
        });
    };
    drop(files);

    let address = address as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    match request {
        BINDER_VERSION => {
            let version = VERSION.to_le_bytes();
            if !space.accessible(address, version.len(), true)? {
                return Ok(-EINVAL);
            }
            // SAFETY: SPACE conserva os quatro bytes graváveis até o fim da cópia.
            Ok(if unsafe { copy::write(address, &version) } {
                0
            } else {
                -EINVAL
            })
        }
        BINDER_SET_MAX_THREADS => {
            let mut limit = [0; 4];
            if !space.accessible(address, limit.len(), false)? || !copy::read(address, &mut limit) {
                return Ok(-EINVAL);
            }
            drop(space);
            binder
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .set_max_threads(u32::from_le_bytes(limit));
            Ok(0)
        }
        _ => Err(Pending("ioctl Binder fora do recorte experimental")),
    }
}
