//! Dimensionamento dos arquivos de memória compartilhada do Android.

use crate::core::constants::units::{KIB, MIB};

/// Granularidade em bytes dos buffers de fontes, gráficos e parcelas Binder.
pub(crate) const SHM_ALIGNMENT: u64 = 16 * KIB;

/// Bytes que o alocador pode conceder a janelas e bitmaps de hardware.
/// As páginas do host são materializadas quando o produtor desenha.
pub(crate) const ALLOCATOR_BYTES: u64 = 512 * MIB;
/// Número máximo de buffers simultâneos ainda não devolvidos ao alocador.
pub(crate) const MAX_OUTSTANDING_BUFFERS: usize = 512;
/// Um buffer deve caber em um único envio de textura ao driver GL.
pub(crate) const MAX_BUFFER_BYTES: u64 = 64 * MIB;

/// Texturas das superfícies e duas telas de composição de até 4096 × 4096.
/// A retenção do compositor é contabilizada separadamente das concessões.
pub(crate) const MIXER_TEXTURE_BYTES: u64 = 512 * MIB;
