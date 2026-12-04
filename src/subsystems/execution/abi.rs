//! Invocação de funções inteiras no recorte ARM64 Android/Darwin.

use std::fmt;

/// Número máximo de argumentos inteiros aceitos pelo recorte.
pub const MAX_ARGS: usize = 2;

#[derive(Debug, PartialEq, Eq)]
pub struct ArityError(pub usize);

impl fmt::Display for ArityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} argumentos; o recorte aceita de 0 a {MAX_ARGS}",
            self.0
        )
    }
}

impl std::error::Error for ArityError {}

/// Invoca uma função pela convenção ARM64 compatível entre Android e Darwin.
///
/// # Safety
///
/// `address` precisa apontar para uma função mapeada como executável durante
/// toda a chamada, com a assinatura não variádica correspondente a `args`.
/// A função deve respeitar a AAPCS64 e o recorte descrito em
/// [`super::loader::LoadedImage::call_i64`].
pub(super) unsafe fn call_i64(address: usize, args: &[i64]) -> Result<i64, ArityError> {
    // SAFETY: o chamador garante o endereço executável e a assinatura
    // correspondente a um dos casos abaixo. `extern "C"` impede unwind
    // através desta fronteira.
    let result = unsafe {
        match *args {
            [] => {
                let f: extern "C" fn() -> i64 = std::mem::transmute(address);
                f()
            }
            [a] => {
                let f: extern "C" fn(i64) -> i64 = std::mem::transmute(address);
                f(a)
            }
            [a, b] => {
                let f: extern "C" fn(i64, i64) -> i64 = std::mem::transmute(address);
                f(a, b)
            }
            _ => return Err(ArityError(args.len())),
        }
    };
    Ok(result)
}
