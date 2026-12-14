//! Preserva o valor lógico de x18 nas operações explícitas do Bionic fixado.
use super::{Adapted, NOP, branch};
use std::{cell::Cell, io};

thread_local! {static VALUE: Cell<u64> = const {Cell::new(0)};}

unsafe extern "C" {
    fn aether_x18_bridge();
}

#[unsafe(no_mangle)]
extern "C" fn aether_x18_cell() -> *mut u64 {
    VALUE.with(Cell::as_ptr)
}

pub(crate) fn reset() {
    VALUE.set(0);
}

pub(crate) fn read() -> u64 {
    VALUE.get()
}

pub(crate) fn write(value: u64) {
    VALUE.set(value);
}

pub(super) const LINKER_X18: &[(usize, u32)] = &[(0x9fe54, 0xaa1303f2), (0xf0bb4, 0xa9094c12)];
pub(super) const BOOTSTRAP_LINKER_X18: &[(usize, u32)] =
    &[(0x9fe54, 0xaa1303f2), (0xf13a4, 0xa9094c12)];
pub(super) const LIBC_X18: &[(usize, u32)] = &[
    (0x6b970, 0xaa1303f2),
    (0x8113c, 0x92403643),
    (0x81444, 0x9272c652),
    (0x81448, 0xaa120072),
    (0xcaf08, 0xa9494c12),
    (0xcafa0, 0xa9094c12),
];

pub(super) fn patch(
    original: &[u8],
    code: &mut Adapted,
    tail: usize,
    file_offset: usize,
    sites: &[(usize, u32)],
) -> io::Result<()> {
    for &(position, op) in sites {
        let pc = position
            .checked_sub(file_offset)
            .ok_or_else(|| io::Error::other("sítio x18 fora da janela"))?;
        if original.get(pc..pc + 4) != Some(op.to_le_bytes().as_slice()) {
            return Err(io::Error::other("instrução x18 fora do inventário"));
        }
        let action = match op {
            // O acessor devolve a célula em x16. x30 é um temporário
            // protegido pelo quadro do stub. Nenhuma operação altera NZCV.
            0xaa1303f2 => [0xf9000213, NOP, NOP], // mov x18,x19
            0xa9094c12 => [0xf940021e, 0xa9094c1e, NOP], // stp x18,x19,[x0,#0x90]
            0xa9094d12 => [0xf940021e, 0xa9094d1e, NOP], // stp x18,x19,[x8,#0x90]
            0xa9494c12 => [0xa9494c1e, 0xf900021e, NOP], // ldp x18,x19,[x0,#0x90]
            0x92403643 => [0xf940021e, 0x924037c3, NOP], // and x3,x18,#0x3fff
            0x9272c652 => [0xf940021e, 0x9272c7de, 0xf900021e], // and x18,x18,#~0x3fff
            0xaa120072 => [0xf940021e, 0xaa1e007e, 0xf900021e], // orr x18,x3,x18
            _ => return Err(io::Error::other("operação x18 desconhecida")),
        };
        let at = tail
            .checked_add(code.stubs.len())
            .ok_or_else(|| io::Error::other("offset x18 inválido"))?;
        let words = [
            0xa9bf7bf0,
            0x58000130,
            0xd63f0200,
            action[0],
            action[1],
            action[2],
            0xa8c17bf0,
            branch(at + 28, code.text_base + pc + 4)?,
            NOP,
            NOP,
        ];
        code.stubs
            .extend(words.into_iter().flat_map(u32::to_le_bytes));
        code.stubs
            .extend((aether_x18_bridge as *const () as usize).to_le_bytes());
        code.file[pc..pc + 4].copy_from_slice(&branch(code.text_base + pc, at)?.to_le_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::memory::{Protection, Reservation, page_size};
    use std::sync::Barrier;

    #[test]
    fn audited_store_and_reload_use_the_calling_threads_logical_x18() {
        let original: Vec<u8> = [
            0xa9bf7bf3u32, // stp x19, x30, [sp,#-16]!
            0xaa0103f3,    // mov x19,x1
            0xa9494c12,    // ldp x18,x19,[x0,#0x90]
            0xa9094c12,    // stp x18,x19,[x0,#0x90]
            0xaa0103f3,    // mov x19,x1
            0xaa1303f2,    // mov x18,x19
            0xa8c17bf3,    // ldp x19,x30,[sp],#16
            0xd65f03c0,    // ret
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
        let mut code = Adapted {
            text_base: 0,
            file: original.clone(),
            sites: 0,
            stubs: Vec::new(),
        };
        let page = page_size();
        patch(
            &original,
            &mut code,
            page,
            0,
            &[(8, 0xa9494c12), (12, 0xa9094c12), (20, 0xaa1303f2)],
        )
        .unwrap();
        let mut map = Reservation::new(2 * page).unwrap();
        map.load(0..page, 0, &code.file, Protection::ReadExecute)
            .unwrap();
        map.load(page..2 * page, page, &code.stubs, Protection::ReadExecute)
            .unwrap();
        assert!(map.regions().unwrap().iter().all(|r| {
            let effective = r.effective_protection();
            effective.execute && !effective.write
        }));
        let at = map.base();
        let overlap = Barrier::new(2);
        std::thread::scope(|scope| {
            for value in [0x1542, 0x2742] {
                let overlap = &overlap;
                scope.spawn(move || {
                    reset();
                    let mut words = [0u64; 20];
                    words[18] = value << 1;
                    words[19] = value << 2;
                    // SAFETY: o código acima usa a ABI C, restaura x19/LR,
                    // e os únicos acessos escrevem no array local válido.
                    let function: unsafe extern "C" fn(*mut u64, u64) =
                        unsafe { std::mem::transmute(at) };
                    // SAFETY: array de 160 bytes, alinhado e exclusivo à thread.
                    unsafe { function(words.as_mut_ptr(), value) };
                    overlap.wait();
                    assert_eq!((words[18], words[19]), (value << 1, value << 2));
                    assert_eq!(read(), value);
                    reset();
                    assert_eq!(read(), 0);
                });
            }
        });
    }
}
