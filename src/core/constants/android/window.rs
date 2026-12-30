pub(crate) const FLAG_NOT_FOCUSABLE: i32 = 0x8;
pub(crate) const FLAG_SCALED: i32 = 0x4000;

/// Maior dimensão de um buffer gráfico, em pixels.
pub(crate) const MAX_BUFFER_EDGE: i32 = 16_384;

/// Limite absoluto dos deslocamentos e tamanhos validados pelo layout.
pub(crate) const MAX_LAYOUT_COORDINATE: i32 = 16_384;
pub(crate) const LAYER_DESTINATION: u64 = 1 << 32;

/// Máscaras de Gravity usadas no posicionamento de diálogos e menus.
pub(crate) const RELATIVE: i32 = 0x0080_0000;
pub(crate) const DISPLAY_CLIP_HORIZONTAL: i32 = 0x0100_0000;
pub(crate) const DISPLAY_CLIP_VERTICAL: i32 = 0x1000_0000;
pub(crate) const TOP_LEFT: i32 = 0x33;
