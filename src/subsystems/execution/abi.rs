//! Invocação de funções inteiras no recorte ARM64 Android/Darwin.
//!
//! O ELF não descreve tipos, então a assinatura vem de quem pede a chamada.
//! Para as assinaturas simples da CLI, a convenção Darwin arm64 coincide com a
//! AAPCS64: argumentos inteiros em `x0`/`x1`, retorno em `x0` (ou `w0` para
//! 32 bits) e os mesmos registradores preservados. Valores de 32 bits são
//! lidos só da metade baixa, porque a AAPCS64 não define os bits altos.

use std::fmt;

std::arch::global_asm!(include_str!("abi_mixed.S"));

unsafe extern "C" {
    fn aether_call_mixed_integers(
        address: usize,
        values: *const i64,
        callback: extern "C" fn(i64) -> i64,
    ) -> i64;
}

/// Assinatura fixa medida na AET-009. O callback é síncrono e inteiro.
#[derive(Clone, Copy, Debug)]
pub struct MixedIntegers {
    pub signed: i8,
    pub unsigned: u16,
    pub words: [i64; 5],
    pub callback: extern "C" fn(i64) -> i64,
    pub stack_signed: i8,
    pub stack_unsigned: u16,
}

impl MixedIntegers {
    fn values(self) -> [i64; 9] {
        let [c, d, e, f, g] = self.words;
        [
            self.signed.into(),
            self.unsigned.into(),
            c,
            d,
            e,
            f,
            g,
            self.stack_signed.into(),
            self.stack_unsigned.into(),
        ]
    }
}

// Igualdade de invocações inclui o endereço efetivamente entregue em x7.
impl PartialEq for MixedIntegers {
    fn eq(&self, other: &Self) -> bool {
        self.values() == other.values() && std::ptr::fn_addr_eq(self.callback, other.callback)
    }
}

impl Eq for MixedIntegers {}

/// Número máximo de argumentos inteiros aceitos pelo recorte.
pub const MAX_ARGS: usize = 2;

/// Assinatura usada para chamar a função.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invocation<'a> {
    /// `int64_t f(int64_t...)`, com até [`MAX_ARGS`] argumentos.
    Int64(&'a [i64]),
    /// `int32_t f(void)`.
    Int32NoArgs,
    Mixed(MixedIntegers),
    /// `int64_t f(int64_t (*)(int64_t))`. O callback continua válido até a
    /// liberação da imagem, inclusive durante os finalizadores.
    Callback(HostCallback),
}

/// Função do host entregue ao convidado como `int64_t (*)(int64_t)`.
#[derive(Clone, Copy, Debug)]
pub struct HostCallback(pub extern "C" fn(i64) -> i64);

// Igualdade pelo endereço efetivamente entregue em x0.
impl PartialEq for HostCallback {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::fn_addr_eq(self.0, other.0)
    }
}

impl Eq for HostCallback {}

impl Invocation<'_> {
    /// Confere se a assinatura está no recorte antes de qualquer chamada.
    pub fn check(&self) -> Result<(), ArityError> {
        match self {
            Self::Int64(args) if args.len() > MAX_ARGS => Err(ArityError(args.len())),
            _ => Ok(()),
        }
    }

    /// Declaração C equivalente, para o relatório.
    pub fn declaration(&self, symbol: &str) -> String {
        match self {
            Self::Int64(args) => {
                // The report is public even for arities the runner rejects.
                // Build it without a temporary vector or a joined String.
                let mut text = String::with_capacity(
                    "int64_t (void)".len() + symbol.len() + "int64_t, ".len() * args.len(),
                );
                text.push_str("int64_t ");
                text.push_str(symbol);
                text.push('(');
                if args.is_empty() {
                    text.push_str("void");
                } else {
                    text.push_str("int64_t");
                    for _ in &args[1..] {
                        text.push_str(", int64_t");
                    }
                }
                text.push(')');
                text
            }
            Self::Int32NoArgs => format!("int32_t {symbol}(void)"),
            Self::Mixed(_) => format!(
                "int16_t {symbol}(int8_t, uint16_t, int64_t, int64_t, int64_t, int64_t, int64_t, int64_t (*)(int64_t), int8_t, uint16_t)"
            ),
            Self::Callback(_) => format!("int64_t {symbol}(int64_t (*)(int64_t))"),
        }
    }

    /// Chamada com os valores concretos, para o relatório.
    pub fn render(&self, symbol: &str) -> String {
        match self {
            Self::Int64(args) => {
                use std::fmt::Write;
                // Include the sign of i64::MIN and room for a separator.
                const SLOT: usize = "-9223372036854775808, ".len();
                let mut text = String::with_capacity(symbol.len() + 2 + SLOT * args.len());
                text.push_str(symbol);
                text.push('(');
                for (i, value) in args.iter().enumerate() {
                    if i > 0 {
                        text.push_str(", ");
                    }
                    write!(text, "{value}").expect("String accepts formatted integers");
                }
                text.push(')');
                text
            }
            Self::Int32NoArgs => format!("{symbol}()"),
            Self::Mixed(args) => {
                let [a, b, c, d, e, f, g, i, j] = args.values();
                format!("{symbol}({a}, {b}, {c}, {d}, {e}, {f}, {g}, callback, {i}, {j})")
            }
            Self::Callback(_) => format!("{symbol}(callback)"),
        }
    }
}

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

/// Invoca uma função ARM64. As assinaturas da CLI usam a convenção C
/// comum. A assinatura mista materializa a pilha Android no adaptador.
/// Os retornos de 16 e 32 bits são estendidos com sinal para i64.
///
/// # Safety
///
/// `address` precisa apontar para uma função mapeada como executável durante
/// toda a chamada, com a assinatura não variádica descrita por `invocation`.
/// A função deve respeitar a AAPCS64 e o recorte descrito em
/// [`super::loader::LoadedImage::call`].
pub(super) unsafe fn call(address: usize, invocation: Invocation<'_>) -> Result<i64, ArityError> {
    invocation.check()?;
    // SAFETY: o chamador garante o endereço executável e a assinatura
    // correspondente a um dos casos abaixo. `extern "C"` impede unwind
    // através desta fronteira.
    let result = unsafe {
        match invocation {
            Invocation::Int64([]) => {
                let f: extern "C" fn() -> i64 = std::mem::transmute(address);
                f()
            }
            Invocation::Int64(&[a]) => {
                let f: extern "C" fn(i64) -> i64 = std::mem::transmute(address);
                f(a)
            }
            Invocation::Int64(&[a, b]) => {
                let f: extern "C" fn(i64, i64) -> i64 = std::mem::transmute(address);
                f(a, b)
            }
            Invocation::Int64(args) => return Err(ArityError(args.len())),
            Invocation::Mixed(args) => {
                // A tabela vive até o retorno. O adaptador lê nove palavras,
                // cria os dois slots AAPCS64 e restaura o frame Darwin.
                aether_call_mixed_integers(address, args.values().as_ptr(), args.callback)
            }
            Invocation::Int32NoArgs => {
                let f: extern "C" fn() -> i32 = std::mem::transmute(address);
                i64::from(f())
            }
            Invocation::Callback(HostCallback(callback)) => {
                let f: extern "C" fn(extern "C" fn(i64) -> i64) -> i64 =
                    std::mem::transmute(address);
                f(callback)
            }
        }
    };
    Ok(result)
}

/// Argumentos que o linker do Android entrega a cada inicializador:
/// `void f(int argc, char **argv, char **envp)`.
#[derive(Clone, Copy, Debug)]
pub struct ProcessArguments {
    pub argc: i32,
    pub argv: *const *const std::ffi::c_char,
    pub envp: *const *const std::ffi::c_char,
}

/// Chama um inicializador ou, sem `arguments`, um finalizador `void f(void)`.
///
/// # Safety
///
/// `address` precisa ser uma função de um array validado, mapeada como
/// executável durante a chamada, e os ponteiros de `arguments` precisam valer
/// até o fim do processo.
pub(super) unsafe fn call_lifecycle(address: usize, arguments: Option<ProcessArguments>) {
    // SAFETY: pelo contrato acima. `extern "C"` impede unwind na fronteira.
    unsafe {
        match arguments {
            Some(a) => {
                let f: extern "C" fn(
                    i32,
                    *const *const std::ffi::c_char,
                    *const *const std::ffi::c_char,
                ) = std::mem::transmute(address);
                f(a.argc, a.argv, a.envp)
            }
            None => {
                let f: extern "C" fn() = std::mem::transmute(address);
                f()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_the_supported_signatures() {
        assert_eq!(
            Invocation::Int64(&[2, 5]).declaration("f"),
            "int64_t f(int64_t, int64_t)"
        );
        assert_eq!(Invocation::Int64(&[]).declaration("f"), "int64_t f(void)");
        assert_eq!(Invocation::Int32NoArgs.declaration("p"), "int32_t p(void)");
        assert_eq!(Invocation::Int64(&[-7, 42]).render("f"), "f(-7, 42)");
        assert_eq!(Invocation::Int32NoArgs.render("p"), "p()");
    }

    #[test]
    fn rejects_arity_outside_the_scope() {
        assert_eq!(Invocation::Int64(&[1, 2, 3]).check(), Err(ArityError(3)));
        assert_eq!(Invocation::Int32NoArgs.check(), Ok(()));
    }
}
