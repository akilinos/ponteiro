use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Shape, Stroke, StrokeKind, Ui};
use ponteiro_core::{describe_short, Config, BUTTONS};

use crate::theme::{ACCENT, ACCENT_DIM, ACCENT_SOFT, BORDER, CARD, CARD_HOVER, FG, FG_STRONG, MUTED};

const BODY_FILL: Color32 = Color32::from_rgb(0x1C, 0x24, 0x2E);
const BODY_STROKE: Color32 = Color32::from_rgb(0x3B, 0x48, 0x58);
const SEAM: Color32 = Color32::from_rgb(0x30, 0x38, 0x42);
const WHEEL_FILL: Color32 = Color32::from_rgb(0x10, 0x15, 0x1B);
const WHEEL_STROKE: Color32 = Color32::from_rgb(0x34, 0x40, 0x4E);

pub fn interruptor(ui: &mut Ui, ligado: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 22.0), Sense::click());
    let fundo = if ligado { ACCENT } else { Color32::from_rgb(0x30, 0x3B, 0x48) };
    ui.painter().rect_filled(rect, CornerRadius::same(11), fundo);
    if resp.hovered() {
        ui.painter().rect_stroke(rect, CornerRadius::same(11), Stroke::new(1.0, ACCENT), StrokeKind::Inside);
    }
    let x = if ligado { rect.right() - 11.0 } else { rect.left() + 11.0 };
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 7.5, Color32::from_rgb(0x0E, 0x14, 0x1A));
    let _ = ligado;
    resp
}

/// Desenha o mouse com as 7 zonas clicáveis e devolve o índice clicado, se houver.
pub fn diagrama_mouse(ui: &mut Ui, selecionado: usize, config: &Config, perfil_id: &str, camada: u8) -> Option<usize> {
    let largura = 250.0;
    let altura = 320.0;
    let (area, resp) = ui.allocate_exact_size(egui::vec2(largura, altura), Sense::click());
    let origem = area.min;

    let bx = origem.x + 62.0;
    let by = origem.y + 8.0;
    let bw = 132.0;
    let bh = 296.0;
    let cx = bx + bw / 2.0;
    let topo_r = bw / 2.0;
    let base_r = 30.0;
    let costura_y = by + 118.0;

    let esquerdo = Rect::from_min_max(egui::pos2(bx, by), egui::pos2(cx, costura_y));
    let direito = Rect::from_min_max(egui::pos2(cx, by), egui::pos2(bx + bw, costura_y));
    let roda_topo = Rect::from_min_size(egui::pos2(cx - 14.0, by + 24.0), egui::vec2(28.0, 24.0));
    let roda_meio = Rect::from_min_size(egui::pos2(cx - 14.0, by + 50.0), egui::vec2(28.0, 24.0));
    let roda_baixo = Rect::from_min_size(egui::pos2(cx - 14.0, by + 76.0), egui::vec2(28.0, 24.0));
    let lateral4 = Rect::from_min_size(egui::pos2(bx - 30.0, by + 142.0), egui::vec2(38.0, 34.0));
    let lateral5 = Rect::from_min_size(egui::pos2(bx - 30.0, by + 184.0), egui::vec2(38.0, 34.0));

    let zonas: [(usize, Rect); 7] = [
        (0, esquerdo),
        (1, direito),
        (2, roda_meio),
        (3, lateral4),
        (4, lateral5),
        (5, roda_topo),
        (6, roda_baixo),
    ];
    // A roda fica sobre a faixa central; por isso tem prioridade no teste de clique.
    let zonas_hit: [(usize, Rect); 7] = [
        (2, roda_meio),
        (5, roda_topo),
        (6, roda_baixo),
        (0, esquerdo),
        (1, direito),
        (3, lateral4),
        (4, lateral5),
    ];
    let ponteiro = resp.hover_pos();
    let hover = ponteiro.and_then(|p| zonas_hit.iter().find(|(_, rect)| rect.contains(p)).map(|(i, _)| *i));

    let p = ui.painter();

    // Sombra sob o corpo.
    p.add(Shape::ellipse_filled(
        egui::pos2(cx, by + bh + 3.0),
        egui::vec2(bw * 0.46, 6.0),
        Color32::from_rgba_unmultiplied(0, 0, 0, 110),
    ));

    // Silhueta: cúpula superior arredondada, laterais retas e base com cantos menores.
    let mut corpo: Vec<egui::Pos2> = Vec::with_capacity(72);
    let passos = 22;
    for i in 0..=passos {
        let ang = std::f32::consts::PI * (1.0 - i as f32 / passos as f32);
        corpo.push(egui::pos2(cx + topo_r * ang.cos(), by + topo_r - topo_r * ang.sin()));
    }
    corpo.push(egui::pos2(bx + bw, by + bh - base_r));
    for i in 1..=10 {
        let ang = std::f32::consts::FRAC_PI_2 * (i as f32 / 10.0);
        corpo.push(egui::pos2(
            bx + bw - base_r + base_r * ang.cos(),
            by + bh - base_r + base_r * ang.sin(),
        ));
    }
    for i in 1..=10 {
        let ang = std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_2 * (i as f32 / 10.0);
        corpo.push(egui::pos2(
            bx + base_r + base_r * ang.cos(),
            by + bh - base_r + base_r * ang.sin(),
        ));
    }
    corpo.push(egui::pos2(bx, by + bh - base_r));
    p.add(Shape::convex_polygon(
        corpo.clone(),
        Color32::TRANSPARENT,
        Stroke::new(9.0, Color32::from_rgba_unmultiplied(76, 194, 255, 12)),
    ));
    p.add(Shape::convex_polygon(corpo, BODY_FILL, Stroke::new(1.6, BODY_STROKE)));

    // Costuras do corpo: divisão dos botões e linha central.
    p.line_segment([egui::pos2(bx + 4.0, costura_y), egui::pos2(bx + bw - 4.0, costura_y)], Stroke::new(1.2, SEAM));
    p.line_segment([egui::pos2(cx, by + 4.0), egui::pos2(cx, costura_y)], Stroke::new(1.2, SEAM));
    // Detalhe curvo na base, como no desenho da versão web.
    let mut detalhe = Vec::with_capacity(16);
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let x = bx + 38.0 + (bw - 76.0) * t;
        let y = by + bh - 78.0 + 8.0 * (std::f32::consts::PI * t).sin();
        detalhe.push(egui::pos2(x, y));
    }
    p.add(Shape::line(detalhe, Stroke::new(1.2, Color32::from_rgb(0x2C, 0x34, 0x3D))));

    let perfil = config.perfil(perfil_id);
    let tempo = ui.input(|inp| inp.time) as f32;

    // Botões laterais ficam atrás das zonas, colados à lateral esquerda.
    for (i, rect) in [(3usize, lateral4), (4usize, lateral5)] {
        let sel = i == selecionado;
        let hov = hover == Some(i);
        let (fill, stroke) = if sel {
            (ACCENT_DIM, Stroke::new(1.5, ACCENT))
        } else if hov {
            (CARD_HOVER, Stroke::new(1.0, ACCENT))
        } else {
            (CARD, Stroke::new(1.0, BORDER))
        };
        if sel {
            let pulso = 0.5 + 0.5 * (tempo * 3.2).sin();
            p.rect_stroke(
                rect.expand(3.0),
                CornerRadius::same(13),
                Stroke::new(1.5, Color32::from_rgba_unmultiplied(76, 194, 255, (60.0 + pulso * 110.0) as u8)),
                StrokeKind::Outside,
            );
        }
        p.rect_filled(rect, CornerRadius::same(10), fill);
        p.rect_stroke(rect, CornerRadius::same(10), stroke, StrokeKind::Inside);
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            if i == 3 { "4" } else { "5" },
            FontId::proportional(12.0),
            if sel { FG_STRONG } else { FG },
        );
    }

    // Contorno dos botões principais, seguindo a cúpula do mouse.
    let poligono_botao = |i: usize| -> Vec<egui::Pos2> {
        let mut pts = Vec::with_capacity(20);
        pts.push(egui::pos2(cx, by));
        if i == 0 {
            for k in 1..=12 {
                let ang = std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_2 * (k as f32 / 12.0);
                pts.push(egui::pos2(cx + topo_r * ang.cos(), by + topo_r - topo_r * ang.sin()));
            }
            pts.push(egui::pos2(bx, costura_y));
            pts.push(egui::pos2(cx, costura_y));
        } else {
            for k in 1..=12 {
                let ang = std::f32::consts::FRAC_PI_2 - std::f32::consts::FRAC_PI_2 * (k as f32 / 12.0);
                pts.push(egui::pos2(cx + topo_r * ang.cos(), by + topo_r - topo_r * ang.sin()));
            }
            pts.push(egui::pos2(bx + bw, costura_y));
            pts.push(egui::pos2(cx, costura_y));
        }
        pts
    };

    // Zonas dos botões principais e da roda.
    for (i, rect) in zonas {
        if i == 3 || i == 4 {
            continue;
        }
        let sel = i == selecionado;
        let hov = hover == Some(i);
        let (fill, stroke) = if sel {
            (Color32::from_rgba_unmultiplied(76, 194, 255, 52), Stroke::new(1.5, ACCENT))
        } else if hov {
            (
                Color32::from_rgba_unmultiplied(76, 194, 255, 26),
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(76, 194, 255, 150)),
            )
        } else {
            (Color32::TRANSPARENT, Stroke::NONE)
        };
        if i == 0 || i == 1 {
            let pts = poligono_botao(i);
            if sel {
                let pulso = 0.5 + 0.5 * (tempo * 3.2).sin();
                p.add(Shape::closed_line(
                    pts.clone(),
                    Stroke::new(4.0, Color32::from_rgba_unmultiplied(76, 194, 255, (28.0 + pulso * 54.0) as u8)),
                ));
            }
            if fill != Color32::TRANSPARENT {
                p.add(Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            }
            if stroke != Stroke::NONE {
                p.add(Shape::closed_line(pts, stroke));
            }
        } else {
            if i == 2 {
                let roda_base = Rect::from_min_size(egui::pos2(cx - 16.0, by + 20.0), egui::vec2(32.0, 88.0));
                p.rect_filled(roda_base, CornerRadius::same(16), WHEEL_FILL);
                p.rect_stroke(roda_base, CornerRadius::same(16), Stroke::new(1.2, WHEEL_STROKE), StrokeKind::Inside);
            }
            let raio = if i == 2 || i == 5 || i == 6 { 8 } else { 14 };
            if sel {
                let pulso = 0.5 + 0.5 * (tempo * 3.2).sin();
                p.rect_stroke(
                    rect.expand(2.0),
                    CornerRadius::same(raio + 2),
                    Stroke::new(1.5, Color32::from_rgba_unmultiplied(76, 194, 255, (60.0 + pulso * 110.0) as u8)),
                    StrokeKind::Outside,
                );
            }
            if fill != Color32::TRANSPARENT {
                p.rect_filled(rect, CornerRadius::same(raio), fill);
            }
            if stroke != Stroke::NONE {
                p.rect_stroke(rect, CornerRadius::same(raio), stroke, StrokeKind::Inside);
            }
        }
        let cor_n = if sel { FG_STRONG } else { Color32::from_rgb(0xC3, 0xCF, 0xDB) };
        let (rotulo, tamanho) = match i {
            0 => ("1", 13.0),
            1 => ("2", 13.0),
            2 => ("3", 12.0),
            5 => ("↑", 12.0),
            _ => ("↓", 12.0),
        };
        let pos = match i {
            0 => egui::pos2(bx + 36.0, by + 68.0),
            1 => egui::pos2(bx + bw - 36.0, by + 68.0),
            _ => rect.center(),
        };
        p.text(pos, Align2::CENTER_CENTER, rotulo, FontId::proportional(tamanho), cor_n);
    }

    // Legenda dos botões ao lado direito
    let x_legenda = 206.0;
    let mut y = 16.0;
    for (i, slot) in BUTTONS.iter().enumerate() {
        let sel = i == selecionado;
        let cor = if sel { ACCENT } else { MUTED };
        let curto = match slot.0 {
            "left" => "1 · Esquerdo",
            "right" => "2 · Direito",
            "middle" => "3 · Meio",
            "side" => "4 · Lateral",
            "extra" => "5 · Lateral",
            "wheel_up" => "↑ · Roda",
            _ => "↓ · Roda",
        };
        p.text(
            origem + egui::vec2(x_legenda, y),
            Align2::LEFT_TOP,
            curto,
            FontId::proportional(10.5),
            cor,
        );
        y += 15.0;
        let _ = slot;
    }

    // Frase do botão selecionado sob o desenho
    if let Some(perfil) = perfil {
        let slot = BUTTONS[selecionado].0;
        let resumo = perfil
            .mapa(camada)
            .get(slot)
            .map(|b| describe_short(&b.acao, config))
            .unwrap_or_else(|| "Sem ação".into());
        let (faixa, _) = ui.allocate_exact_size(egui::vec2(largura, 26.0), Sense::hover());
        ui.painter().rect_filled(faixa, CornerRadius::same(5), ACCENT_SOFT);
        ui.painter().text(
            faixa.center(),
            Align2::CENTER_CENTER,
            format!("{} · {}", BUTTONS[selecionado].2, resumo),
            FontId::proportional(11.0),
            ACCENT,
        );
    }

    if resp.clicked() {
        return hover.or_else(|| {
            resp.interact_pointer_pos()
                .and_then(|p| zonas_hit.iter().find(|(_, rect)| rect.contains(p)).map(|(i, _)| *i))
        });
    }
    None
}

/// Cartão escolhível usado em listas (botões, perfis, macros, passos).
pub fn cartao_lista(ui: &mut Ui, selecionado: bool, largura: f32, conteudo: impl FnOnce(&mut Ui)) -> egui::Response {
    let fundo = if selecionado { ACCENT_DIM } else { CARD };
    let borda = if selecionado { ACCENT } else { BORDER };
    let resp = egui::Frame::new()
        .fill(fundo)
        .stroke(Stroke::new(if selecionado { 1.5 } else { 1.0 }, borda))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(11, 8))
        .show(ui, |ui| {
            // `largura` é a largura externa pedida: desconta margens (11+11) e borda (2).
            ui.set_min_width((largura - 24.0).max(0.0));
            conteudo(ui);
        })
        .response;
    let resp = resp.interact(Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
    let t_down = ui.ctx().animate_bool_with_time(resp.id.with("down"), resp.is_pointer_button_down_on(), 0.08);
    if t > 0.01 && !selecionado {
        let a = (t * 130.0) as u8;
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::same(5),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(76, 194, 255, a)),
            StrokeKind::Inside,
        );
        ui.painter().rect_filled(
            resp.rect,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(76, 194, 255, (t * 14.0) as u8),
        );
    }
    if t_down > 0.01 {
        ui.painter().rect_filled(
            resp.rect,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(76, 194, 255, (t_down * 26.0) as u8),
        );
    }
    resp
}

/// Caixa de seleção simples (select) com rótulo acima.
pub fn seletor(
    ui: &mut Ui,
    id: &str,
    atual: &str,
    opcoes: &[(String, String)],
    largura: f32,
) -> Option<String> {
    let mut escolha = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(atual.to_string())
        .width(largura)
        .show_ui(ui, |ui| {
            for (valor, rotulo) in opcoes {
                if ui.selectable_label(atual == rotulo, rotulo).clicked() {
                    escolha = Some(valor.clone());
                }
            }
        });
    escolha
}

pub fn segmentado(ui: &mut Ui, opcoes: &[&str], atual: usize) -> Option<usize> {
    let mut escolha = None;
    ui.horizontal(|ui| {
        for (i, rotulo) in opcoes.iter().enumerate() {
            let ativo = i == atual;
            let btn = egui::Button::new(
                egui::RichText::new(*rotulo)
                    .color(if ativo { FG_STRONG } else { MUTED })
                    .size(12.5),
            )
            .fill(if ativo { ACCENT_DIM } else { CARD })
            .stroke(Stroke::new(1.0, if ativo { ACCENT } else { BORDER }))
            .corner_radius(CornerRadius::same(5));
            if ui.add(btn).clicked() && !ativo {
                escolha = Some(i);
            }
        }
    });
    escolha
}
