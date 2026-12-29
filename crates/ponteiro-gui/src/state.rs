use std::time::{Duration, Instant};

use eframe::egui::{self, Color32};

use ponteiro_core::discover::{escanear_mouses, MouseInfo};
use ponteiro_core::runtime::{ler_status, pedir_troca, Status};
use ponteiro_core::storage::{load_or_create, save};
use ponteiro_core::{config_padrao, Action, Binding, Config, Macro, MacroStep, Profile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pagina {
    Mesa,
    Mapeamento,
    Perfis,
    Macros,
    Ajustes,
}

impl Pagina {
    pub const TODAS: [Pagina; 5] = [Pagina::Mesa, Pagina::Mapeamento, Pagina::Perfis, Pagina::Macros, Pagina::Ajustes];
    pub fn rotulo(self) -> &'static str {
        match self {
            Pagina::Mesa => "Mesa",
            Pagina::Mapeamento => "Mapeamento",
            Pagina::Perfis => "Perfis",
            Pagina::Macros => "Macros",
            Pagina::Ajustes => "Ajustes",
        }
    }
    pub fn descricao(self) -> &'static str {
        match self {
            Pagina::Mesa => "Visão geral do dispositivo",
            Pagina::Mapeamento => "O que cada botão faz",
            Pagina::Perfis => "Um conjunto por aplicativo",
            Pagina::Macros => "Sequências de passos",
            Pagina::Ajustes => "Serviço e preferências",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Deteccao {
    Desconectado,
    Procurando { inicio: Instant },
    Escolher(Vec<MouseInfo>),
    Conectado(MouseInfo),
    Erro { tentativas: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Captura {
    Nenhuma,
    AtalhoBotao,
    AtalhoPasso(usize),
}

pub struct Toast {
    pub texto: String,
    pub tom: Color32,
    pub ate: Instant,
    pub criado: f64,
}

pub struct App {
    pub cfg: Config,
    pub pagina: Pagina,
    pub status: Option<Status>,
    pub ultimo_status_check: Instant,
    pub deteccao: Deteccao,
    pub sessao: Option<std::process::Child>,
    pub mensagem_sessao: String,
    pub sessao_confirmada: bool,
    pub botao_sel: usize,
    pub camada: u8,
    pub perfil_edit: String,
    pub captura: Captura,
    pub toast: Option<Toast>,
    pub macro_sel: Option<String>,
    pub confirmar_exclusao: Option<String>,
    pub simulador_app: String,
    pub nova_classe: String,
    pub classes_erro: Option<String>,
    pub classes_edit: Option<(String, String)>,
    pub passo_ms: String,
    pub passo_ms_edit: Option<(String, usize, String)>,
    pub passo_ms_erro: Option<(String, usize, String)>,
    pub tempo: f64,
    pub pagina_desde: f64,
    pub ultima_pagina: Pagina,
    pub ripples: Vec<(egui::Pos2, f64)>,
}

impl App {
    pub fn novo(cc: &eframe::CreationContext<'_>) -> Self {
        crate::theme::aplicar(&cc.egui_ctx);
        let cfg = load_or_create();
        let perfil_edit = cfg.ajustes.perfil_ativo.clone();
        Self {
            cfg,
            pagina: Pagina::Mesa,
            status: None,
            ultimo_status_check: Instant::now() - Duration::from_secs(5),
            deteccao: Deteccao::Desconectado,
            sessao: None,
            mensagem_sessao: String::new(),
            sessao_confirmada: false,
            botao_sel: 0,
            camada: 1,
            perfil_edit,
            captura: Captura::Nenhuma,
            toast: None,
            macro_sel: None,
            confirmar_exclusao: None,
            simulador_app: String::new(),
            nova_classe: String::new(),
            classes_erro: None,
            classes_edit: None,
            passo_ms: "120".into(),
            passo_ms_edit: None,
            passo_ms_erro: None,
            tempo: 0.0,
            pagina_desde: 0.0,
            ultima_pagina: Pagina::Mesa,
            ripples: Vec::new(),
        }
    }

    pub fn salvar(&mut self) {
        if let Err(e) = save(&self.cfg) {
            self.avisar(format!("Não foi possível salvar: {e}"), crate::theme::DANGER);
        }
    }

    pub fn avisar(&mut self, texto: impl Into<String>, tom: egui::Color32) {
        self.toast = Some(Toast {
            texto: texto.into(),
            tom,
            ate: Instant::now() + Duration::from_millis(4200),
            criado: self.tempo,
        });
    }

    pub fn iniciar_deteccao(&mut self) {
        if self.sessao.is_some() { self.avisar("Pare a sessão antes de escolher outro mouse.", crate::theme::WARN); return; }
        self.deteccao = Deteccao::Procurando {
            inicio: Instant::now(),
        };
    }

    pub fn finalizar_deteccao(&mut self) {
        self.registrar_encontrados(escanear_mouses());
    }

    fn registrar_encontrados(&mut self, encontrados: Vec<MouseInfo>) {
        self.deteccao = if encontrados.is_empty() { Deteccao::Erro { tentativas: 1 } }
            else { Deteccao::Escolher(encontrados) };
    }

    pub fn escolher_mouse(&mut self, no: &str) {
        if self.sessao.is_some() { return; }
        if let Deteccao::Escolher(lista) = &self.deteccao {
            if let Some(m) = lista.iter().find(|m| m.no == no).cloned() {
                self.deteccao = Deteccao::Conectado(m);
            }
        }
    }

    pub fn animar(&mut self, ctx: &egui::Context) {
        let agora = ctx.input(|i| i.time);
        self.tempo = agora;
        if self.pagina != self.ultima_pagina {
            self.ultima_pagina = self.pagina;
            self.pagina_desde = agora;
        }
        let pressao = ctx.input(|i| {
            if i.pointer.any_pressed() {
                i.pointer.interact_pos()
            } else {
                None
            }
        });
        if let Some(p) = pressao {
            self.ripples.push((p, agora));
        }
        self.ripples.retain(|(_, t)| agora - *t < 0.6);
        if !self.ripples.is_empty() || self.toast.is_some() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    pub fn tick(&mut self) {
        if let Deteccao::Procurando { inicio } = self.deteccao {
            if inicio.elapsed() >= Duration::from_millis(1500) {
                self.finalizar_deteccao();
            }
        }
        if self.ultimo_status_check.elapsed() >= Duration::from_millis(900) {
            self.ultimo_status_check = Instant::now();
            if let Some(filho) = self.sessao.as_mut() {
                if let Ok(Some(saida)) = filho.try_wait() {
                    self.mensagem_sessao = if saida.success() { "Sessão encerrada. O Ponteiro não está remapeando.".into() }
                        else if saida.code() == Some(73) { "Serviço antigo detectado. O remapeamento não foi iniciado. Veja Migração no guia do Ponteiro.".into() }
                        else if saida.code() == Some(65) { "O perfil salvo não confere com a janela. O mouse não foi capturado. Reabra o aplicativo e revise o perfil.".into() }
                        else if saida.code() == Some(75) { "Sem confirmação em 15 segundos. O mouse foi liberado automaticamente.".into() }
                        else if saida.code() == Some(13) { "Sem permissão para o mouse ou o dispositivo virtual. A sessão terminou. Confira as permissões por dispositivo.".into() }
                        else { "A sessão terminou. Confira a conexão, as permissões e se outra instância está ativa; depois detecte novamente.".into() };
                    self.sessao = None;
                    self.deteccao = Deteccao::Desconectado;
                }
            }
            self.status = self.sessao.as_ref().and_then(|f| ler_status().filter(|s| s.pid == f.id() && s.rodando && s.no.is_some()));
            if let Some(st) = &self.status {
                if let Some(pid) = st.perfil_ativo.clone() {
                    if self.cfg.perfil(&pid).is_some() && self.cfg.ajustes.perfil_ativo != pid {
                        self.cfg.ajustes.perfil_ativo = pid;
                    }
                }
            }
        }
        if let Some(t) = &self.toast {
            if Instant::now() >= t.ate {
                self.toast = None;
            }
        }
    }

    pub fn mouse_conectado(&self) -> Option<&MouseInfo> {
        match &self.deteccao {
            Deteccao::Conectado(m) => Some(m),
            _ => None,
        }
    }

    pub fn nome_dispositivo(&self) -> Option<String> {
        self.mouse_conectado().map(|m| m.nome.clone())
    }

    pub fn perfil_ativo(&self) -> Profile {
        self.cfg
            .perfil(&self.cfg.ajustes.perfil_ativo)
            .or_else(|| self.cfg.perfis.first())
            .cloned()
            .unwrap_or_else(|| config_padrao().perfis.remove(0))
    }

    pub fn perfil_editado(&self) -> Option<&Profile> {
        self.cfg.perfil(&self.perfil_edit)
    }

    pub fn trocar_perfil(&mut self, id: &str, avisar: bool) {
        if self.cfg.perfil(id).is_none() {
            return;
        }
        self.cfg.ajustes.perfil_ativo = id.to_string();
        self.perfil_edit = id.to_string();
        pedir_troca(id);
        self.salvar();
        let nome = aviso_troca_perfil(self.cfg.perfil(id), avisar && self.cfg.ajustes.avisar_perfil);
        if let Some(texto) = nome {
            self.avisar(texto, crate::theme::ACCENT);
        }
    }

    pub fn binding_atual(&self) -> Binding {
        let slot = ponteiro_core::BUTTONS[self.botao_sel].0;
        self.perfil_editado()
            .and_then(|p| p.mapa(self.camada).get(slot).cloned())
            .unwrap_or_default()
    }

    pub fn definir_binding(&mut self, binding: Binding) {
        let slot = ponteiro_core::BUTTONS[self.botao_sel].0;
        if let Some(p) = self.cfg.perfil_mut(&self.perfil_edit) {
            p.mapa_mut(self.camada).insert(slot.to_string(), binding);
        }
        self.salvar();
    }

    pub fn novo_id(&self, prefixo: &str) -> String {
        let mut n = self.cfg.perfis.len() + self.cfg.macros.len() + 1;
        loop {
            let id = format!("{prefixo}-{n}");
            if self.cfg.perfil(&id).is_none() && !self.cfg.macros.iter().any(|m| m.id == id) {
                return id;
            }
            n += 1;
        }
    }

    pub fn capturar_teclas(&mut self, ctx: &egui::Context) {
        if self.captura == Captura::Nenhuma {
            return;
        }
        let mut nova: Option<Vec<String>> = None;
        let mut cancelar = false;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Key { key, pressed: true, modifiers, .. } = ev {
                    if *key == egui::Key::Escape && modifiers.is_none() {
                        cancelar = true;
                        continue;
                    }
                    if let Some(nome) = egui_key_name(*key) {
                        let mut chord = Vec::new();
                        if modifiers.ctrl {
                            chord.push("ctrl".to_string());
                        }
                        if modifiers.alt {
                            chord.push("alt".to_string());
                        }
                        if modifiers.shift {
                            chord.push("shift".to_string());
                        }
                        if modifiers.mac_cmd || modifiers.command && !modifiers.ctrl {
                            chord.push("meta".to_string());
                        }
                        if !chord.is_empty() && !matches!(nome.as_str(), "ctrl" | "alt" | "shift" | "meta") {
                            chord.push(nome);
                            nova = Some(chord);
                        } else if chord.is_empty() && !matches!(nome.as_str(), "ctrl" | "alt" | "shift" | "meta") {
                            nova = Some(vec![nome]);
                        }
                    }
                }
            }
        });
        if cancelar {
            self.captura = Captura::Nenhuma;
            self.avisar("Captura cancelada.", crate::theme::MUTED);
            return;
        }
        if let Some(chord) = nova {
            match self.captura.clone() {
                Captura::AtalhoBotao => {
                    let mut b = self.binding_atual();
                    b.acao = Action::Shortcut { teclas: chord.clone() };
                    self.definir_binding(b);
                    self.avisar("Atalho salvo.", crate::theme::OK);
                }
                Captura::AtalhoPasso(idx) => {
                    if let Some(id) = self.macro_sel.clone() {
                        if let Some(m) = self.cfg.macros.iter_mut().find(|m| m.id == id) {
                            if aplicar_atalho_passo(&mut m.passos, idx, &chord) {
                                self.salvar();
                                self.avisar("Atalho do passo salvo.", crate::theme::OK);
                            }
                        }
                    }
                }
                Captura::Nenhuma => {}
            }
            self.captura = Captura::Nenhuma;
        }
    }

    pub fn nova_macro(&mut self) {
        let id = self.novo_id("macro");
        let n = self.cfg.macros.len() + 1;
        self.cfg.macros.push(Macro {
            id: id.clone(),
            nome: format!("Nova macro {n}"),
            passos: Vec::new(),
        });
        self.macro_sel = Some(id);
        self.salvar();
        self.avisar("Macro criada. Adicione o primeiro passo.", crate::theme::ACCENT);
    }

    pub fn macro_atual(&self) -> Option<&Macro> {
        let id = self.macro_sel.as_ref()?;
        self.cfg.macros.iter().find(|m| &m.id == id)
    }
}

pub fn classes_de_texto(texto: &str) -> Vec<String> {
    let mut classes = Vec::new();
    for parte in texto.split(',') {
        let c = parte.trim().to_ascii_lowercase();
        if !c.is_empty() && !classes.contains(&c) {
            classes.push(c);
        }
    }
    classes
}

pub fn aviso_troca_perfil(perfil: Option<&Profile>, avisar: bool) -> Option<String> {
    if !avisar {
        return None;
    }
    let nome = perfil.map(|p| p.nome.clone()).unwrap_or_default();
    Some(format!("Perfil “{nome}” ativado."))
}

pub fn normalizar_pausa(bruto: &str) -> Result<u32, String> {
    let texto = bruto.trim();
    let ms: u32 = texto
        .parse()
        .map_err(|_| "Use um número entre 10 e 10000 ms.".to_string())?;
    if !(10..=10_000).contains(&ms) {
        return Err("Use um número entre 10 e 10000 ms.".into());
    }
    Ok(ms)
}

impl App {
    pub fn definir_classes(&mut self, id: &str, texto: &str) {
        let mut mudou = false;
        if let Some(alvo) = self.cfg.perfil_mut(id) {
            alvo.classes = classes_de_texto(texto);
            mudou = true;
        }
        if mudou {
            self.salvar();
        }
    }
}

pub fn egui_key_name(key: egui::Key) -> Option<String> {
    use egui::Key::*;
    let nome = match key {
        A => "a".to_string(),
        B => "b".to_string(),
        C => "c".to_string(),
        D => "d".to_string(),
        E => "e".to_string(),
        F => "f".to_string(),
        G => "g".to_string(),
        H => "h".to_string(),
        I => "i".to_string(),
        J => "j".to_string(),
        K => "k".to_string(),
        L => "l".to_string(),
        M => "m".to_string(),
        N => "n".to_string(),
        O => "o".to_string(),
        P => "p".to_string(),
        Q => "q".to_string(),
        R => "r".to_string(),
        S => "s".to_string(),
        T => "t".to_string(),
        U => "u".to_string(),
        V => "v".to_string(),
        W => "w".to_string(),
        X => "x".to_string(),
        Y => "y".to_string(),
        Z => "z".to_string(),
        Num0 => "0".to_string(),
        Num1 => "1".to_string(),
        Num2 => "2".to_string(),
        Num3 => "3".to_string(),
        Num4 => "4".to_string(),
        Num5 => "5".to_string(),
        Num6 => "6".to_string(),
        Num7 => "7".to_string(),
        Num8 => "8".to_string(),
        Num9 => "9".to_string(),
        F1 => "f1".to_string(),
        F2 => "f2".to_string(),
        F3 => "f3".to_string(),
        F4 => "f4".to_string(),
        F5 => "f5".to_string(),
        F6 => "f6".to_string(),
        F7 => "f7".to_string(),
        F8 => "f8".to_string(),
        F9 => "f9".to_string(),
        F10 => "f10".to_string(),
        F11 => "f11".to_string(),
        F12 => "f12".to_string(),
        Enter => "enter".to_string(),
        Tab => "tab".to_string(),
        Space => "space".to_string(),
        Backspace => "backspace".to_string(),
        Delete => "delete".to_string(),
        Insert => "insert".to_string(),
        Home => "home".to_string(),
        End => "end".to_string(),
        PageUp => "pageup".to_string(),
        PageDown => "pagedown".to_string(),
        ArrowUp => "up".to_string(),
        ArrowDown => "down".to_string(),
        ArrowLeft => "left".to_string(),
        ArrowRight => "right".to_string(),
        Minus => "minus".to_string(),
        Plus | Equals => "equal".to_string(),
        OpenBracket => "leftbrace".to_string(),
        CloseBracket => "rightbrace".to_string(),
        Backslash => "backslash".to_string(),
        Semicolon => "semicolon".to_string(),
        Quote => "apostrophe".to_string(),
        Backtick => "grave".to_string(),
        Comma => "comma".to_string(),
        Period => "dot".to_string(),
        Slash => "slash".to_string(),
        _ => return None,
    };
    Some(nome)
}

pub fn mover_passo(passos: &mut [MacroStep], i: usize, dir: isize) -> Option<(usize, usize)> {
    if dir == 0 {
        return None;
    }
    let j = i.checked_add_signed(dir)?;
    if i >= passos.len() || j >= passos.len() {
        return None;
    }
    passos.swap(i, j);
    Some((i, j))
}

pub fn reindexar_captura_apos_mover(captura: Captura, de: usize, para: usize) -> Captura {
    match captura {
        Captura::AtalhoPasso(k) if k == de => Captura::AtalhoPasso(para),
        Captura::AtalhoPasso(k) if k == para => Captura::AtalhoPasso(de),
        outra => outra,
    }
}

pub fn excluir_macro_e_desligar_botoes(cfg: &mut Config, id: &str) {
    cfg.macros.retain(|m| m.id != id);
    for p in &mut cfg.perfis {
        for mapa in [&mut p.camada1, &mut p.camada2] {
            for b in mapa.values_mut() {
                if matches!(&b.acao, Action::Macro { macro_id } if macro_id == id) {
                    b.acao = Action::None;
                }
            }
        }
    }
}

pub fn remover_passo(passos: &mut Vec<MacroStep>, i: usize) -> bool {
    if i >= passos.len() {
        return false;
    }
    passos.remove(i);
    true
}

pub fn aplicar_atalho_passo(passos: &mut [MacroStep], i: usize, teclas: &[String]) -> bool {
    match passos.get_mut(i) {
        Some(MacroStep::Key { teclas: alvo }) => {
            alvo.clear();
            alvo.extend(teclas.iter().cloned());
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Key, Modifiers};
    use ponteiro_core::{config_padrao, Binding, Macro, MacroStep, Profile};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Mutex, MutexGuard};

    static TRAVA_AMBIENTE: Mutex<()> = Mutex::new(());
    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct Ambiente {
        dir: PathBuf,
        anteriores: [(String, Option<String>); 2],
    }

    impl Drop for Ambiente {
        fn drop(&mut self) {
            for (chave, valor) in &self.anteriores {
                if let Some(v) = valor {
                    std::env::set_var(chave, v);
                } else {
                    std::env::remove_var(chave);
                }
            }
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn perfil_teste() -> Profile {
        Profile {
            id: "p-teste".into(),
            nome: "Perfil de teste".into(),
            descricao: String::new(),
            classes: vec!["firefox".into()],
            automatico: true,
            camada1: Default::default(),
            camada2: Default::default(),
        }
    }

    /// App literal, sem sessão gráfica, com
    /// XDG_CONFIG_HOME/XDG_RUNTIME_DIR apontando para um diretório temporário.
    fn app_teste() -> (App, MutexGuard<'static, ()>, Ambiente) {
        let trava = TRAVA_AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "ponteiro-gui-teste-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("criar diretório temporário");
        let anteriores = [
            ("XDG_CONFIG_HOME".to_string(), std::env::var("XDG_CONFIG_HOME").ok()),
            ("XDG_RUNTIME_DIR".to_string(), std::env::var("XDG_RUNTIME_DIR").ok()),
        ];
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        std::env::set_var("XDG_RUNTIME_DIR", &dir);
        let mut app = App {
            cfg: config_padrao(),
            pagina: Pagina::Mapeamento,
            status: None,
            ultimo_status_check: Instant::now(),
            deteccao: Deteccao::Desconectado,
            sessao: None,
            mensagem_sessao: String::new(),
            sessao_confirmada: false,
            botao_sel: 0,
            camada: 1,
            perfil_edit: String::new(),
            captura: Captura::Nenhuma,
            toast: None,
            macro_sel: None,
            confirmar_exclusao: None,
            simulador_app: String::new(),
            nova_classe: String::new(),
            classes_erro: None,
            classes_edit: None,
            passo_ms: "120".into(),
            passo_ms_edit: None,
            passo_ms_erro: None,
            tempo: 0.0,
            pagina_desde: 0.0,
            ultima_pagina: Pagina::Mesa,
            ripples: Vec::new(),
        };
        app.perfil_edit = app.cfg.perfis[0].id.clone();
        let amb = Ambiente { dir, anteriores };
        (app, trava, amb)
    }

    #[test]
    fn detectar_um_ou_varios_nao_seleciona_nem_inicia_sessao() {
        let (mut app, _trava, _amb) = app_teste();
        let mouse = |n: u8| MouseInfo {
            caminho: format!("/dev/input/event{n}").into(), no: format!("/dev/input/event{n}"),
            nome: "Dois mouses iguais".into(), botoes: 5, codes: vec![272, 273, 274],
            instancia: format!("instancia-{n}"),
        };
        app.registrar_encontrados(vec![mouse(1)]);
        assert!(app.mouse_conectado().is_none() && app.sessao.is_none());
        app.registrar_encontrados(vec![mouse(1), mouse(9)]);
        app.escolher_mouse("/dev/input/event2");
        assert!(app.mouse_conectado().is_none());
        app.escolher_mouse("/dev/input/event9");
        assert_eq!(app.mouse_conectado().unwrap().instancia, "instancia-9");
        assert!(app.sessao.is_none());
        app.registrar_encontrados(vec![]);
        assert!(app.mouse_conectado().is_none());
    }

    #[test]
    fn classes_de_texto_normaliza_minusculas_espacos_e_vazios() {
        let classes = classes_de_texto("  Firefox, GOOGLE-CHROME ,,  org.gnome.Console ,");
        assert_eq!(classes, vec!["firefox", "google-chrome", "org.gnome.console"]);
        assert!(classes_de_texto(" , ,").is_empty(), "esperava lista vazia");
    }

    #[test]
    fn classes_sem_texto_salvo_zera_as_classes_do_perfil() {
        let (mut app, _trava, _amb) = app_teste();
        let id = app.cfg.perfis[0].id.clone();
        app.definir_classes(&id, "");
        assert!(
            app.cfg.perfil(&id).unwrap().classes.is_empty(),
            "salvar_classes com texto vazio devia zerar as classes"
        );
    }

    #[test]
    fn classes_salvas_batem_com_a_busca_do_daemon_sem_acento_na_chave() {
        let texto = "Google-Chrome";
        let classes = classes_de_texto(texto);
        let simulador_app = "google-chrome";
        assert!(
            classes.iter().any(|c| c == simulador_app),
            "classes {classes:?} deviam casar com a chave do daemon {simulador_app:?}"
        );
    }

    #[test]
    fn aviso_de_troca_respeita_a_preferencia_avisar_perfil() {
        let p = perfil_teste();
        assert_eq!(
            aviso_troca_perfil(Some(&p), true).as_deref(),
            Some("Perfil “Perfil de teste” ativado.")
        );
        assert_eq!(aviso_troca_perfil(Some(&p), false), None);
    }

    #[test]
    fn trocar_perfil_atualiza_estado_e_avisa_quando_a_preferencia_liga() {
        let (mut app, _trava, _amb) = app_teste();
        app.cfg.ajustes.avisar_perfil = true;
        let id = app.cfg.perfis[0].id.clone();
        let nome = app.cfg.perfis[0].nome.clone();
        app.trocar_perfil(&id, true);
        assert_eq!(app.cfg.ajustes.perfil_ativo, id);
        assert_eq!(app.perfil_edit, id);
        assert_eq!(
            app.toast.map(|t| t.texto),
            Some(format!("Perfil “{nome}” ativado."))
        );
    }

    #[test]
    fn trocar_perfil_sem_preferencia_nao_avisa() {
        let (mut app, _trava, _amb) = app_teste();
        app.cfg.ajustes.avisar_perfil = false;
        let id = app.cfg.perfis[0].id.clone();
        app.trocar_perfil(&id, true);
        assert!(app.toast.is_none());
    }

    #[test]
    fn trocar_perfil_inexistente_nao_muda_estado_nem_avisa() {
        let (mut app, _trava, _amb) = app_teste();
        let antes = app.cfg.ajustes.perfil_ativo.clone();
        app.trocar_perfil("nao-existe", true);
        assert_eq!(app.cfg.ajustes.perfil_ativo, antes);
        assert!(app.toast.is_none());
    }

    #[test]
    fn binding_atual_e_definir_binding_usam_o_slot_e_a_camada_selecionados() {
        let (mut app, _trava, _amb) = app_teste();
        app.perfil_edit = app.cfg.perfis[0].id.clone();
        app.camada = 2;
        app.botao_sel = 1;
        let mut b = Binding::default();
        b.acao = ponteiro_core::model::Action::Text {
            texto: "qa-camada-2".into(),
        };
        assert_ne!(app.binding_atual(), b, "camada 1 não devia começar com a ação do teste");
        app.definir_binding(b.clone());
        let atual = app.binding_atual();
        assert_eq!(atual, b, "binding devia refletir a camada 2 e o slot selecionado");
        app.camada = 1;
        assert_ne!(app.binding_atual(), b, "camada 1 não devia ter a ação escrita na camada 2");
    }

    #[test]
    fn binding_atual_para_perfil_inexistente_usa_padrao_sem_panico() {
        let (mut app, _trava, _amb) = app_teste();
        app.perfil_edit = "fantasma".into();
        assert_eq!(app.binding_atual(), Binding::default());
    }

    #[test]
    fn novo_id_nao_colide_com_ids_existentes() {
        let (mut app, _trava, _amb) = app_teste();
        app.cfg.macros.push(Macro {
            id: "macro-1".into(),
            nome: "Ocupado".into(),
            passos: Vec::new(),
        });
        let id = app.novo_id("macro");
        assert_ne!(id, "macro-1");
        assert!(!app.cfg.macros.iter().any(|m| m.id == id));
    }

    #[test]
    fn pausa_aceita_limitos_validos_e_rejeita_fora_da_faixa() {
        assert_eq!(normalizar_pausa(" 120 "), Ok(120));
        assert_eq!(normalizar_pausa("10"), Ok(10));
        assert_eq!(normalizar_pausa("10000"), Ok(10_000));
        assert!(normalizar_pausa("").is_err());
        assert!(normalizar_pausa("abc").is_err());
        assert!(normalizar_pausa("9").is_err(), "9 ms devia ser rejeitado (mínimo 10)");
        assert!(normalizar_pausa("10001").is_err(), "10001 ms devia ser rejeitado (máximo 10000)");
    }

    #[test]
    fn mover_passo_troca_vizinhos_e_ignora_fora_dos_limites() {
        let mut passos = vec![
            MacroStep::Delay { ms: 10 },
            MacroStep::Delay { ms: 20 },
            MacroStep::Delay { ms: 30 },
        ];
        assert_eq!(mover_passo(&mut passos, 1, -1), Some((1, 0)));
        assert_eq!(
            passos,
            vec![
                MacroStep::Delay { ms: 20 },
                MacroStep::Delay { ms: 10 },
                MacroStep::Delay { ms: 30 }
            ]
        );
        assert_eq!(mover_passo(&mut passos, 0, -1), None, "mover do topo para trás devia ser ignorado");
        assert_eq!(mover_passo(&mut passos, 2, 1), None, "mover do fim para frente devia ser ignorado");
        assert_eq!(mover_passo(&mut passos, 9, 1), None, "índice fora da lista devia ser ignorado");
        assert_eq!(
            passos[0],
            MacroStep::Delay { ms: 20 },
            "lista não devia mudar em movimentos inválidos"
        );
        assert_eq!(mover_passo(&mut passos, 1, 0), None, "deslocamento zero não devia fazer nada");
    }

    #[test]
    fn captura_de_passo_segue_o_movimento_dos_passos() {
        assert_eq!(
            reindexar_captura_apos_mover(Captura::AtalhoPasso(1), 1, 0),
            Captura::AtalhoPasso(0),
            "captura no passo movido devia seguir para a nova posição"
        );
        assert_eq!(
            reindexar_captura_apos_mover(Captura::AtalhoPasso(0), 1, 0),
            Captura::AtalhoPasso(1),
            "captura no passo deslocado devia seguir para a nova posição"
        );
        assert_eq!(
            reindexar_captura_apos_mover(Captura::AtalhoPasso(2), 1, 0),
            Captura::AtalhoPasso(2),
            "passo não envolvido devia manter o índice"
        );
        assert_eq!(
            reindexar_captura_apos_mover(Captura::AtalhoBotao, 1, 0),
            Captura::AtalhoBotao,
            "outros tipos de captura não deviam mudar"
        );
    }

    #[test]
    fn excluir_macro_remove_a_macro_e_desliga_botoes_que_a_usavam() {
        let (mut app, _trava, _amb) = app_teste();
        let id_macro = "macro-1".to_string();
        app.cfg.macros.push(Macro {
            id: id_macro.clone(),
            nome: "Vai sair".into(),
            passos: Vec::new(),
        });
        let id_perfil = app.cfg.perfis[0].id.clone();
        let slot = ponteiro_core::BUTTONS[2].0;
        let b = Binding {
            acao: ponteiro_core::model::Action::Macro {
                macro_id: id_macro.clone(),
            },
            ..Default::default()
        };
        if let Some(p) = app.cfg.perfil_mut(&id_perfil) {
            p.mapa_mut(1).insert(slot.to_string(), b.clone());
            p.mapa_mut(2).insert(slot.to_string(), b);
        }
        excluir_macro_e_desligar_botoes(&mut app.cfg, &id_macro);
        assert!(
            !app.cfg.macros.iter().any(|m| m.id == id_macro),
            "macro devia ter sido removida"
        );
        for camada in [1, 2] {
            let mapa = if camada == 1 {
                &app.cfg.perfil(&id_perfil).unwrap().camada1
            } else {
                &app.cfg.perfil(&id_perfil).unwrap().camada2
            };
            assert_eq!(
                mapa.get(slot).map(|b| b.acao.clone()),
                Some(ponteiro_core::model::Action::None),
                "botão {slot} na camada {camada} devia ficar sem ação após excluir a macro"
            );
        }
    }

    #[test]
    fn remover_passo_exclui_o_indice_e_ignora_fora_da_lista() {
        let mut passos = vec![MacroStep::Delay { ms: 1 }, MacroStep::Delay { ms: 2 }];
        assert!(remover_passo(&mut passos, 0));
        assert_eq!(passos, vec![MacroStep::Delay { ms: 2 }]);
        assert!(!remover_passo(&mut passos, 5), "índice fora da lista devia ser ignorado");
    }

    #[test]
    fn capturar_esc_cancela_sem_salvar() {
        let (mut app, _trava, _amb) = app_teste();
        let ctx = egui::Context::default();
        app.captura = Captura::AtalhoBotao;
        let mut eventos: Vec<egui::Event> = Vec::new();
        eventos.push(egui::Event::Key {
            key: Key::Escape,
            physical_key: Default::default(),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        ctx.input_mut(|i| i.events = eventos);
        app.capturar_teclas(&ctx);
        assert_eq!(app.captura, Captura::Nenhuma, "Escape devia encerrar a captura");
    }

    #[test]
    fn capturar_ctrl_c_grava_o_atalho_no_botao_selecionado() {
        let (mut app, _trava, _amb) = app_teste();
        app.perfil_edit = app.cfg.perfis[0].id.clone();
        app.botao_sel = 0;
        app.camada = 1;
        app.captura = Captura::AtalhoBotao;
        let ctx = egui::Context::default();
        let mut eventos: Vec<egui::Event> = Vec::new();
        eventos.push(egui::Event::Key {
            key: Key::C,
            physical_key: Default::default(),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL,
        });
        ctx.input_mut(|i| i.events = eventos);
        app.capturar_teclas(&ctx);
        let b = app.binding_atual();
        assert_eq!(
            b.acao,
            ponteiro_core::model::Action::Shortcut {
                teclas: vec!["ctrl".into(), "c".into()]
            }
        );
        assert_eq!(app.captura, Captura::Nenhuma);
    }

    #[test]
    fn capturar_passo_grava_no_passo_de_teclas_selecionado() {
        let (mut app, _trava, _amb) = app_teste();
        let id = "macro-1";
        app.cfg.macros.push(Macro {
            id: id.into(),
            nome: "Teste".into(),
            passos: vec![MacroStep::Key { teclas: vec!["a".into()] }],
        });
        app.macro_sel = Some(id.into());
        app.captura = Captura::AtalhoPasso(0);
        let ctx = egui::Context::default();
        let mut eventos: Vec<egui::Event> = Vec::new();
        eventos.push(egui::Event::Key {
            key: Key::F5,
            physical_key: Default::default(),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        ctx.input_mut(|i| i.events = eventos);
        app.capturar_teclas(&ctx);
        let m = app.cfg.macros.iter().find(|m| m.id == id).unwrap();
        assert_eq!(m.passos[0], MacroStep::Key { teclas: vec!["f5".into()] });
        assert_eq!(app.captura, Captura::Nenhuma);
    }

    #[test]
    fn atalho_do_passo_com_indices_fora_ou_nao_tecla_e_ignorado_sem_panico() {
        let mut passos = vec![MacroStep::Delay { ms: 10 }, MacroStep::Key { teclas: vec![] }];
        assert!(!aplicar_atalho_passo(&mut passos, 0, &["x".into()]), "não devia aplicar em Delay");
        assert!(!aplicar_atalho_passo(&mut passos, 9, &["x".into()]), "índice fora não devia aplicar");
        assert!(aplicar_atalho_passo(&mut passos, 1, &["f5".into()]));
        assert_eq!(passos[1], MacroStep::Key { teclas: vec!["f5".into()] });
    }
}
