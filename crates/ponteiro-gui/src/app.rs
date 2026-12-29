use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, RichText, Stroke};
use ponteiro_core::storage::config_path;

use crate::state::{App, Deteccao, Pagina};
use crate::theme::*;

pub fn rodar() -> eframe::Result<()> {
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 860.0])
            .with_min_inner_size([360.0, 620.0])
            .with_title("Ponteiro — botões do mouse no Linux")
            .with_app_id("io.ponteiro.Ponteiro"),
        ..Default::default()
    };
    eframe::run_native(
        "Ponteiro",
        opcoes,
        Box::new(|cc| Ok(Box::new(App::novo(cc)) as Box<dyn eframe::App>)),
    )
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.animar(ctx);
        self.tick();
        self.capturar_teclas(ctx);
        if let Deteccao::Procurando { .. } = self.deteccao {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        if self.toast.is_some() || self.ultimo_status_check.elapsed().as_millis() < 1200 {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }

        let largura = ctx.screen_rect().width();
        let estreito = largura < 780.0;

        egui::TopBottomPanel::top("topo")
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(18, 12)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.barra_topo(ui, estreito);
                filete(ui);
            });

        if !estreito {
            egui::SidePanel::left("lateral")
                .resizable(false)
                .exact_width(214.0)
                .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(12, 14)))
                .show_separator_line(false)
                .show(ctx, |ui| self.barra_lateral(ui));
        }

        if estreito {
            egui::TopBottomPanel::bottom("rodape-nav")
                .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(6, 6)))
                .show_separator_line(false)
                .show(ctx, |ui| self.navegacao_inferior(ui));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(if estreito { 16 } else { 26 }, 14)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                    match self.pagina {
                        Pagina::Mesa => self.pagina_mesa(ui),
                        Pagina::Mapeamento => self.pagina_mapeamento(ui),
                        Pagina::Perfis => self.pagina_perfis(ui),
                        Pagina::Macros => self.pagina_macros(ui),
                        Pagina::Ajustes => self.pagina_ajustes(ui),
                    }
                    ui.add_space(40.0);
                });
            });

        self.mostrar_toast(ctx);
        self.mostrar_ripples(ctx);
    }
}

impl App {
    fn barra_topo(&mut self, ui: &mut egui::Ui, estreito: bool) {
        ui.horizontal(|ui| {
            let (ponto, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
            ui.painter().circle_filled(ponto.center(), 5.0, ACCENT);
            ui.label(RichText::new("Ponteiro").size(16.5).strong().color(FG_STRONG));
            if !estreito {
                ui.label(RichText::new("Mesa de Controle").size(12.0).color(FAINT));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if botao_primario(ui, "Detectar mouse").clicked() {
                    self.iniciar_deteccao();
                }
                if !estreito {
                    let (texto, cor) = self.estado_dispositivo();
                    pill(ui, &texto, cor);
                }
                if !estreito {
                    if self.status.is_some() {
                        pill(ui, "Serviço ativo", OK);
                    } else {
                        pill(ui, "Serviço parado", MUTED);
                    }
                }
            });
        });
    }

    pub(crate) fn estado_dispositivo(&self) -> (String, Color32) {
        if let Some(st) = &self.status {
            if let Some(nome) = &st.dispositivo {
                return (format!("{} · {} botões", nome, st.botoes), OK);
            }
        }
        match &self.deteccao {
            Deteccao::Conectado(m) => (format!("{} · {} botões", m.nome, m.botoes), OK),
            Deteccao::Procurando { .. } => ("Procurando dispositivos…".into(), WARN),
            Deteccao::Escolher(_) => ("Escolha um mouse".into(), WARN),
            Deteccao::Erro { .. } => ("Nenhum mouse detectado".into(), DANGER),
            Deteccao::Desconectado => ("Nenhum mouse selecionado".into(), MUTED),
        }
    }

    fn barra_lateral(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        label_pequeno(ui, "SEÇÕES");
        ui.add_space(2.0);
        for p in Pagina::TODAS {
            let ativo = self.pagina == p;
            let resp = egui::Frame::new()
                .fill(if ativo { ACCENT_DIM } else { Color32::TRANSPARENT })
                .stroke(Stroke::new(1.0, if ativo { ACCENT } else { Color32::TRANSPARENT }))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(egui::Margin::symmetric(11, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(RichText::new(p.rotulo()).size(13.5).strong().color(if ativo { FG_STRONG } else { FG }));
                        ui.label(RichText::new(p.descricao()).size(11.0).color(if ativo { ACCENT } else { MUTED }));
                    });
                })
                .response
                .interact(egui::Sense::click());
            if resp.hovered() && !ativo {
                ui.painter().rect_stroke(
                    resp.rect,
                    CornerRadius::same(5),
                    Stroke::new(1.0, BORDER),
                    egui::StrokeKind::Inside,
                );
            }
            if ativo {
                let faixa = egui::Rect::from_min_size(resp.rect.min, egui::vec2(3.0, resp.rect.height()));
                ui.painter().rect_filled(faixa, CornerRadius::same(2), ACCENT);
            }
            if resp.clicked() {
                self.pagina = p;
                self.confirmar_exclusao = None;
            }
            ui.add_space(2.0);
        }
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).size(11.0).color(FAINT));
            ui.label(RichText::new("evdev + uinput").size(11.0).color(FAINT));
            ui.label(RichText::new("Nobara · Linux").size(11.0).color(MUTED));
        });
    }

    fn navegacao_inferior(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 4.0 * 4.0) / 5.0;
            for p in Pagina::TODAS {
                let ativo = self.pagina == p;
                let texto = RichText::new(p.rotulo()).size(10.0).color(if ativo { FG_STRONG } else { MUTED });
                let btn = egui::Button::new(texto)
                    .fill(if ativo { ACCENT_DIM } else { Color32::TRANSPARENT })
                    .stroke(Stroke::new(1.0, if ativo { ACCENT } else { Color32::TRANSPARENT }))
                    .corner_radius(CornerRadius::same(5));
                if ui.add_sized(egui::vec2(w, 34.0), btn).clicked() {
                    self.pagina = p;
                }
            }
        });
    }

    fn mostrar_ripples(&self, ctx: &egui::Context) {
        if self.ripples.is_empty() {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("ripples")));
        for (pos, t0) in &self.ripples {
            let p = (((self.tempo - t0) / 0.6).clamp(0.0, 1.0)) as f32;
            let raio = 6.0 + p * 48.0;
            let alpha = ((1.0 - p) * 170.0) as u8;
            painter.circle_filled(*pos, raio, Color32::from_rgba_unmultiplied(76, 194, 255, (alpha / 5).max(1)));
            painter.circle_stroke(*pos, raio, Stroke::new(2.0, Color32::from_rgba_unmultiplied(76, 194, 255, alpha)));
        }
    }

    fn mostrar_toast(&self, ctx: &egui::Context) {
        let Some(t) = &self.toast else { return };
        let p = (((self.tempo - t.criado) / 0.22).clamp(0.0, 1.0)) as f32;
        let deslize = (1.0 - p) * 26.0;
        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -22.0 + deslize))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0, t.tom))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .shadow(egui::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    })
                    .show(ui, |ui| {
                        ui.label(RichText::new(&t.texto).size(13.0).color(FG_STRONG));
                    });
            });
    }

    pub fn rodape_config(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(format!("Configuração salva em {}", config_path().display()))
                .size(11.0)
                .color(FAINT)
                .font(FontId::monospace(11.0)),
        );
    }
}
