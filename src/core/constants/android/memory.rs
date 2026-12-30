//! Dimensionamento dos arquivos de memória compartilhada do Android.

use crate::core::constants::units::KIB;

/// Granularidade em bytes dos buffers de fontes, gráficos e parcelas Binder.
pub(crate) const SHM_ALIGNMENT: u64 = 16 * KIB;
