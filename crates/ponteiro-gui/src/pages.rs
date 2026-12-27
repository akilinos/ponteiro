use std::time::Instant;

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke};

use ponteiro_core::model::{
    behavior_label, builtin_label, describe_action, describe_binding, describe_short, Action, Behavior, Binding,
    MacroStep, Profile, BUILTINS,
};
use ponteiro_core::{chord_label, slot_label, BUTTONS};

use crate::state::{
    classes_de_texto, excluir_macro_e_desligar_botoes, normalizar_pausa, reindexar_captura_apos_mover, remover_passo,
    mover_passo, App, Captura, Deteccao, Pagina,
};
use crate::theme::*;
use crate::theme::subcard;
use crate::widgets;

fn card_titulo(ui: &mut egui::Ui, titulo: &str, sub: Option<&str>) -> egui::InnerResponse<()> {
    egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 0, bottom: 0 }).show(ui, |ui| {
        titulo_secao(ui, titulo, sub);
    })
}

impl App {
    pub fn pagina_mesa(&mut self, ui: &mut egui::Ui) {
        card_hero().show(ui, |ui| {
            ui.set_width(ui.available_width());
            brilho(ui, ui.max_rect(), ACCENT);
            ui.label(
                RichText::new("NOBARA · LINUX · WAYLAND E X11")
                    .size(11.0)
                    .strong()
                    .color(ACCENT)
                    .font(egui::FontId::monospace(11.0)),
            );
            ui.label(RichText::new("Cada botão do seu mouse, finalmente seu.").size(25.0).strong().color(FG_STRONG));
            ui.label(
                RichText::new("Reconhece o dispositivo ao conectar, mostra o mapa de botões e aplica perfis por aplicativo sem reiniciar nada.")
                    .size(13.5)
                    .color(MUTED),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if botao_primario(ui, "Detectar meu mouse").clicked() {
                    self.iniciar_deteccao();
                }
                let (texto, cor) = self.estado_dispositivo();
                pill(ui, &texto, cor);
            });
        });

        ui.add_space(14.0);

        match self.deteccao.clone() {
            Deteccao::Procurando { inicio } => {
                card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let t = inicio.elapsed().as_millis();
                    let atual = ((t / 500) as usize).min(2);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Procurando dispositivos…").size(15.5).strong().color(FG_STRONG));
                    });
                    let fracao = (t as f32 / 1500.0).clamp(0.0, 1.0);
                    let (barra, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(420.0), 5.0), egui::Sense::hover());
                    ui.painter().rect_filled(barra, CornerRadius::same(3), CARD);
                    let preenchida = egui::Rect::from_min_size(barra.min, egui::vec2(barra.width() * fracao, barra.height()));
                    ui.painter().rect_filled(preenchida, CornerRadius::same(3), ACCENT);
                    ui.painter().circle_filled(egui::pos2(barra.left() + barra.width() * fracao, barra.center().y), 4.5, FG_STRONG);
                    for (i, p) in ["Lendo /dev/input", "Identificando os botões", "Preparando o mapeamento"].iter().enumerate() {
                        ui.label(RichText::new(format!("{}. {}", i + 1, p)).size(12.5).color(if i <= atual { ACCENT } else { FAINT }));
                    }
                });
            }
            Deteccao::Erro { .. } | Deteccao::Desconectado => {
                card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    titulo_secao(
                        ui,
                        "Nenhum mouse compatível respondeu",
                        Some("Confira estes pontos e tente de novo:"),
                    );
                    for item in [
                        "Cabo USB conectado ou mouse sem fio ligado.",
                        "Seu usuário está no grupo “input” (comandos em Ajustes).",
                        "O mouse aparece em /dev/input.",
                    ] {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("–").color(MUTED));
                            ui.label(RichText::new(item).size(13.0).color(FG));
                        });
                    }
                    ui.add_space(6.0);
                    if botao_primario(ui, "Tentar novamente").clicked() {
                        self.iniciar_deteccao();
                    }
                });
            }
            Deteccao::Conectado(info) => {
                let perfil = self.perfil_ativo();
                let largura = ui.available_width();
                if largura > 760.0 {
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.columns(2, |cols| {
                            if let Some(i) = widgets::diagrama_mouse(&mut cols[0], self.botao_sel, &self.cfg, &perfil.id, 1) {
                                self.botao_sel = i;
                                self.perfil_edit = perfil.id.clone();
                                self.camada = 1;
                            }
                            let col = &mut cols[1];
                            ui_horizontal_dev(col, &info);
                            let mut ir: Option<usize> = None;
                            for (i, slot) in BUTTONS.iter().enumerate() {
                                let binding = perfil.camada1.get(slot.0).cloned().unwrap_or_default();
                                let resp = widgets::cartao_lista(col, self.botao_sel == i, col.available_width() - 8.0, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(slot.2).size(12.5).strong().color(if self.botao_sel == i { ACCENT } else { FG }));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(RichText::new(describe_short(&binding.acao, &self.cfg)).size(12.0).color(MUTED));
                                        });
                                    });
                                });
                                if resp.clicked() {
                                    ir = Some(i);
                                }
                            }
                            if let Some(i) = ir {
                                self.botao_sel = i;
                                self.camada = 1;
                                self.perfil_edit = perfil.id.clone();
                                self.pagina = Pagina::Mapeamento;
                            }
                        });
                    });
                } else {
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui_horizontal_dev(ui, &info);
                        if let Some(i) = widgets::diagrama_mouse(ui, self.botao_sel, &self.cfg, &perfil.id, 1) {
                            self.botao_sel = i;
                            self.perfil_edit = perfil.id.clone();
                            self.camada = 1;
                            self.pagina = Pagina::Mapeamento;
                        }
                    });
                }
                ui.add_space(14.0);
            }
        }

        // Perfis + simulador + serviço, em um cartão só
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, "Perfil ativo", Some("Clique em um perfil para trocar na hora."));
            ui.add_space(4.0);
            let mut ativar: Option<String> = None;
            ui.horizontal_wrapped(|ui| {
                for p in self.cfg.perfis.clone() {
                    let ativo = p.id == self.cfg.ajustes.perfil_ativo;
                    let btn = egui::Button::new(RichText::new(&p.nome).size(13.0).color(if ativo { FG_STRONG } else { FG }))
                        .fill(if ativo { ACCENT_DIM } else { CARD })
                        .stroke(Stroke::new(1.0, if ativo { ACCENT } else { BORDER }))
                        .corner_radius(CornerRadius::same(5));
                    if ui.add(btn).clicked() && !ativo {
                        ativar = Some(p.id.clone());
                    }
                }
            });
            if let Some(id) = ativar {
                self.trocar_perfil(&id, true);
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                label_pequeno(ui, "SIMULAR JANELA EM FOCO");
                let apps = apps_simulaveis();
                let atual_label = apps
                    .iter()
                    .find(|(c, _)| *c == self.simulador_app)
                    .map(|(_, l)| l.to_string())
                    .unwrap_or_else(|| "Escolha um aplicativo…".into());
                let opcoes: Vec<(String, String)> = apps.iter().map(|(c, l)| (c.to_string(), l.to_string())).collect();
                if let Some(escolha) = widgets::seletor(ui, "simulador-app", &atual_label, &opcoes, 160.0) {
                    self.simulador_app = escolha.clone();
                    let alvo = self
                        .cfg
                        .perfis
                        .iter()
                        .find(|p| p.automatico && p.classes.iter().any(|c| escolha.to_ascii_lowercase().contains(&c.to_ascii_lowercase())))
                        .map(|p| p.id.clone());
                    if let Some(id) = alvo {
                        self.trocar_perfil(&id, false);
                        if self.cfg.ajustes.avisar_perfil {
                            let nome = self.cfg.perfil(&id).map(|p| p.nome.clone()).unwrap_or_default();
                            self.avisar(format!("Perfil “{nome}” ativado para {escolha}."), ACCENT);
                        }
                    }
                }
            });
            ui.add_space(4.0);
            linha(ui);
            ui.horizontal_wrapped(|ui| {
                if self.status.is_some() {
                    pill(ui, "Serviço ativo", OK);
                } else {
                    pill(ui, "Serviço parado", MUTED);
                }
                if let Some(st) = &self.status {
                    ui.label(RichText::new(&st.modo_janela).size(12.0).color(MUTED));
                } else {
                    ui.label(RichText::new("Sem o serviço, os botões continuam com a função padrão.").size(12.5).color(MUTED));
                }
                if botao_suave(ui, "Ajustes do serviço").clicked() {
                    self.pagina = Pagina::Ajustes;
                }
            });
        });
    }

    pub fn pagina_mapeamento(&mut self, ui: &mut egui::Ui) {
        cabecalho_pagina(
            ui,
            "Mapeamento",
            "Escolha uma parte do mouse ou uma linha da lista e defina o que ela faz. As alterações são salvas na hora.",
        );

        // Seletores de perfil e camada
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let perfil_atual = self
                .cfg
                .perfil(&self.perfil_edit)
                .map(|p| p.nome.clone())
                .unwrap_or_else(|| "—".into());
            let opcoes: Vec<(String, String)> = self.cfg.perfis.iter().map(|p| (p.id.clone(), p.nome.clone())).collect();
            let camada_atual = self.camada;
            let mut escolha_perfil: Option<String> = None;
            let mut escolha_camada: Option<usize> = None;
            let mut bloco_perfil = |ui: &mut egui::Ui| {
                label_pequeno(ui, "PERFIL");
                escolha_perfil = widgets::seletor(ui, "map-perfil", &perfil_atual, &opcoes, 190.0);
            };
            let mut bloco_camada = |ui: &mut egui::Ui| {
                label_pequeno(ui, "CAMADA");
                escolha_camada = widgets::segmentado(ui, &["Camada 1", "Camada 2"], (camada_atual - 1) as usize);
                if camada_atual == 2 {
                    pill(ui, "Segunda função dos botões", WARN);
                }
            };
            if ui.available_width() < 640.0 {
                ui.horizontal_wrapped(|ui| bloco_perfil(ui));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| bloco_camada(ui));
            } else {
                ui.horizontal_wrapped(|ui| {
                    bloco_perfil(ui);
                    ui.add_space(10.0);
                    bloco_camada(ui);
                });
            }
            if let Some(id) = escolha_perfil {
                self.perfil_edit = id;
                self.camada = 1;
            }
            if let Some(i) = escolha_camada {
                self.camada = (i + 1) as u8;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Camada 1: uso normal. Camada 2: segunda função, ativada ao segurar o botão escolhido.")
                    .size(12.0)
                    .color(MUTED),
            );
        });

        ui.add_space(14.0);

        let largura = ui.available_width();
        let duas_colunas = largura > 860.0;
        if duas_colunas {
            ui.columns(2, |cols| {
                self.coluna_diagrama(&mut cols[0]);
                self.coluna_editor(&mut cols[1]);
            });
        } else {
            self.coluna_diagrama(ui);
            ui.add_space(12.0);
            self.coluna_editor(ui);
        }
    }

    fn coluna_diagrama(&mut self, ui: &mut egui::Ui) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(
                ui,
                "Mapa do dispositivo",
                Some(&format!(
                    "{} · camada {} · {} botões detectados",
                    self.cfg.perfil(&self.perfil_edit).map(|p| p.nome.clone()).unwrap_or_default(),
                    self.camada,
                    self.mouse_conectado().map(|m| m.botoes).unwrap_or(BUTTONS.len())
                )),
            );
            ui.add_space(4.0);
            let perfil_id = self.perfil_edit.clone();
            let camada = self.camada;
            if let Some(i) = widgets::diagrama_mouse(ui, self.botao_sel, &self.cfg, &perfil_id, camada) {
                self.botao_sel = i;
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new("Clique em um botão do desenho para editá-lo.")
                    .size(12.0)
                    .color(MUTED),
            );
            ui.add_space(8.0);
            label_pequeno(ui, "LISTA DE BOTÕES");
            let perfil = self.cfg.perfil(&perfil_id).cloned();
            let mut clicado: Option<usize> = None;
            for (i, slot) in BUTTONS.iter().enumerate() {
                let acao = perfil
                    .as_ref()
                    .and_then(|p| p.mapa(camada).get(slot.0).cloned())
                    .map(|b| b.acao)
                    .unwrap_or_default();
                let resp = widgets::cartao_lista(ui, self.botao_sel == i, ui.available_width() - 8.0, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&format!("{} · {}", slot.2, describe_short(&acao, &self.cfg)))
                                .size(12.5)
                                .color(if self.botao_sel == i { FG_STRONG } else { FG }),
                        );
                    });
                });
                if resp.clicked() {
                    clicado = Some(i);
                }
                ui.add_space(4.0);
            }
            if let Some(i) = clicado {
                self.botao_sel = i;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Código evdev é o nome técnico do botão no Linux.")
                    .size(11.5)
                    .color(FAINT),
            );
            let code = BUTTONS[self.botao_sel].3;
            if code != 0 {
                ui.label(
                    RichText::new(format!("Selecionado: {} · código evdev {} ({})", slot_label(BUTTONS[self.botao_sel].0), code, evdev_nome(code)))
                        .size(11.5)
                        .color(MUTED)
                        .font(egui::FontId::monospace(11.5)),
                );
            }
        });
    }

    fn coluna_editor(&mut self, ui: &mut egui::Ui) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let slot = BUTTONS[self.botao_sel];
            let mut binding = self.binding_atual();
            let mut mudou = false;

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Editando {}", slot.1)).size(16.0).strong().color(FG_STRONG));
                pill(ui, &format!("Camada {}", self.camada), ACCENT);
            });
            ui.label(RichText::new("Escolha a ação e confira o resultado no resumo.").size(12.0).color(MUTED));
            ui.add_space(8.0);

            label_pequeno(ui, "AÇÃO DO BOTÃO");
            let atual_chave = chave_da_acao(&binding.acao);
            let grupos = catalogo_acoes();
            let atual_rotulo = grupos
                .iter()
                .find(|(k, _, _)| *k == atual_chave)
                .map(|(_, g, l)| format!("{g} · {l}"))
                .unwrap_or_else(|| "Escolha uma ação".into());
            let mut escolha: Option<(String, String, String)> = None;
            egui::ComboBox::from_id_salt("acao-do-botao")
                .selected_text(atual_rotulo)
                .width(ui.available_width().min(360.0))
                .show_ui(ui, |ui| {
                    let mut grupo_atual = "";
                    for (chave, grupo, rotulo) in &grupos {
                        if *grupo != grupo_atual {
                            grupo_atual = grupo;
                            ui.add_space(4.0);
                            ui.label(RichText::new(*grupo).size(11.0).strong().color(ACCENT));
                        }
                        if ui.selectable_label(*chave == atual_chave, *rotulo).clicked() {
                            escolha = Some((chave.to_string(), grupo.to_string(), rotulo.to_string()));
                        }
                    }
                });
            if let Some((chave, _g, _r)) = escolha {
                if chave != atual_chave {
                    binding.acao = acao_padrao(&chave, &self.cfg, &slot.0);
                    mudou = true;
                }
            }
            ui.add_space(6.0);

            // Parâmetros específicos
            let mut novo: Option<(Action, Option<Behavior>)> = None;
            match &binding.acao {
                Action::None => {
                    ui.label(RichText::new("O botão fica sem função: nada acontece ao clicar nele.").size(12.5).color(MUTED));
                }
                Action::Click { .. } => {
                    let mut duplo = matches!(binding.acao, Action::Click { duplo: true, .. });
                    let mut botao = match &binding.acao {
                        Action::Click { botao, .. } => botao.clone(),
                        _ => "left".into(),
                    };
                    label_pequeno(ui, "QUAL CLIQUE");
                    let opcoes = [
                        ("left", "Botão esquerdo"),
                        ("right", "Botão direito"),
                        ("middle", "Botão do meio"),
                        ("side", "Botão lateral 4"),
                        ("extra", "Botão lateral 5"),
                    ];
                    let rot = opcoes.iter().find(|(v, _)| *v == botao).map(|(_, l)| *l).unwrap_or("Botão esquerdo");
                    if let Some(e) = widgets::seletor(ui, "click-botao", rot, &opcoes.iter().map(|(v, l)| (v.to_string(), l.to_string())).collect::<Vec<_>>(), 190.0) {
                        botao = e;
                        novo = Some((Action::Click { botao: botao.clone(), duplo }, None));
                    }
                    if ui.checkbox(&mut duplo, RichText::new("Dar dois cliques seguidos").size(12.5)).changed() {
                        novo = Some((Action::Click { botao: botao.clone(), duplo }, None));
                    }
                }
                Action::Scroll { .. } => {
                    let (mut dy, mut dx) = match &binding.acao {
                        Action::Scroll { dy, dx } => (*dy, *dx),
                        _ => (1, 0),
                    };
                    label_pequeno(ui, "DIREÇÃO");
                    ui.horizontal_wrapped(|ui| {
                        for (v, r) in [(1i8, "Cima"), (-1, "Baixo"), (0, "Nenhum")] {
                            if ui.selectable_label(dy == v, r).clicked() {
                                dy = v;
                                novo = Some((Action::Scroll { dy, dx }, None));
                            }
                        }
                        ui.add_space(8.0);
                        for (v, r) in [(1i8, "Direita"), (-1, "Esquerda"), (0, "Nenhum")] {
                            if ui.selectable_label(dx == v, r).clicked() {
                                dx = v;
                                novo = Some((Action::Scroll { dy, dx }, None));
                            }
                        }
                    });
                }
                Action::Shortcut { teclas } => {
                    let teclas = teclas.clone();
                    label_pequeno(ui, "COMBINAÇÃO DE TECLAS");
                    ui.horizontal_wrapped(|ui| {
                        if teclas.is_empty() {
                            pill(ui, "Nenhuma tecla capturada", WARN);
                        } else {
                            for t in &teclas {
                                pill(ui, &ponteiro_core::key_label(t), ACCENT);
                            }
                        }
                    });
                    ui.add_space(4.0);
                    let capturando = self.captura == Captura::AtalhoBotao;
                    let rotulo = if capturando { "Cancelar captura (Esc)" } else if teclas.is_empty() { "Capturar atalho" } else { "Recapturar atalho" };
                    if botao_suave(ui, rotulo).clicked() {
                        self.captura = if capturando { Captura::Nenhuma } else { Captura::AtalhoBotao };
                    }
                    if capturando {
                        ui.label(RichText::new("Pressione a combinação agora… (ex.: Ctrl + Alt + K). Esc cancela.").size(12.5).color(ACCENT));
                    } else {
                        ui.label(RichText::new("Clique em Capturar e pressione a combinação. Esc cancela.").size(12.0).color(MUTED));
                    }
                }
                Action::Text { texto } => {
                    let mut t = texto.clone();
                    label_pequeno(ui, "TEXTO QUE SERÁ DIGITADO");
                    if ui.add(egui::TextEdit::multiline(&mut t).desired_rows(3).desired_width(ui.available_width().min(360.0))).changed() {
                        novo = Some((Action::Text { texto: t }, None));
                    }
                    ui.label(RichText::new("Letras, números e pontuação do teclado americano (A–Z, 0–9, acentos como ! ? : ; e sinais). Acentos portugueses não são digitados.").size(11.5).color(FAINT));
                }
                Action::Builtin { acao } => {
                    let acao = acao.clone();
                    label_pequeno(ui, "ATALHO PRONTO");
                    let rot = builtin_label(&acao);
                    let opcoes: Vec<(String, String)> = BUILTINS.iter().map(|(v, l)| (v.to_string(), l.to_string())).collect();
                    if let Some(e) = widgets::seletor(ui, "builtin-acao", rot, &opcoes, 260.0) {
                        novo = Some((Action::Builtin { acao: e }, None));
                    }
                    ui.label(RichText::new("Funciona em qualquer aplicativo.").size(12.0).color(MUTED));
                }
                Action::Macro { macro_id } => {
                    let id = macro_id.clone();
                    label_pequeno(ui, "MACRO");
                    let rot = self.cfg.macro_nome(&id).unwrap_or("Escolha uma macro").to_string();
                    let opcoes: Vec<(String, String)> = self.cfg.macros.iter().map(|m| (m.id.clone(), m.nome.clone())).collect();
                    if let Some(e) = widgets::seletor(ui, "macro-escolha", &rot, &opcoes, 240.0) {
                        novo = Some((Action::Macro { macro_id: e }, None));
                    }
                    ui.label(RichText::new("Sequência de passos editada em Macros.").size(12.0).color(MUTED));
                }
                Action::Command { comando } => {
                    let mut c = comando.clone();
                    label_pequeno(ui, "COMANDO DO SISTEMA");
                    if ui.add(egui::TextEdit::singleline(&mut c).hint_text("Ex.: xdg-open https://nobara.com.br").desired_width(ui.available_width().min(360.0))).changed() {
                        novo = Some((Action::Command { comando: c }, None));
                    }
                    ui.label(RichText::new("Executado com “sh -c” no seu usuário. Use com comandos que você conhece.").size(11.5).color(FAINT));
                }
                Action::Open { alvo } => {
                    let mut a = alvo.clone();
                    label_pequeno(ui, "SITE OU ARQUIVO");
                    if ui.add(egui::TextEdit::singleline(&mut a).hint_text("Ex.: https://nobara.com.br ou ~/Documentos").desired_width(ui.available_width().min(360.0))).changed() {
                        novo = Some((Action::Open { alvo: a }, None));
                    }
                    ui.label(RichText::new("Abre com o aplicativo padrão do sistema (xdg-open).").size(12.0).color(MUTED));
                }
                Action::Layer2Hold => {
                    ui.label(RichText::new("Enquanto este botão ficar pressionado, os outros botões usam as ações da camada 2. Ao soltar, volta para a camada 1.").size(12.5).color(MUTED));
                    ui.label(RichText::new("Dica: deixe este botão em um botão lateral para alcançar funções extras sem soltar o mouse.").size(12.0).color(FAINT));
                }
            }
            if let Some((acao, _behavior)) = novo {
                binding.acao = acao;
                mudou = true;
            }
            if mudou {
                self.definir_binding(binding.clone());
            }

            ui.add_space(4.0);
            linha(ui);
            label_pequeno(ui, "COMPORTAMENTO");
            if let Some(i) = widgets::segmentado(ui, &["Uma vez", "Repetir", "Alternar"], match binding.comportamento { Behavior::Once => 0, Behavior::Repeat => 1, Behavior::Toggle => 2 }) {
                binding.comportamento = match i {
                    0 => Behavior::Once,
                    1 => Behavior::Repeat,
                    _ => Behavior::Toggle,
                };
                self.definir_binding(binding.clone());
            }
            ui.label(RichText::new(behavior_label(binding.comportamento)).size(12.0).color(MUTED));
            if binding.comportamento != Behavior::Once && !matches!(binding.acao, Action::Shortcut { .. } | Action::Builtin { .. } | Action::Click { .. } | Action::Scroll { .. }) {
                ui.label(RichText::new("“Repetir” e “Alternar” fazem sentido para atalhos, cliques e rolagem.").size(11.5).color(WARN));
            }

            ui.add_space(6.0);
            linha(ui);
            label_pequeno(ui, "RESUMO");
            let nome = self.cfg.perfil(&self.perfil_edit).map(|p| p.nome.clone()).unwrap_or_default();
            ui.label(RichText::new(describe_binding(&nome, self.camada, slot.0, &binding, &self.cfg)).size(13.0).color(FG_STRONG));

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if botao_suave(ui, "Restaurar padrões deste perfil").clicked() {
                    self.cfg.restaurar_padroes_perfil(&self.perfil_edit);
                    self.salvar();
                    self.avisar("Perfil restaurado aos padrões.", ACCENT);
                }
                if botao_suave(ui, "Ir para Perfis").clicked() {
                    self.pagina = Pagina::Perfis;
                }
            });
        });
    }

    pub fn pagina_perfis(&mut self, ui: &mut egui::Ui) {
        cabecalho_pagina(
            ui,
            "Perfis",
            "Um conjunto de ações para cada contexto. Quando um aplicativo vinculado fica em foco, o perfil entra no lugar automaticamente.",
        );

        let mut selecionar: Option<String> = None;
        let mut excluir: Option<String> = None;
        let mut duplicar: Option<String> = None;
        let mut ativar: Option<String> = None;
        let mut novo_perfil = false;

        let duas = ui.available_width() > 860.0;
        if duas {
            ui.columns(2, |cols| {
                self.lista_perfis(&mut cols[0], &mut selecionar, &mut excluir, &mut ativar, &mut novo_perfil);
                self.editor_perfil(&mut cols[1], &mut duplicar);
            });
        } else {
            self.lista_perfis(ui, &mut selecionar, &mut excluir, &mut ativar, &mut novo_perfil);
            ui.add_space(12.0);
            self.editor_perfil(ui, &mut duplicar);
        }

        if let Some(id) = selecionar {
            self.perfil_edit = id;
            self.confirmar_exclusao = None;
        }
        if let Some(id) = ativar {
            self.perfil_edit = id.clone();
            self.trocar_perfil(&id, true);
        }
        if novo_perfil {
            let id = self.novo_id("perfil");
            let n = self.cfg.perfis.len() + 1;
            let padrao = self.cfg.perfis.first().cloned();
            let mut p = Profile {
                id: id.clone(),
                nome: format!("Novo perfil {n}"),
                descricao: "Conjunto próprio de ações.".into(),
                classes: Vec::new(),
                automatico: true,
                camada1: Default::default(),
                camada2: Default::default(),
            };
            if let Some(base) = padrao {
                p.camada1 = base.camada1;
                p.camada2 = base.camada2;
            }
            self.cfg.perfis.push(p);
            self.perfil_edit = id;
            self.salvar();
            self.avisar("Novo perfil criado. Dê um nome e vincule os aplicativos.", ACCENT);
        }
        if let Some(id) = duplicar {
            if let Some(orig) = self.cfg.perfil(&id).cloned() {
                let novo_id = self.novo_id("perfil");
                let mut copia = orig;
                copia.id = novo_id.clone();
                copia.nome = format!("{} (cópia)", copia.nome);
                copia.classes.clear();
                self.cfg.perfis.push(copia);
                self.perfil_edit = novo_id;
                self.salvar();
                self.avisar("Perfil duplicado.", ACCENT);
            }
        }
        if let Some(id) = excluir {
            if self.cfg.perfis.len() > 1 && self.confirmar_exclusao.as_deref() == Some(id.as_str()) {
                self.cfg.perfis.retain(|p| p.id != id);
                if self.cfg.ajustes.perfil_ativo == id {
                    self.cfg.ajustes.perfil_ativo = self.cfg.perfis[0].id.clone();
                }
                if self.perfil_edit == id {
                    self.perfil_edit = self.cfg.perfis[0].id.clone();
                }
                self.confirmar_exclusao = None;
                self.salvar();
                self.avisar("Perfil excluído.", ACCENT);
            } else {
                self.confirmar_exclusao = Some(id);
            }
        }
    }

    fn lista_perfis(
        &mut self,
        ui: &mut egui::Ui,
        selecionar: &mut Option<String>,
        excluir: &mut Option<String>,
        ativar: &mut Option<String>,
        novo: &mut bool,
    ) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                titulo_secao(ui, "Seus perfis", Some("Clique para editar"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if botao_primario(ui, "Novo perfil").clicked() {
                        *novo = true;
                    }
                });
            });
            ui.add_space(6.0);
            for p in self.cfg.perfis.clone() {
                let sel = p.id == self.perfil_edit;
                let ativo = p.id == self.cfg.ajustes.perfil_ativo;
                let resp = widgets::cartao_lista(ui, sel, ui.available_width() - 8.0, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&p.nome).size(13.5).strong().color(if sel { FG_STRONG } else { FG }));
                        if ativo {
                            pill(ui, "Ativo", OK);
                        }
                    });
                    ui.label(
                        RichText::new(if p.classes.is_empty() {
                            "Sem vínculo: usado só quando você ativar".to_string()
                        } else {
                            p.classes.join(" · ")
                        })
                        .size(11.5)
                        .color(MUTED),
                    );
                });
                if resp.clicked() {
                    *selecionar = Some(p.id.clone());
                }
                ui.horizontal(|ui| {
                    if !ativo && ui.link(RichText::new("Ativar agora").size(12.0).color(ACCENT)).clicked() {
                        *ativar = Some(p.id.clone());
                    }
                    if p.id != "desktop" && self.cfg.perfis.len() > 1 {
                        if self.confirmar_exclusao.as_deref() == Some(p.id.as_str()) {
                            if ui.link(RichText::new("Confirmar exclusão").size(12.0).color(DANGER)).clicked() {
                                *excluir = Some(p.id.clone());
                            }
                            if ui.link(RichText::new("Cancelar").size(12.0).color(MUTED)).clicked() {
                                self.confirmar_exclusao = None;
                            }
                        } else if ui.link(RichText::new("Excluir").size(12.0).color(MUTED)).clicked() {
                            self.confirmar_exclusao = Some(p.id.clone());
                        }
                    }
                });
                ui.add_space(6.0);
            }
        });
    }

    fn editor_perfil(&mut self, ui: &mut egui::Ui, duplicar: &mut Option<String>) {
        let Some(p) = self.cfg.perfil(&self.perfil_edit).cloned() else {
            card().show(ui, |ui| {
                ui.label(RichText::new("Selecione um perfil.").color(MUTED));
            });
            return;
        };
        let mut mudou = false;
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &format!("Editar perfil “{}”", p.nome), None);
            ui.add_space(8.0);
            label_pequeno(ui, "NOME");
            let mut nome = p.nome.clone();
            if ui.add(egui::TextEdit::singleline(&mut nome).desired_width(ui.available_width().min(360.0))).changed() {
                if let Some(alvo) = self.cfg.perfil_mut(&p.id) {
                    alvo.nome = nome;
                }
                mudou = true;
            }
            label_pequeno(ui, "DESCRIÇÃO");
            let mut desc = p.descricao.clone();
            if ui.add(egui::TextEdit::singleline(&mut desc).desired_width(ui.available_width().min(360.0))).changed() {
                if let Some(alvo) = self.cfg.perfil_mut(&p.id) {
                    alvo.descricao = desc;
                }
                mudou = true;
            }

            ui.add_space(6.0);
            label_pequeno(ui, "CLASSES DE JANELA (WM_CLASS)");
            ui.horizontal_wrapped(|ui| {
                if p.classes.is_empty() {
                    ui.label(RichText::new("Nenhuma classe vinculada.").size(12.0).color(FAINT));
                }
                for c in &p.classes {
                    pill(ui, &format!("{c}  ×"), ACCENT);
                }
            });
            ui.label(RichText::new("Nomes internos dos apps (ex.: firefox, krita), separados por vírgula.").size(11.5).color(FAINT));
            let texto_em_edicao = self
                .classes_edit
                .as_ref()
                .filter(|(id, _)| *id == p.id)
                .map(|(_, t)| t.clone());
            let mut texto_classes = texto_em_edicao.unwrap_or_else(|| p.classes.join(", "));
            let resp_classes = ui.add(
                egui::TextEdit::singleline(&mut texto_classes)
                    .hint_text("Ex.: firefox, google-chrome")
                    .desired_width(ui.available_width().min(360.0)),
            );
            if resp_classes.changed() {
                self.classes_edit = Some((p.id.clone(), texto_classes));
            }
            if resp_classes.lost_focus() {
                if let Some((id, texto)) = self.classes_edit.take() {
                    if let Some(alvo) = self.cfg.perfil_mut(&id) {
                        alvo.classes = classes_de_texto(&texto);
                    }
                    mudou = true;
                }
            }

            ui.add_space(6.0);
            let mut auto = p.automatico;
            if ui.checkbox(&mut auto, RichText::new("Ativar automaticamente quando este aplicativo estiver em foco").size(12.5)).changed() {
                if let Some(alvo) = self.cfg.perfil_mut(&p.id) {
                    alvo.automatico = auto;
                }
                mudou = true;
            }
            ui.label(RichText::new("Automático via X11; em Wayland puro use “Ativar agora”.").size(11.5).color(FAINT));

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if botao_suave(ui, "Abrir mapeamento").clicked() {
                    self.pagina = Pagina::Mapeamento;
                }
                if botao_suave(ui, "Duplicar").clicked() {
                    *duplicar = Some(p.id.clone());
                }
            });
        });
        if mudou {
            self.salvar();
        }

        ui.add_space(12.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, "Resumo do perfil", Some(&format!("{}/{} ações na camada 1 e {} na camada 2.", p.camada1.len(), BUTTONS.len(), p.camada2.len())));
            ui.add_space(6.0);
            for slot in BUTTONS {
                if let Some(b) = p.camada1.get(slot.0) {
                    ui.label(
                        RichText::new(format!("{}: {}", slot.1, describe_action(&b.acao, &self.cfg)))
                            .size(12.5)
                            .color(FG),
                    );
                }
            }
        });
    }

    pub fn pagina_macros(&mut self, ui: &mut egui::Ui) {
        cabecalho_pagina(
            ui,
            "Macros",
            "Sequências de teclas, textos, pausas e cliques que podem ser colocadas em qualquer botão.",
        );
        let mut selecionar: Option<String> = None;
        let mut nova = false;
        let duas = ui.available_width() > 860.0;
        if duas {
            ui.columns(2, |cols| {
                self.lista_macros(&mut cols[0], &mut selecionar, &mut nova);
                self.editor_macro(&mut cols[1]);
            });
        } else {
            self.lista_macros(ui, &mut selecionar, &mut nova);
            ui.add_space(12.0);
            self.editor_macro(ui);
        }
        if let Some(id) = selecionar {
            self.macro_sel = Some(id);
            self.captura = Captura::Nenhuma;
            self.confirmar_exclusao = None;
        }
        if nova {
            self.nova_macro();
        }
    }

    fn lista_macros(&mut self, ui: &mut egui::Ui, selecionar: &mut Option<String>, nova: &mut bool) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                titulo_secao(ui, "Biblioteca", Some("Clique para editar"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if botao_primario(ui, "Nova macro").clicked() {
                        *nova = true;
                    }
                });
            });
            ui.add_space(6.0);
            for m in self.cfg.macros.clone() {
                let sel = self.macro_sel.as_deref() == Some(m.id.as_str());
                let resp = widgets::cartao_lista(ui, sel, ui.available_width() - 8.0, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&m.nome).size(13.5).strong().color(if sel { FG_STRONG } else { FG }));
                        pill(ui, &format!("{} passos", m.passos.len()), ACCENT);
                    });
                    ui.label(RichText::new(descrever_passos(&m.passos)).size(11.5).color(MUTED));
                });
                if resp.clicked() {
                    *selecionar = Some(m.id.clone());
                }
                ui.add_space(6.0);
            }
            if self.cfg.macros.is_empty() {
                ui.label(RichText::new("Nenhuma macro ainda. Clique em “Nova macro” para começar.").size(12.5).color(MUTED));
            }
        });
    }

    fn editor_macro(&mut self, ui: &mut egui::Ui) {
        let Some(m) = self.macro_atual().cloned() else {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                titulo_secao(ui, "Editor de macro", None);
                ui.label(RichText::new("Selecione uma macro na biblioteca ou crie uma nova.").size(12.5).color(MUTED));
            });
            return;
        };
        let mut mudou = false;
        let mut pedir_captura: Option<usize> = None;
        let mut mover: Option<(usize, isize)> = None;
        let mut remover: Option<usize> = None;
        let mut excluir_macro = false;
        let mut duplicar = false;

        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Editor de macro").size(16.0).strong().color(FG_STRONG));
                pill(ui, &format!("{} passos", m.passos.len()), ACCENT);
            });
            label_pequeno(ui, "NOME");
            let mut nome = m.nome.clone();
            if ui.add(egui::TextEdit::singleline(&mut nome).desired_width(ui.available_width().min(360.0))).changed() {
                if let Some(alvo) = self.cfg.macros.iter_mut().find(|x| x.id == m.id) {
                    alvo.nome = nome;
                }
                mudou = true;
            }
            ui.add_space(8.0);
            label_pequeno(ui, "PASSOS (NA ORDEM EM QUE ACONTECEM)");
            if m.passos.is_empty() {
                subcard().show(ui, |ui| {
                    ui.set_width(ui.available_width() - 4.0);
                    ui.label(RichText::new("Nenhum passo ainda. Escolha abaixo o que a macro deve fazer.").size(12.5).color(MUTED));
                });
            }
            for (i, passo) in m.passos.iter().enumerate() {
                subcard().show(ui, |ui| {
                    ui.set_width(ui.available_width() - 4.0);
                    ui.horizontal_wrapped(|ui| {
                        pill(ui, &format!("{}", i + 1), ACCENT);
                        match passo {
                            MacroStep::Key { teclas } => {
                                ui.label(RichText::new("Tecla").size(12.5).strong().color(FG_STRONG));
                                if teclas.is_empty() {
                                    pill(ui, "Nenhuma tecla capturada", WARN);
                                } else {
                                    pill(ui, &chord_label(teclas), ACCENT);
                                }
                            }
                            MacroStep::Text { .. } => {
                                ui.label(RichText::new("Texto").size(12.5).strong().color(FG_STRONG));
                            }
                            MacroStep::Delay { ms } => {
                                ui.label(RichText::new("Pausa").size(12.5).strong().color(FG_STRONG));
                                ui.label(RichText::new(format!("{ms} ms")).size(12.5).color(FG));
                            }
                            MacroStep::Click { botao } => {
                                ui.label(RichText::new("Clique").size(12.5).strong().color(FG_STRONG));
                                ui.label(RichText::new(ponteiro_core::click_label(botao)).size(12.5).color(FG));
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("×").on_hover_text("Remover passo").clicked() {
                                remover = Some(i);
                            }
                            if i + 1 < m.passos.len() && ui.small_button("↓").on_hover_text("Mover para baixo").clicked() {
                                mover = Some((i, 1));
                            }
                            if i > 0 && ui.small_button("↑").on_hover_text("Mover para cima").clicked() {
                                mover = Some((i, -1));
                            }
                        });
                    });
                    match passo {
                        MacroStep::Key { teclas } => {
                            ui.horizontal_wrapped(|ui| {
                                let capturando = self.captura == Captura::AtalhoPasso(i);
                                let rotulo = if capturando {
                                    format!("Cancelar captura do passo {} (Esc)", i + 1)
                                } else if teclas.is_empty() {
                                    format!("Capturar tecla do passo {}", i + 1)
                                } else {
                                    format!("Recapturar tecla do passo {}", i + 1)
                                };
                                if botao_suave(ui, &rotulo).clicked() {
                                    pedir_captura = Some(i);
                                }
                                if capturando {
                                    ui.label(RichText::new("Pressione a tecla ou combinação agora…").size(12.0).color(ACCENT));
                                }
                            });
                        }
                        MacroStep::Text { texto } => {
                            let mut t = texto.clone();
                            if ui.add(egui::TextEdit::multiline(&mut t).desired_rows(2).desired_width(ui.available_width().min(340.0))).changed() {
                                if let Some(alvo) = self.cfg.macros.iter_mut().find(|x| x.id == m.id) {
                                    if let Some(MacroStep::Text { texto }) = alvo.passos.get_mut(i) {
                                        *texto = t;
                                    }
                                }
                                mudou = true;
                            }
                        }
                        MacroStep::Delay { ms: ms_atual } => {
                            let em_edicao = self
                                .passo_ms_edit
                                .as_ref()
                                .filter(|(id, j, _)| *id == m.id && *j == i)
                                .map(|(_, _, v)| v.clone());
                            let mut valor = em_edicao.unwrap_or_else(|| ms_atual.to_string());
                            ui.horizontal(|ui| {
                                label_pequeno(ui, "DURAÇÃO (MS)");
                                if ui.add(egui::TextEdit::singleline(&mut valor).desired_width(70.0)).changed() {
                                    self.passo_ms_edit = Some((m.id.clone(), i, valor.clone()));
                                    self.passo_ms_erro = None;
                                }
                                if botao_suave(ui, "Aplicar").clicked() {
                                    match normalizar_pausa(&valor) {
                                        Ok(ms) => {
                                            if let Some(alvo) = self.cfg.macros.iter_mut().find(|x| x.id == m.id) {
                                                if let Some(MacroStep::Delay { ms: atual }) = alvo.passos.get_mut(i) {
                                                    *atual = ms;
                                                }
                                            }
                                            self.passo_ms_edit = None;
                                            self.passo_ms_erro = None;
                                            mudou = true;
                                        }
                                        Err(e) => {
                                            self.passo_ms_erro = Some((m.id.clone(), i, e));
                                        }
                                    }
                                }
                            });
                            if let Some((id, j, e)) = &self.passo_ms_erro {
                                if *id == m.id && *j == i {
                                    ui.label(RichText::new(e).size(12.0).color(DANGER));
                                }
                            }
                        }
                        MacroStep::Click { .. } => {}
                    }
                });
                ui.add_space(5.0);
            }

            ui.add_space(6.0);
            label_pequeno(ui, "ADICIONAR PASSO");
            ui.horizontal_wrapped(|ui| {
                if botao_suave(ui, "+ Tecla").clicked() {
                    if let Some(alvo) = self.cfg.macros.iter_mut().find(|x| x.id == m.id) {
                        alvo.passos.push(MacroStep::Key { teclas: vec!["enter".into()] });
                    }
                    mudou = true;
                }
                if botao_suave(ui, "+ Texto").clicked() {
                    if let Some(alvo) = self.cfg.macros.iter_mut().find(|x| x.id == m.id) {
                        alvo.passos.push(MacroStep::Text { texto: String::new() });
                    }
                    mudou = true;
                }
                if botao_suave(ui, "+ Pausa").clicked() {
                    let ms = normalizar_pausa(&self.passo_ms).unwrap_or(120);
                    if let Some(alvo) = self.cfg.macros.iter_mut().find(|x| x.id == m.id) {
                        alvo.passos.push(MacroStep::Delay { ms });
                    }
                    mudou = true;
                }
                if botao_suave(ui, "+ Clique").clicked() {
                    if let Some(alvo) = self.cfg.macros.iter_mut().find(|x| x.id == m.id) {
                        alvo.passos.push(MacroStep::Click { botao: "left".into() });
                    }
                    mudou = true;
                }
            });

            ui.add_space(8.0);
            linha(ui);
            let usos = usos_da_macro(&self.cfg, &m.id);
            label_pequeno(ui, "ONDE ESTA MACRO É USADA");
            if usos.is_empty() {
                ui.label(RichText::new("Nenhum botão usa esta macro ainda. Vá em Mapeamento e escolha a ação “Macro”.").size(12.5).color(MUTED));
            } else {
                let mut abrir: Option<(String, usize)> = None;
                for (perfil_id, perfil_nome, slot_idx, camada) in usos {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{perfil_nome} › camada {camada} › {}", BUTTONS[slot_idx].1)).size(12.5).color(FG));
                        if ui.link(RichText::new("Abrir no mapeamento").size(12.0).color(ACCENT)).clicked() {
                            abrir = Some((perfil_id.clone(), slot_idx));
                            self.camada = camada;
                        }
                    });
                }
                if let Some((perfil_id, slot_idx)) = abrir {
                    self.perfil_edit = perfil_id;
                    self.botao_sel = slot_idx;
                    self.pagina = Pagina::Mapeamento;
                }
            }

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if botao_suave(ui, "Duplicar macro").clicked() {
                    duplicar = true;
                }
                if self.confirmar_exclusao.as_deref() == Some(m.id.as_str()) {
                    if botao_perigo(ui, "Confirmar exclusão").clicked() {
                        excluir_macro = true;
                    }
                    if botao_suave(ui, "Cancelar").clicked() {
                        self.confirmar_exclusao = None;
                    }
                } else if botao_perigo(ui, "Excluir macro").clicked() {
                    self.confirmar_exclusao = Some(m.id.clone());
                }
            });
            if self.confirmar_exclusao.as_deref() == Some(m.id.as_str()) {
                ui.label(RichText::new("Excluir remove a macro e desliga os botões que a usavam.").size(11.5).color(WARN));
            }
        });

        if let Some(i) = pedir_captura {
            self.captura = if self.captura == Captura::AtalhoPasso(i) {
                Captura::Nenhuma
            } else {
                Captura::AtalhoPasso(i)
            };
        }
        if let Some((i, dir)) = mover {
            if let Some(alvo) = self.cfg.macros.iter_mut().find(|x| x.id == m.id) {
                if let Some((de, para)) = mover_passo(&mut alvo.passos, i, dir) {
                    self.captura = reindexar_captura_apos_mover(self.captura.clone(), de, para);
                }
            }
            mudou = true;
        }
        if let Some(i) = remover {
            if let Some(alvo) = self.cfg.macros.iter_mut().find(|x| x.id == m.id) {
                remover_passo(&mut alvo.passos, i);
            }
            self.captura = Captura::Nenhuma;
            mudou = true;
        }
        if duplicar {
            let id = self.novo_id("macro");
            let mut copia = m.clone();
            copia.id = id.clone();
            copia.nome = format!("{} (cópia)", m.nome);
            self.cfg.macros.push(copia);
            self.macro_sel = Some(id);
            mudou = true;
            self.avisar("Macro duplicada.", ACCENT);
        }
        if excluir_macro {
            excluir_macro_e_desligar_botoes(&mut self.cfg, &m.id);
            self.macro_sel = self.cfg.macros.first().map(|x| x.id.clone());
            self.confirmar_exclusao = None;
            mudou = true;
            self.avisar("Macro excluída e botões que a usavam foram desligados.", ACCENT);
        }
        if mudou {
            self.salvar();
        }
    }

    pub fn pagina_ajustes(&mut self, ui: &mut egui::Ui) {
        cabecalho_pagina(
            ui,
            "Ajustes",
            "Como o serviço roda, o que capturar e como desfazer tudo. As mudanças valem na hora.",
        );
        let mut mudou = false;
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, "Preferências", None);
            ui.add_space(6.0);
            for (rotulo, dica, valor, campo) in [
                ("Iniciar com o sistema", "Cria um serviço de usuário do systemd para o ponteirod.", self.cfg.ajustes.iniciar_com_sistema, 0),
                ("Ícone na bandeja", "Mantém o Ponteiro acessível sem janela aberta.", self.cfg.ajustes.bandeja, 1),
                ("Avisar ao trocar de perfil", "Mostra uma notificação quando o perfil ativo muda.", self.cfg.ajustes.avisar_perfil, 2),
                ("Botões extras dos mouses gamer", "Reconhece botões além do lateral 5 (BTN_FORWARD, BTN_BACK, BTN_TASK).", self.cfg.ajustes.botoes_extras, 3),
            ] {
                let mut v = valor;
                let resp = ui
                    .horizontal(|ui| {
                        let interruptor = widgets::interruptor(ui, valor);
                        ui.label(RichText::new(rotulo).size(13.5).strong().color(FG_STRONG));
                        if valor {
                            ui.label(RichText::new("ativado").size(11.5).color(OK));
                        }
                        interruptor
                    })
                    .inner;
                if resp.clicked() {
                    v = !v;
                    match campo {
                        0 => self.cfg.ajustes.iniciar_com_sistema = v,
                        1 => self.cfg.ajustes.bandeja = v,
                        2 => self.cfg.ajustes.avisar_perfil = v,
                        _ => self.cfg.ajustes.botoes_extras = v,
                    }
                    mudou = true;
                }
                ui.label(RichText::new(dica).size(12.0).color(MUTED));
                ui.add_space(6.0);
            }
            if mudou && self.cfg.ajustes.iniciar_com_sistema {
                self.instalar_servico_usuario();
            }
        });
        if mudou {
            self.salvar();
        }

        ui.add_space(14.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, "Método de captura", Some("Como o Ponteiro lê os cliques do mouse."));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                pill(ui, "evdev + uinput (recomendado)", OK);
                pill(ui, "libinput (experimental)", WARN);
            });
            ui.label(RichText::new("O método padrão lê direto de /dev/input e cria um dispositivo virtual para enviar teclas e cliques. Funciona com qualquer mouse genérico, com ou sem driver do fabricante, em X11 e em Wayland.").size(12.5).color(MUTED));
            ui.label(RichText::new("O método libinput só observa eventos e não consegue trocar botões — por isso é experimental e está desligado nesta versão.").size(12.0).color(FAINT));
        });

        ui.add_space(14.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, "Serviço", Some("O ponteirod precisa estar rodando para os botões saírem do papel."));
            ui.add_space(6.0);
            let rodando = self.status.clone();
            ui.horizontal_wrapped(|ui| {
                if let Some(st) = &rodando {
                    pill(ui, &format!("Ativo · pid {}", st.pid), OK);
                    ui.label(RichText::new(&st.modo_janela).size(12.0).color(MUTED));
                } else {
                    pill(ui, "Parado", MUTED);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if rodando.is_none() {
                    if botao_primario(ui, "Iniciar serviço").clicked() {
                        self.iniciar_servico();
                    }
                } else if botao_perigo(ui, "Parar serviço").clicked() {
                    self.parar_servico();
                }
                if botao_suave(ui, "Reiniciar").clicked() {
                    self.parar_servico();
                    self.iniciar_servico();
                }
            });
            ui.add_space(6.0);
            label_pequeno(ui, "COMANDOS ÚTEIS (COPIE E COLE NO TERMINAL)");
            let unidade = format!(
                "[Unit]\nDescription=Ponteiro — botões do mouse\nAfter=graphical-session.target\n\n[Service]\nExecStart={}\nRestart=on-failure\n\n[Install]\nWantedBy=default.target",
                binario_servico()
            );
            let comandos: Vec<(&str, String)> = vec![
                ("Ativar o grupo input no seu usuário", "sudo usermod -aG input $USER".to_string()),
                ("Instalar o serviço de usuário", "mkdir -p ~/.config/systemd/user && systemctl --user daemon-reload && systemctl --user enable --now ponteirod.service".to_string()),
                ("Ver o registro do serviço", "journalctl --user -u ponteirod -f".to_string()),
                ("Arquivo de unidade do systemd", unidade),
            ];
            for (titulo, cmd) in comandos {
                subcard().show(ui, |ui| {
                    ui.set_width(ui.available_width() - 4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(titulo).size(12.0).strong().color(FG));
                        if botao_suave(ui, "Copiar").clicked() {
                            ui.ctx().copy_text(cmd.clone());
                            self.copiado = Some("copiado");
                        }
                    });
                    ui.label(RichText::new(&cmd).size(12.0).color(FG).font(egui::FontId::monospace(12.0)));
                });
                ui.add_space(5.0);
            }
            if self.copiado.is_some() {
                ui.label(RichText::new("Copiado para a área de transferência.").size(12.0).color(OK));
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Depois de entrar no grupo “input”, saia da sessão e entre de novo para valer.").size(11.5).color(FAINT));
        });

        ui.add_space(14.0);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, "Redefinir", Some("Apaga perfis, macros e preferências e volta ao padrão inicial."));
            ui.add_space(6.0);
            if self.confirmar_exclusao.as_deref() == Some("__reset__") {
                ui.horizontal_wrapped(|ui| {
                    if botao_perigo(ui, "Confirmar: apagar tudo e restaurar").clicked() {
                        self.cfg = ponteiro_core::config_padrao();
                        self.perfil_edit = self.cfg.ajustes.perfil_ativo.clone();
                        self.macro_sel = None;
                        self.preencher_padrao();
                        self.salvar();
                        self.confirmar_exclusao = None;
                        self.avisar("Tudo restaurado ao padrão.", ACCENT);
                    }
                    if botao_suave(ui, "Cancelar").clicked() {
                        self.confirmar_exclusao = None;
                    }
                });
            } else if botao_perigo(ui, "Redefinir tudo").clicked() {
                self.confirmar_exclusao = Some("__reset__".into());
            }
            self.rodape_config(ui);
        });
    }

    fn preencher_padrao(&mut self) {
        self.camada = 1;
    }

    fn instalar_servico_usuario(&mut self) {
        let dir = match std::env::var("HOME") {
            Ok(h) => std::path::PathBuf::from(h).join(".config/systemd/user"),
            Err(_) => return,
        };
        let _ = std::fs::create_dir_all(&dir);
        let unidade = format!(
            "[Unit]\nDescription=Ponteiro — botões do mouse\nAfter=graphical-session.target\n\n[Service]\nExecStart={}\nRestart=on-failure\n\n[Install]\nWantedBy=default.target\n",
            binario_servico()
        );
        if std::fs::write(dir.join("ponteirod.service"), unidade).is_ok() {
            self.avisar("Unidade do systemd criada em ~/.config/systemd/user/ponteirod.service. Ative com systemctl --user enable --now ponteirod.service.", ACCENT);
        }
    }

    fn iniciar_servico(&mut self) {
        let bin = std::path::Path::new(&binario_servico()).to_path_buf();
        let alvo = if bin.exists() {
            bin
        } else {
            match std::env::current_exe() {
                Ok(exe) => exe.with_file_name("ponteirod"),
                Err(_) => {
                    self.avisar("Não encontrei o executável ponteirod ao lado do Ponteiro.", DANGER);
                    return;
                }
            }
        };
        match std::process::Command::new(&alvo).spawn() {
            Ok(_) => {
                self.ultimo_status_check = Instant::now() - std::time::Duration::from_secs(5);
                self.avisar("Serviço iniciado.", OK);
            }
            Err(e) => self.avisar(format!("Não foi possível iniciar o serviço: {e}"), DANGER),
        }
    }

    fn parar_servico(&mut self) {
        if let Some(st) = self.status.clone() {
            let _ = std::process::Command::new("kill").arg(st.pid.to_string()).spawn();
            self.status = None;
            self.avisar("Serviço parado.", ACCENT);
        }
    }
}

fn ui_horizontal_dev(ui: &mut egui::Ui, info: &ponteiro_core::discover::MouseInfo) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&info.nome).size(16.0).strong().color(FG_STRONG));
        pill(ui, "Conectado", OK);
        pill(ui, &format!("{} botões", info.botoes), ACCENT);
    });
    ui.label(RichText::new(format!("{} · evdev", info.no)).size(11.5).color(MUTED).font(egui::FontId::monospace(11.5)));
    ui.label(RichText::new("Clique em um botão do mouse ou na lista para mudar o que ele faz.").size(12.5).color(MUTED));
    ui.add_space(4.0);
}

fn binario_servico() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let vizinho = dir.join("ponteirod");
            if vizinho.exists() {
                return vizinho.display().to_string();
            }
        }
    }
    "ponteirod".to_string()
}

pub fn perfil_nome(cfg: &ponteiro_core::Config, id: &str) -> String {
    cfg.perfil(id).map(|p| p.nome.clone()).unwrap_or_default()
}

fn evdev_nome(code: u16) -> &'static str {
    match code {
        272 => "BTN_LEFT",
        273 => "BTN_RIGHT",
        274 => "BTN_MIDDLE",
        275 => "BTN_SIDE",
        276 => "BTN_EXTRA",
        _ => "BTN",
    }
}

fn apps_simulaveis() -> Vec<(&'static str, &'static str)> {
    vec![
        ("firefox", "Firefox"),
        ("google-chrome", "Google Chrome"),
        ("krita", "Krita"),
        ("gimp", "GIMP"),
        ("libreoffice", "LibreOffice"),
        ("org.gnome.Console", "Terminal"),
    ]
}

fn descrever_passos(passos: &[MacroStep]) -> String {
    if passos.is_empty() {
        return "Vazia — adicione passos no editor.".into();
    }
    passos
        .iter()
        .map(|p| match p {
            MacroStep::Key { teclas } => {
                if teclas.is_empty() {
                    "(tecla vazia)".to_string()
                } else {
                    chord_label(teclas)
                }
            }
            MacroStep::Text { texto } => format!("“{}”", texto.chars().take(16).collect::<String>()),
            MacroStep::Delay { ms } => format!("{ms} ms"),
            MacroStep::Click { botao } => format!("clique {}", ponteiro_core::click_label(botao)),
        })
        .collect::<Vec<_>>()
        .join(" → ")
}

fn usos_da_macro(cfg: &ponteiro_core::Config, macro_id: &str) -> Vec<(String, String, usize, u8)> {
    let mut usos = Vec::new();
    for p in &cfg.perfis {
        for (slot_idx, slot) in BUTTONS.iter().enumerate() {
            for (camada, mapa) in [(1u8, &p.camada1), (2u8, &p.camada2)] {
                if let Some(b) = mapa.get(slot.0) {
                    if matches!(&b.acao, Action::Macro { macro_id: m } if m == macro_id) {
                        usos.push((p.id.clone(), p.nome.clone(), slot_idx, camada));
                    }
                }
            }
        }
    }
    usos
}

fn chave_da_acao(acao: &Action) -> String {
    match acao {
        Action::None => "none".into(),
        Action::Click { botao, duplo } => {
            if *duplo {
                format!("duplo:{botao}")
            } else {
                format!("click:{botao}")
            }
        }
        Action::Scroll { dy, dx } => match (dy.signum(), dx.signum()) {
            (1, 0) => "scroll:up".into(),
            (-1, 0) => "scroll:down".into(),
            (0, 1) => "scroll:right".into(),
            (0, -1) => "scroll:left".into(),
            _ => "scroll:up".into(),
        },
        Action::Shortcut { .. } => "shortcut".into(),
        Action::Text { .. } => "text".into(),
        Action::Builtin { acao } => format!("builtin:{acao}"),
        Action::Macro { .. } => "macro".into(),
        Action::Command { .. } => "command".into(),
        Action::Open { .. } => "open".into(),
        Action::Layer2Hold => "layer2".into(),
    }
}

fn catalogo_acoes() -> Vec<(&'static str, &'static str, &'static str)> {
    let mut v: Vec<(&'static str, &'static str, &'static str)> = vec![
        ("none", "Básico", "Nenhuma ação (desativa o botão)"),
        ("click:left", "Básico", "Clique esquerdo"),
        ("click:right", "Básico", "Clique direito"),
        ("click:middle", "Básico", "Clique do meio"),
        ("duplo:left", "Básico", "Duplo clique esquerdo"),
        ("scroll:up", "Básico", "Rolar para cima"),
        ("scroll:down", "Básico", "Rolar para baixo"),
        ("scroll:left", "Básico", "Rolar para a esquerda"),
        ("scroll:right", "Básico", "Rolar para a direita"),
        ("shortcut", "Teclado e texto", "Atalho de teclado (combinação)"),
        ("text", "Teclado e texto", "Digitar um texto"),
        ("macro", "Teclado e texto", "Executar uma macro"),
        ("command", "Sistema", "Executar um comando"),
        ("open", "Sistema", "Abrir site ou arquivo"),
        ("layer2", "Avançado", "Ativar camada 2 enquanto segura"),
    ];
    let mut b: Vec<(&'static str, &'static str, &'static str)> = BUILTINS
        .iter()
        .map(|(k, l)| (*k, if matches!(*k, "copy" | "paste" | "cut" | "undo" | "redo" | "back" | "forward") { "Edição e navegação" } else if matches!(*k, "vol_up" | "vol_down" | "mute" | "play_pause" | "prev_track" | "next_track") { "Multimídia" } else { "Janela" }, *l))
        .collect();
    // Reordenar grupos: Básico, Teclado, Edição, Multimídia, Janela, Sistema, Avançado.
    let ordem = ["Básico", "Teclado e texto", "Edição e navegação", "Multimídia", "Janela", "Sistema", "Avançado"];
    let mut todas = Vec::new();
    for g in ordem {
        for item in v.iter().chain(b.iter()) {
            if item.1 == g {
                todas.push((item.0, item.1, item.2));
            }
        }
    }
    let _ = &mut v;
    let _ = &mut b;
    todas
}

fn acao_padrao(chave: &str, cfg: &ponteiro_core::Config, slot: &str) -> Action {
    if let Some(b) = chave.strip_prefix("builtin:") {
        return Action::Builtin { acao: b.to_string() };
    }
    if let Some(b) = chave.strip_prefix("click:") {
        return Action::Click { botao: b.to_string(), duplo: false };
    }
    if let Some(b) = chave.strip_prefix("duplo:") {
        return Action::Click { botao: b.to_string(), duplo: true };
    }
    match chave {
        "none" => Action::None,
        "scroll:up" => Action::Scroll { dy: 1, dx: 0 },
        "scroll:down" => Action::Scroll { dy: -1, dx: 0 },
        "scroll:right" => Action::Scroll { dy: 0, dx: 1 },
        "scroll:left" => Action::Scroll { dy: 0, dx: -1 },
        "shortcut" => {
            if slot == "side" {
                Action::Shortcut { teclas: vec!["alt".into(), "left".into()] }
            } else if slot == "extra" {
                Action::Shortcut { teclas: vec!["alt".into(), "right".into()] }
            } else {
                Action::Shortcut { teclas: vec!["ctrl".into(), "c".into()] }
            }
        }
        "text" => Action::Text { texto: String::new() },
        "macro" => Action::Macro {
            macro_id: cfg.macros.first().map(|m| m.id.clone()).unwrap_or_default(),
        },
        "command" => Action::Command { comando: String::new() },
        "open" => Action::Open { alvo: String::new() },
        _ => Action::Layer2Hold,
    }
}
