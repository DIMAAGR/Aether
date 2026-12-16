use ratatui::style::Color;
pub const BG: Color = Color::Rgb(22, 22, 30);
pub const PANEL: Color = Color::Rgb(26, 27, 38);
pub const LINE: Color = Color::Rgb(44, 49, 80);
pub const DIM: Color = Color::Rgb(125, 136, 177);
pub const TEXT: Color = Color::Rgb(192, 202, 245);
pub const BLUE: Color = Color::Rgb(122, 162, 247);
pub const CYAN: Color = Color::Rgb(125, 207, 255);
pub const PURPLE: Color = Color::Rgb(187, 154, 247);
pub const GREEN: Color = Color::Rgb(158, 206, 106);
pub const RED: Color = Color::Rgb(247, 118, 142);
pub const GOLD: Color = Color::Rgb(224, 175, 104);
pub fn status(s: &str) -> Color {
    match s {
        "APPROVED" | "Concluída" => GREEN,
        "FAILED" | "ERROR" => RED,
        "BLOCKED" | "WARN" => GOLD,
        "RUNNING" | "Em andamento" => CYAN,
        "PENDING" | "" | "—" => DIM,
        _ => PURPLE,
    }
}
