use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle};

pub const BG: Color32 = Color32::from_rgb(0x12, 0x16, 0x1C);
pub const PANEL: Color32 = Color32::from_rgb(0x18, 0x1E, 0x26);
pub const CARD: Color32 = Color32::from_rgb(0x1D, 0x24, 0x2E);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x23, 0x2C, 0x38);
pub const BORDER: Color32 = Color32::from_rgb(0x2A, 0x33, 0x3F);
pub const FG: Color32 = Color32::from_rgb(0xE8, 0xED, 0xF2);
pub const FG_STRONG: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const MUTED: Color32 = Color32::from_rgb(0x98, 0xA6, 0xB5);
pub const FAINT: Color32 = Color32::from_rgb(0x6F, 0x7D, 0x8C);
pub const ACCENT: Color32 = Color32::from_rgb(0x4C, 0xC2, 0xFF);
pub const ACCENT_DIM: Color32 = Color32::from_rgba_premultiplied(0x1C, 0x3E, 0x52, 0xFF);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x14, 0x27, 0x33);
pub const OK: Color32 = Color32::from_rgb(0x5E, 0xD3, 0x9B);
pub const WARN: Color32 = Color32::from_rgb(0xF2, 0xB5, 0x5A);
pub const DANGER: Color32 = Color32::from_rgb(0xF2, 0x7C, 0x7C);

pub const R: u8 = 6;

pub fn radius() -> CornerRadius {
    CornerRadius::same(R)
}

pub fn aplicar(ctx: &egui::Context) {
    // A família proporcional padrão não traz setas (↑ ↓ ← →). O Hack, já
    // embutido no egui, cobre esses glifos e entra como último recurso.
    let mut fontes = egui::FontDefinitions::default();
    if let Some(familia) = fontes.families.get_mut(&FontFamily::Proportional) {
        if !familia.iter().any(|f| f == "Hack") {
            familia.push("Hack".to_owned());
        }
    }
    ctx.set_fonts(fontes);

    let mut style = (*ctx.style()).clone();
    use FontFamily::Proportional;
    style.text_styles.insert(TextStyle::Heading, FontId::new(24.0, Proportional));
    style.text_styles.insert(TextStyle::Body, FontId::new(13.5, Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(13.5, Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(11.5, Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace));
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 30.0;

    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(FG);
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(0x0E, 0x12, 0x17);
    v.faint_bg_color = CARD;
    v.code_bg_color = CARD;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(0x4C, 0xC2, 0xFF, 0x55);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARN;
    v.error_fg_color = DANGER;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_corner_radius = radius();
    v.menu_corner_radius = radius();

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.weak_bg_fill = CARD;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0, FG);
    w.inactive.bg_fill = CARD;
    w.inactive.weak_bg_fill = CARD;
    w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0, FG);
    w.hovered.bg_fill = CARD_HOVER;
    w.hovered.weak_bg_fill = CARD_HOVER;
    w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x3A, 0x4A, 0x5C));
    w.hovered.fg_stroke = Stroke::new(1.0, FG_STRONG);
    w.active.bg_fill = ACCENT_DIM;
    w.active.weak_bg_fill = ACCENT_DIM;
    w.active.bg_stroke = Stroke::new(1.0, ACCENT);
    w.active.fg_stroke = Stroke::new(1.0, FG_STRONG);
    w.open.bg_fill = CARD_HOVER;
    w.open.weak_bg_fill = CARD_HOVER;
    w.open.bg_stroke = Stroke::new(1.0, ACCENT);
    w.open.fg_stroke = Stroke::new(1.0, FG_STRONG);
    for widget in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        widget.corner_radius = radius();
    }
    v.widgets = w.clone();
    style.visuals = v;
    ctx.set_style(style);
}

pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(radius())
        .inner_margin(Margin::same(18))
}

pub fn subcard() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(13, 11))
}

pub fn pill(ui: &mut egui::Ui, texto: &str, cor: Color32) {
    let gal = ui.painter().layout_no_wrap(texto.to_string(), FontId::proportional(11.5), cor);
    let size = egui::vec2(gal.size().x + 18.0, 22.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(11), Color32::from_rgba_unmultiplied(cor.r(), cor.g(), cor.b(), 26));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(11),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(cor.r(), cor.g(), cor.b(), 110)),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(rect.center() - gal.size() / 2.0, gal, cor);
}

pub fn botao_primario(ui: &mut egui::Ui, texto: &str) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(texto).color(Color32::from_rgb(0x08, 0x1A, 0x24)).strong())
        .fill(ACCENT)
        .stroke(Stroke::new(0.0, ACCENT))
        .corner_radius(radius());
    ui.add(btn)
}

pub fn botao_suave(ui: &mut egui::Ui, texto: &str) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(texto).color(FG))
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(radius());
    ui.add(btn)
}

pub fn botao_perigo(ui: &mut egui::Ui, texto: &str) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(texto).color(DANGER))
        .fill(Color32::from_rgba_unmultiplied(DANGER.r(), DANGER.g(), DANGER.b(), 18))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(DANGER.r(), DANGER.g(), DANGER.b(), 120)))
        .corner_radius(radius());
    ui.add(btn)
}

pub fn titulo_secao(ui: &mut egui::Ui, texto: &str, sub: Option<&str>) {
    ui.label(egui::RichText::new(texto).size(15.5).strong().color(FG_STRONG));
    if let Some(s) = sub {
        ui.label(egui::RichText::new(s).size(12.0).color(MUTED));
    }
}

pub fn label_pequeno(ui: &mut egui::Ui, texto: &str) {
    ui.label(egui::RichText::new(texto).size(11.5).strong().color(MUTED));
}

pub fn linha(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0, BORDER);
    ui.add_space(6.0);
}

pub fn cabecalho_pagina(ui: &mut egui::Ui, titulo: &str, desc: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(titulo).size(22.0).strong().color(FG_STRONG));
    ui.label(egui::RichText::new(desc).size(13.0).color(MUTED));
    ui.add_space(8.0);
}

pub fn card_hero() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgb(0x1A, 0x22, 0x2C))
        .stroke(Stroke::new(1.0, Color32::from_rgb(0x2F, 0x3D, 0x4D)))
        .corner_radius(radius())
        .inner_margin(Margin::same(20))
}

/// Brilho radial discreto no canto superior direito do retângulo informado.
/// Mantém os alfas baixos para não reduzir o contraste do texto sobre o cartão.
pub fn brilho(ui: &egui::Ui, rect: egui::Rect, cor: Color32) {
    let p = ui.painter_at(rect.intersect(ui.clip_rect()));
    let base = (rect.width() * 0.45).clamp(110.0, 190.0);
    let centro = egui::pos2(rect.right() - 24.0, rect.top() + 6.0);
    for (fator, a) in [(1.0_f32, 7u8), (0.66, 10), (0.38, 14), (0.16, 18)] {
        p.circle_filled(centro, base * fator, Color32::from_rgba_unmultiplied(cor.r(), cor.g(), cor.b(), a));
    }
}

/// Filete de acento esmaecido, usado sob a barra superior.
pub fn filete(ui: &mut egui::Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), ACCENT);
    mesh.colored_vertex(rect.right_top(), Color32::from_rgba_unmultiplied(76, 194, 255, 0));
    mesh.colored_vertex(rect.right_bottom(), Color32::from_rgba_unmultiplied(76, 194, 255, 0));
    mesh.colored_vertex(rect.left_bottom(), ACCENT);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(mesh);
}
