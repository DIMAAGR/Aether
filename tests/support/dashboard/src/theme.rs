//! Palette of Aether Studio, so both interfaces read as one product.
use ratatui::style::Color;
pub const BG: Color = Color::Rgb(9, 15, 29);
pub const PANEL: Color = Color::Rgb(11, 18, 34);
pub const RAISED: Color = Color::Rgb(20, 31, 53);
pub const LINE: Color = Color::Rgb(38, 52, 82);
pub const DIM: Color = Color::Rgb(138, 151, 174);
pub const FAINT: Color = Color::Rgb(94, 108, 134);
pub const TEXT: Color = Color::Rgb(230, 237, 247);
pub const CYAN: Color = Color::Rgb(34, 184, 216);
pub const PURPLE: Color = Color::Rgb(129, 140, 248);
pub const GREEN: Color = Color::Rgb(52, 211, 153);
pub const RED: Color = Color::Rgb(244, 96, 122);
pub const GOLD: Color = Color::Rgb(245, 181, 74);
pub fn status(s: &str) -> Color {
    // A task shows its subtasks after its state.
    match s.split("  ").next().unwrap_or(s) {
        "APPROVED" | "Concluída" | "ativa" | "adquirido" | "demo funcional" | "usado" => GREEN,
        "FAILED" | "ERROR" | "falhou" | "interrompida" | "sem liberação" => RED,
        "BLOCKED" | "WARN" | "Bloqueada" | "encerrando" | "retido" | "drenando" | "parcial"
        | "bloqueado" | "não oferecido" => GOLD,
        "RUNNING" | "recente" | "Em andamento" | "preparando" | "instala" | "abre" => CYAN,
        "Planejada" => PURPLE,
        "PENDING" | "" | "—" | "INFO" | "Condicional" | "encerrada" | "liberado"
        | "não testado" => DIM,
        _ if s.starts_with(['×', '✗']) || s.starts_with("FAILED") => RED,
        _ if s.starts_with('✓') => GREEN,
        _ => DIM,
    }
}
