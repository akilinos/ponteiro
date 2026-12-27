use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::keys::{chord_label, key_label, slot_label};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Action {
    #[default]
    None,
    Click {
        botao: String,
        #[serde(default)]
        duplo: bool,
    },
    Scroll {
        dy: i8,
        #[serde(default)]
        dx: i8,
    },
    Shortcut {
        teclas: Vec<String>,
    },
    Text {
        texto: String,
    },
    Builtin {
        acao: String,
    },
    Macro {
        macro_id: String,
    },
    Command {
        comando: String,
    },
    Open {
        alvo: String,
    },
    Layer2Hold,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Behavior {
    #[default]
    Once,
    Repeat,
    Toggle,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Binding {
    #[serde(default)]
    pub acao: Action,
    #[serde(default)]
    pub comportamento: Behavior,
}

impl Binding {
    pub fn nova(acao: Action) -> Self {
        Self {
            acao,
            comportamento: Behavior::Once,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub id: String,
    pub nome: String,
    #[serde(default)]
    pub descricao: String,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default = "um")]
    pub automatico: bool,
    #[serde(default)]
    pub camada1: BTreeMap<String, Binding>,
    #[serde(default)]
    pub camada2: BTreeMap<String, Binding>,
}

fn um() -> bool {
    true
}

impl Profile {
    pub fn mapa(&self, layer: u8) -> &BTreeMap<String, Binding> {
        if layer == 2 {
            &self.camada2
        } else {
            &self.camada1
        }
    }
    pub fn mapa_mut(&mut self, layer: u8) -> &mut BTreeMap<String, Binding> {
        if layer == 2 {
            &mut self.camada2
        } else {
            &mut self.camada1
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum MacroStep {
    Key { teclas: Vec<String> },
    Text { texto: String },
    Delay { ms: u32 },
    Click { botao: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Macro {
    pub id: String,
    pub nome: String,
    #[serde(default)]
    pub passos: Vec<MacroStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    #[serde(default)]
    pub iniciar_com_sistema: bool,
    #[serde(default = "um")]
    pub bandeja: bool,
    #[serde(default = "um")]
    pub avisar_perfil: bool,
    #[serde(default = "um")]
    pub botoes_extras: bool,
    #[serde(default = "metodo_padrao")]
    pub metodo: String,
    #[serde(default = "perfil_padrao")]
    pub perfil_ativo: String,
}

fn metodo_padrao() -> String {
    "evdev".to_string()
}
fn perfil_padrao() -> String {
    "desktop".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            iniciar_com_sistema: false,
            bandeja: true,
            avisar_perfil: true,
            botoes_extras: true,
            metodo: metodo_padrao(),
            perfil_ativo: perfil_padrao(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub versao: u32,
    pub perfis: Vec<Profile>,
    pub macros: Vec<Macro>,
    pub ajustes: Settings,
}

impl Config {
    pub fn perfil(&self, id: &str) -> Option<&Profile> {
        self.perfis.iter().find(|p| p.id == id)
    }
    pub fn perfil_mut(&mut self, id: &str) -> Option<&mut Profile> {
        self.perfis.iter_mut().find(|p| p.id == id)
    }
    pub fn perfil_ativo(&self) -> &Profile {
        self.perfil(&self.ajustes.perfil_ativo)
            .or_else(|| self.perfis.first())
            .expect("config sempre tem ao menos um perfil")
    }
    pub fn macro_nome(&self, id: &str) -> Option<&str> {
        self.macros.iter().find(|m| m.id == id).map(|m| m.nome.as_str())
    }
    pub fn restaurar_padroes_perfil(&mut self, id: &str) {
        let padrao = config_padrao();
        let (l1, l2) = match padrao.perfil(id) {
            Some(p) => (p.camada1.clone(), p.camada2.clone()),
            None => mouse_padrao(&[]),
        };
        if let Some(p) = self.perfil_mut(id) {
            p.camada1 = l1;
            p.camada2 = l2;
        }
    }
    pub fn passos_do_botao(&self, perfil_id: &str, layer: u8, slot: &str) -> Vec<(String, Binding)> {
        let Some(p) = self.perfil(perfil_id) else {
            return Vec::new();
        };
        let m = p.mapa(layer);
        vec![(perfil_id.to_string(), m.get(slot).cloned().unwrap_or_default())]
    }
}

pub fn builtin_keys(acao: &str) -> Option<Vec<String>> {
    let keys: &[&str] = match acao {
        "copy" => &["ctrl", "c"],
        "paste" => &["ctrl", "v"],
        "cut" => &["ctrl", "x"],
        "undo" => &["ctrl", "z"],
        "redo" => &["ctrl", "y"],
        "back" => &["alt", "left"],
        "forward" => &["alt", "right"],
        "vol_up" => &["volumeup"],
        "vol_down" => &["volumedown"],
        "mute" => &["mute"],
        "play_pause" => &["playpause"],
        "prev_track" => &["prevsong"],
        "next_track" => &["nextsong"],
        "minimize" => &["alt", "f9"],
        "maximize" => &["alt", "f10"],
        "close" => &["alt", "f4"],
        "alt_tab" => &["alt", "tab"],
        _ => return None,
    };
    Some(keys.iter().map(|s| s.to_string()).collect())
}

pub fn builtin_label(acao: &str) -> &'static str {
    match acao {
        "copy" => "Copiar",
        "paste" => "Colar",
        "cut" => "Recortar",
        "undo" => "Desfazer",
        "redo" => "Refazer",
        "back" => "Voltar",
        "forward" => "Avançar",
        "vol_up" => "Aumentar volume",
        "vol_down" => "Diminuir volume",
        "mute" => "Silenciar",
        "play_pause" => "Reproduzir / pausar",
        "prev_track" => "Faixa anterior",
        "next_track" => "Próxima faixa",
        "minimize" => "Minimizar janela",
        "maximize" => "Maximizar ou restaurar janela",
        "close" => "Fechar janela",
        "alt_tab" => "Alternar entre janelas",
        _ => "Atalho",
    }
}

pub const BUILTINS: [(&str, &str); 17] = [
    ("copy", "Copiar"),
    ("paste", "Colar"),
    ("cut", "Recortar"),
    ("undo", "Desfazer"),
    ("redo", "Refazer"),
    ("back", "Voltar"),
    ("forward", "Avançar"),
    ("vol_up", "Aumentar volume"),
    ("vol_down", "Diminuir volume"),
    ("mute", "Silenciar"),
    ("play_pause", "Reproduzir / pausar"),
    ("prev_track", "Faixa anterior"),
    ("next_track", "Próxima faixa"),
    ("minimize", "Minimizar janela"),
    ("maximize", "Maximizar ou restaurar janela"),
    ("close", "Fechar janela"),
    ("alt_tab", "Alternar entre janelas"),
];

pub fn click_label(slot: &str) -> &'static str {
    match slot {
        "left" => "botão esquerdo",
        "right" => "botão direito",
        "middle" => "botão do meio",
        "side" => "botão lateral 4",
        "extra" => "botão lateral 5",
        _ => "botão",
    }
}

pub fn describe_action(action: &Action, config: &Config) -> String {
    match action {
        Action::None => "desativa o botão (nada acontece ao clicar).".into(),
        Action::Click { botao, duplo } => {
            if *duplo {
                format!("dá dois cliques com o {}.", click_label(botao))
            } else {
                format!("clica com o {}.", click_label(botao))
            }
        }
        Action::Scroll { dy, dx } => {
            let vertical = match dy.signum() {
                1 => "rola a tela para cima".to_string(),
                -1 => "rola a tela para baixo".to_string(),
                _ => String::new(),
            };
            let horizontal = match dx.signum() {
                1 => "rola para a direita".to_string(),
                -1 => "rola para a esquerda".to_string(),
                _ => String::new(),
            };
            let parts: Vec<String> = [vertical, horizontal].into_iter().filter(|s| !s.is_empty()).collect();
            if parts.is_empty() {
                "não rola nada.".into()
            } else {
                format!("{}.", parts.join(" e "))
            }
        }
        Action::Shortcut { teclas } => {
            if teclas.is_empty() {
                "ainda não tem atalho: clique em Capturar e pressione uma combinação.".into()
            } else {
                format!("envia a combinação {} para a janela em foco.", chord_label(teclas))
            }
        }
        Action::Text { texto } => {
            if texto.is_empty() {
                "ainda não tem texto: escreva o que deve ser digitado.".into()
            } else {
                let curto: String = if texto.chars().count() > 36 {
                    texto.chars().take(36).collect::<String>() + "…"
                } else {
                    texto.clone()
                };
                format!("digita “{}”.", curto.replace('\n', " "))
            }
        }
        Action::Builtin { acao } => match acao.as_str() {
            "copy" => "copia o que estiver selecionado.".into(),
            "paste" => "cola o conteúdo da área de transferência.".into(),
            "cut" => "recorta o que estiver selecionado.".into(),
            "undo" => "desfaz a última ação no aplicativo em foco.".into(),
            "redo" => "refaz a ação desfeita.".into(),
            "back" => "volta para a página ou faixa anterior.".into(),
            "forward" => "avança para a próxima página.".into(),
            "vol_up" => "aumenta o volume do sistema.".into(),
            "vol_down" => "diminui o volume do sistema.".into(),
            "mute" => "silencia o som do sistema.".into(),
            "play_pause" => "reproduz ou pausa a mídia.".into(),
            "prev_track" => "volta para a faixa anterior.".into(),
            "next_track" => "pula para a próxima faixa.".into(),
            "minimize" => "minimiza a janela em foco.".into(),
            "maximize" => "maximiza ou restaura a janela em foco.".into(),
            "close" => "fecha a janela em foco.".into(),
            "alt_tab" => "alterna entre as janelas abertas.".into(),
            _ => "executa um atalho pronto.".into(),
        },
        Action::Macro { macro_id } => match config.macro_nome(macro_id) {
            Some(nome) => format!("executa a macro “{}”.", nome),
            None => "aponta para uma macro que não existe mais.".into(),
        },
        Action::Command { comando } => {
            if comando.trim().is_empty() {
                "ainda não tem comando: escreva o que o sistema deve executar.".into()
            } else {
                let curto: String = if comando.chars().count() > 36 {
                    comando.chars().take(36).collect::<String>() + "…"
                } else {
                    comando.clone()
                };
                format!("executa o comando “{}”.", curto)
            }
        }
        Action::Open { alvo } => {
            if alvo.trim().is_empty() {
                "ainda não tem endereço: escreva um site ou caminho de arquivo.".into()
            } else {
                format!("abre “{}”.", alvo.trim())
            }
        }
        Action::Layer2Hold => "ativa a camada 2 enquanto ficar pressionado.".into(),
    }
}

pub fn describe_binding(perfil: &str, layer: u8, slot: &str, binding: &Binding, config: &Config) -> String {
    format!(
        "{} › camada {} › {}: {}",
        perfil,
        layer,
        slot_label(slot),
        describe_action(&binding.acao, config)
    )
}

pub fn describe_short(action: &Action, config: &Config) -> String {
    match action {
        Action::None => "Sem ação".into(),
        Action::Click { botao, duplo } => {
            if *duplo {
                format!("Duplo clique · {}", click_label(botao))
            } else {
                format!("Clique · {}", click_label(botao))
            }
        }
        Action::Scroll { dy, dx } => {
            let mut parts = Vec::new();
            if *dy > 0 {
                parts.push("Rolar ↑");
            } else if *dy < 0 {
                parts.push("Rolar ↓");
            }
            if *dx > 0 {
                parts.push("Rolar →");
            } else if *dx < 0 {
                parts.push("Rolar ←");
            }
            if parts.is_empty() {
                "Rolar".into()
            } else {
                parts.join(" ")
            }
        }
        Action::Shortcut { teclas } => {
            if teclas.is_empty() {
                "Atalho · (vazio)".into()
            } else {
                format!("Atalho · {}", chord_label(teclas))
            }
        }
        Action::Text { texto } => {
            let curto: String = texto.chars().take(24).collect();
            format!("Texto · “{}”", curto.replace('\n', " "))
        }
        Action::Builtin { acao } => builtin_label(acao).to_string(),
        Action::Macro { macro_id } => match config.macro_nome(macro_id) {
            Some(n) => format!("Macro · {}", n),
            None => "Macro ausente".into(),
        },
        Action::Command { comando } => format!("Comando · {}", comando.chars().take(24).collect::<String>()),
        Action::Open { alvo } => format!("Abrir · {}", alvo.chars().take(24).collect::<String>()),
        Action::Layer2Hold => "Camada 2 enquanto segura".into(),
    }
}

pub fn behavior_label(b: Behavior) -> &'static str {
    match b {
        Behavior::Once => "Dispara uma vez a cada clique.",
        Behavior::Repeat => "Repete enquanto o botão ficar pressionado.",
        Behavior::Toggle => "Alterna entre ligado e desligado a cada clique.",
    }
}

fn mouse_padrao(layer2: &[(&str, &str)]) -> (BTreeMap<String, Binding>, BTreeMap<String, Binding>) {
    let mut l1 = BTreeMap::new();
    l1.insert(
        "left".into(),
        Binding::nova(Action::Click {
            botao: "left".into(),
            duplo: false,
        }),
    );
    l1.insert(
        "right".into(),
        Binding::nova(Action::Click {
            botao: "right".into(),
            duplo: false,
        }),
    );
    l1.insert(
        "middle".into(),
        Binding::nova(Action::Click {
            botao: "middle".into(),
            duplo: false,
        }),
    );
    l1.insert("side".into(), Binding::nova(Action::Shortcut { teclas: vec!["alt".into(), "left".into()] }));
    l1.insert("extra".into(), Binding::nova(Action::Shortcut { teclas: vec!["alt".into(), "right".into()] }));
    l1.insert("wheel_up".into(), Binding::nova(Action::Scroll { dy: 1, dx: 0 }));
    l1.insert("wheel_down".into(), Binding::nova(Action::Scroll { dy: -1, dx: 0 }));
    let mut l2 = BTreeMap::new();
    for (slot, acao) in layer2 {
        l2.insert(slot.to_string(), Binding::nova(Action::Builtin { acao: acao.to_string() }));
    }
    (l1, l2)
}

fn perfil(id: &str, nome: &str, descricao: &str, classes: &[&str], layer2: &[(&str, &str)]) -> Profile {
    let (camada1, camada2) = mouse_padrao(layer2);
    Profile {
        id: id.into(),
        nome: nome.into(),
        descricao: descricao.into(),
        classes: classes.iter().map(|s| s.to_string()).collect(),
        automatico: true,
        camada1,
        camada2,
    }
}

pub fn config_padrao() -> Config {
    let mut navegador = perfil(
        "navegador",
        "Navegador",
        "Voltar, avançar e fechar aba com os botões laterais e a roda.",
        &["firefox", "google-chrome", "chromium", "brave-browser", "vivaldi"],
        &[("side", "back"), ("extra", "forward")],
    );
    navegador.camada1.insert(
        "middle".into(),
        Binding::nova(Action::Shortcut {
            teclas: vec!["ctrl".into(), "w".into()],
        }),
    );

    let mut edicao = perfil(
        "edicao",
        "Edição",
        "Desfazer e refazer nos botões laterais para programas de arte, vídeo e escritório.",
        &["krita", "gimp", "inkscape", "kdenlive", "libreoffice"],
        &[("side", "undo"), ("extra", "redo")],
    );
    edicao.camada1.insert(
        "middle".into(),
        Binding::nova(Action::Builtin {
            acao: "paste".into(),
        }),
    );

    let desktop = perfil(
        "desktop",
        "Área de trabalho",
        "Perfil padrão para tudo o que não tem um conjunto próprio.",
        &[],
        &[("side", "back"), ("extra", "forward")],
    );

    Config {
        versao: 1,
        perfis: vec![desktop, navegador, edicao],
        macros: vec![
            Macro {
                id: "saudacao".into(),
                nome: "Saudação rápida".into(),
                passos: vec![MacroStep::Text {
                    texto: "Olá! Tudo bem? ".into(),
                }],
            },
            Macro {
                id: "assinatura".into(),
                nome: "Assinatura".into(),
                passos: vec![
                    MacroStep::Text {
                        texto: "Att.,\n".into(),
                    },
                    MacroStep::Delay { ms: 80 },
                    MacroStep::Text {
                        texto: "Equipe".into(),
                    },
                ],
            },
        ],
        ajustes: Settings::default(),
    }
}

pub fn humanizar_teclas(keys: &[String]) -> String {
    keys.iter().map(|k| key_label(k)).collect::<Vec<_>>().join("+")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn passo_key(teclas: &[&str]) -> MacroStep {
        MacroStep::Key {
            teclas: teclas.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn macro_com_todos_os_passos_ida_e_volta_json() {
        let m = Macro {
            id: "m1".into(),
            nome: "M1".into(),
            passos: vec![
                passo_key(&["ctrl", "c"]),
                MacroStep::Text { texto: "olá".into() },
                MacroStep::Delay { ms: 120 },
                MacroStep::Click { botao: "left".into() },
            ],
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains(r#""tipo":"key""#), "{json}");
        assert!(json.contains(r#""tipo":"text""#), "{json}");
        assert!(json.contains(r#""tipo":"delay""#), "{json}");
        assert!(json.contains(r#""tipo":"click""#), "{json}");
        let de: Macro = serde_json::from_str(&json).unwrap();
        assert_eq!(m, de);
    }

    #[test]
    fn macro_sem_passos_le_lista_vazia() {
        let m: Macro = serde_json::from_str(r#"{"id":"vazia","nome":"Vazia"}"#).unwrap();
        assert!(m.passos.is_empty());
    }

    #[test]
    fn passo_de_macro_com_valores_invalidos_e_rejeitado() {
        assert!(serde_json::from_str::<MacroStep>(r#"{"tipo":"grito"}"#).is_err());
        assert!(serde_json::from_str::<MacroStep>(r#"{"tipo":"delay"}"#).is_err());
        assert!(serde_json::from_str::<MacroStep>(r#"{"tipo":"delay","ms":-1}"#).is_err());
        assert!(serde_json::from_str::<MacroStep>(r#"{"tipo":"delay","ms":"120"}"#).is_err());
        assert!(serde_json::from_str::<MacroStep>(r#"{"tipo":"delay","ms":1.5}"#).is_err());
        assert!(serde_json::from_str::<MacroStep>(r#"{"tipo":"key"}"#).is_err());
        assert!(serde_json::from_str::<MacroStep>(r#"{"tipo":"click","botao":2}"#).is_err());
    }

    #[test]
    fn acao_com_valores_invalidos_e_rejeitada_ao_ler_json() {
        assert!(serde_json::from_str::<Action>(r#"{"tipo":"voar"}"#).is_err());
        assert!(serde_json::from_str::<Action>(r#"{"tipo":"macro"}"#).is_err());
        assert!(serde_json::from_str::<Action>(r#"{"tipo":"click"}"#).is_err());
        assert!(serde_json::from_str::<Action>(r#"{"tipo":"scroll","dy":300}"#).is_err());
        assert!(serde_json::from_str::<Action>(r#"{"tipo":"shortcut","teclas":"ctrl+c"}"#).is_err());
        assert!(serde_json::from_str::<Binding>(r#"{"comportamento":"sempre"}"#).is_err());
    }

    #[test]
    fn binding_e_perfil_com_campos_minimos_recebem_padroes() {
        let b: Binding = serde_json::from_str("{}").unwrap();
        assert_eq!(b, Binding::default());
        assert_eq!(b.acao, Action::None);
        assert_eq!(b.comportamento, Behavior::Once);

        let p: Profile = serde_json::from_str(r#"{"id":"p","nome":"P"}"#).unwrap();
        assert!(p.automatico);
        assert!(p.descricao.is_empty());
        assert!(p.classes.is_empty());
        assert!(p.camada1.is_empty());
        assert!(p.camada2.is_empty());
    }

    #[test]
    fn perfil_ativo_segue_ajustes_e_cai_para_o_primeiro_quando_ausente() {
        let mut cfg = config_padrao();
        assert_eq!(cfg.perfil_ativo().id, "desktop");
        cfg.ajustes.perfil_ativo = "edicao".into();
        assert_eq!(cfg.perfil_ativo().id, "edicao");
        cfg.ajustes.perfil_ativo = "perfil-que-nao-existe".into();
        assert_eq!(cfg.perfil_ativo().id, cfg.perfis[0].id);
        assert_eq!(cfg.perfil_ativo().id, "desktop");
    }

    #[test]
    fn perfil_desconhecido_retorna_none() {
        let mut cfg = config_padrao();
        assert!(cfg.perfil("sumiu").is_none());
        assert!(cfg.perfil_mut("sumiu").is_none());
    }

    #[test]
    fn mapa_usa_camada1_para_qualquer_camada_diferente_de_dois() {
        let p = config_padrao().perfil("navegador").unwrap().clone();
        for layer in [0u8, 1, 3, 7, 255] {
            assert_eq!(p.mapa(layer), &p.camada1, "camada {layer}");
        }
        assert_eq!(p.mapa(2), &p.camada2);

        let mut editado = p.clone();
        editado.mapa_mut(9).insert("left".into(), Binding::nova(Action::Text { texto: "x".into() }));
        assert!(matches!(editado.camada1.get("left").unwrap().acao, Action::Text { .. }));
        assert_eq!(editado.camada2, p.camada2);
        assert!(matches!(editado.camada2.get("side").unwrap().acao, Action::Builtin { .. }));
    }

    #[test]
    fn editar_um_perfil_nao_altera_os_demais() {
        let mut cfg = config_padrao();
        let desktop_antes = cfg.perfil("desktop").unwrap().clone();
        let edicao_antes = cfg.perfil("edicao").unwrap().clone();
        let camada1_nav_antes = cfg.perfil("navegador").unwrap().camada1.clone();

        cfg.perfil_mut("navegador")
            .unwrap()
            .camada2
            .insert("side".into(), Binding::nova(Action::Macro { macro_id: "saudacao".into() }));

        assert_eq!(cfg.perfil("desktop").unwrap(), &desktop_antes);
        assert_eq!(cfg.perfil("edicao").unwrap(), &edicao_antes);
        assert_eq!(cfg.perfil("navegador").unwrap().camada1, camada1_nav_antes);
        assert_eq!(
            cfg.perfil("navegador").unwrap().camada2.get("side").unwrap().acao,
            Action::Macro { macro_id: "saudacao".into() }
        );
    }

    #[test]
    fn passos_do_botao_seleciona_perfil_e_camada_corretos() {
        let cfg = config_padrao();

        let (perfil, side_camada2) = &cfg.passos_do_botao("navegador", 2, "side")[0];
        assert_eq!(perfil, "navegador");
        assert_eq!(side_camada2.acao, Action::Builtin { acao: "back".into() });

        let (_, side_camada1) = &cfg.passos_do_botao("navegador", 1, "side")[0];
        assert_eq!(
            side_camada1.acao,
            Action::Shortcut { teclas: vec!["alt".into(), "left".into()] }
        );

        let (_, wheel_up) = &cfg.passos_do_botao("desktop", 1, "wheel_up")[0];
        assert_eq!(wheel_up.acao, Action::Scroll { dy: 1, dx: 0 });

        let (_, slot_ausente) = &cfg.passos_do_botao("navegador", 2, "middle")[0];
        assert_eq!(slot_ausente, &Binding::default());

        let (_, slot_desconhecido) = &cfg.passos_do_botao("desktop", 1, "botao-99")[0];
        assert_eq!(slot_desconhecido, &Binding::default());

        assert!(cfg.passos_do_botao("perfil-inexistente", 1, "left").is_empty());
    }

    #[test]
    fn restaurar_padroes_de_perfil_inexistente_nao_altera_config() {
        let mut cfg = config_padrao();
        cfg.perfil_mut("navegador").unwrap().camada2.clear();
        let antes = cfg.clone();
        cfg.restaurar_padroes_perfil("perfil-inexistente");
        assert_eq!(cfg, antes);
    }

    #[test]
    fn restaurar_padroes_preserva_customizacao_de_outro_perfil() {
        let mut cfg = config_padrao();
        cfg.perfil_mut("edicao")
            .unwrap()
            .camada1
            .insert("middle".into(), Binding::nova(Action::Text { texto: "custom".into() }));
        let desktop_antes = cfg.perfil("desktop").unwrap().clone();
        cfg.perfil_mut("navegador").unwrap().camada1.clear();
        cfg.perfil_mut("navegador").unwrap().camada2.clear();

        cfg.restaurar_padroes_perfil("navegador");

        let navegador = cfg.perfil("navegador").unwrap();
        assert_eq!(navegador.camada1, config_padrao().perfil("navegador").unwrap().camada1);
        assert_eq!(navegador.camada2, config_padrao().perfil("navegador").unwrap().camada2);
        assert_eq!(
            cfg.perfil("edicao").unwrap().camada1.get("middle").unwrap().acao,
            Action::Text { texto: "custom".into() }
        );
        assert_eq!(cfg.perfil("desktop").unwrap(), &desktop_antes);
    }

    #[test]
    fn config_padrao_tem_perfis_macros_e_ajustes_esperados() {
        let cfg = config_padrao();
        assert_eq!(cfg.versao, 1);
        let ids: Vec<&str> = cfg.perfis.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["desktop", "navegador", "edicao"]);
        assert_eq!(cfg.ajustes, Settings::default());
        assert_eq!(cfg.ajustes.perfil_ativo, "desktop");
        let macros: Vec<&str> = cfg.macros.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(macros, vec!["saudacao", "assinatura"]);
        let assinatura = cfg.macros.iter().find(|m| m.id == "assinatura").unwrap();
        assert_eq!(assinatura.passos.len(), 3);
        assert!(matches!(assinatura.passos[1], MacroStep::Delay { ms: 80 }));
        assert!(cfg.perfil("desktop").unwrap().classes.is_empty());
        assert!(cfg.perfil("navegador").unwrap().classes.contains(&"firefox".to_string()));
        assert!(cfg.perfil("edicao").unwrap().classes.contains(&"krita".to_string()));
    }

    #[test]
    fn macro_nome_encontra_apenas_macros_existentes() {
        let cfg = config_padrao();
        assert_eq!(cfg.macro_nome("assinatura"), Some("Assinatura"));
        assert_eq!(cfg.macro_nome("sumiu"), None);
    }

    #[test]
    fn describe_action_cobre_macro_existente_e_ausente() {
        let cfg = config_padrao();
        assert_eq!(
            describe_action(&Action::Macro { macro_id: "assinatura".into() }, &cfg),
            "executa a macro “Assinatura”."
        );
        assert_eq!(
            describe_action(&Action::Macro { macro_id: "sumiu".into() }, &cfg),
            "aponta para uma macro que não existe mais."
        );
    }

    #[test]
    fn describe_short_cobre_macro_existente_e_ausente() {
        let cfg = config_padrao();
        assert_eq!(
            describe_short(&Action::Macro { macro_id: "assinatura".into() }, &cfg),
            "Macro · Assinatura"
        );
        assert_eq!(
            describe_short(&Action::Macro { macro_id: "sumiu".into() }, &cfg),
            "Macro ausente"
        );
    }

    #[test]
    fn builtins_cadastrados_tem_teclas_e_rotulos_coerentes() {
        for (acao, rotulo) in BUILTINS {
            let teclas = builtin_keys(acao).unwrap_or_else(|| panic!("sem teclas para {acao}"));
            assert!(!teclas.is_empty(), "{acao}");
            for t in &teclas {
                assert!(crate::keys::key_code(t).is_some(), "{acao}: tecla inválida {t}");
            }
            assert_eq!(builtin_label(acao), rotulo, "{acao}");
            assert_ne!(describe_action(&Action::Builtin { acao: acao.into() }, &config_padrao()), "executa um atalho pronto.");
        }
    }

    #[test]
    fn builtin_desconhecido_tem_rotulo_generico_e_nenhuma_tecla() {
        assert!(builtin_keys("nao-existe").is_none());
        assert_eq!(builtin_label("nao-existe"), "Atalho");
        let cfg = config_padrao();
        let acao = Action::Builtin { acao: "nao-existe".into() };
        assert_eq!(describe_action(&acao, &cfg), "executa um atalho pronto.");
        assert_eq!(describe_short(&acao, &cfg), "Atalho");
    }

    #[test]
    fn valores_vazios_ou_invalidos_geram_mensagens_claras() {
        let cfg = config_padrao();
        assert_eq!(
            describe_action(&Action::Shortcut { teclas: vec![] }, &cfg),
            "ainda não tem atalho: clique em Capturar e pressione uma combinação."
        );
        assert_eq!(
            describe_action(&Action::Text { texto: String::new() }, &cfg),
            "ainda não tem texto: escreva o que deve ser digitado."
        );
        assert_eq!(
            describe_action(&Action::Command { comando: "   ".into() }, &cfg),
            "ainda não tem comando: escreva o que o sistema deve executar."
        );
        assert_eq!(
            describe_action(&Action::Open { alvo: "  ".into() }, &cfg),
            "ainda não tem endereço: escreva um site ou caminho de arquivo."
        );
        assert_eq!(
            describe_action(&Action::Scroll { dy: 0, dx: 0 }, &cfg),
            "não rola nada."
        );
        assert_eq!(
            describe_action(&Action::Click { botao: "desconhecido".into(), duplo: false }, &cfg),
            "clica com o botão."
        );
        assert_eq!(
            describe_short(&Action::Shortcut { teclas: vec![] }, &cfg),
            "Atalho · (vazio)"
        );
        assert_eq!(describe_short(&Action::Scroll { dy: 0, dx: 0 }, &cfg), "Rolar");
    }

    #[test]
    fn textos_longos_sao_truncados_e_quebras_viram_espaco() {
        let cfg = config_padrao();
        let longo = "a".repeat(40);
        assert_eq!(
            describe_action(&Action::Text { texto: longo.clone() }, &cfg),
            format!("digita “{}”.", "a".repeat(36) + "…")
        );
        assert_eq!(
            describe_action(&Action::Text { texto: "linha1\nlinha2".into() }, &cfg),
            "digita “linha1 linha2”."
        );
        assert_eq!(
            describe_action(&Action::Command { comando: "b".repeat(40) }, &cfg),
            format!("executa o comando “{}”.", "b".repeat(36) + "…")
        );
        assert_eq!(
            describe_action(&Action::Open { alvo: "  https://exemplo.test  ".into() }, &cfg),
            "abre “https://exemplo.test”."
        );
        assert_eq!(
            describe_short(&Action::Text { texto: "b".repeat(30) }, &cfg),
            format!("Texto · “{}”", "b".repeat(24))
        );
        assert_eq!(
            describe_short(&Action::Command { comando: "c".repeat(30) }, &cfg),
            format!("Comando · {}", "c".repeat(24))
        );
        assert_eq!(
            describe_short(&Action::Open { alvo: "d".repeat(30) }, &cfg),
            format!("Abrir · {}", "d".repeat(24))
        );
    }

    #[test]
    fn scroll_click_atalho_e_camada2_tem_frases_exatas() {
        let cfg = config_padrao();
        assert_eq!(
            describe_action(&Action::Scroll { dy: -1, dx: 1 }, &cfg),
            "rola a tela para baixo e rola para a direita."
        );
        assert_eq!(
            describe_action(&Action::Scroll { dy: 1, dx: 0 }, &cfg),
            "rola a tela para cima."
        );
        assert_eq!(
            describe_action(&Action::Click { botao: "right".into(), duplo: true }, &cfg),
            "dá dois cliques com o botão direito."
        );
        assert_eq!(
            describe_action(
                &Action::Shortcut { teclas: vec!["ctrl".into(), "c".into()] },
                &cfg
            ),
            "envia a combinação Ctrl+C para a janela em foco."
        );
        assert_eq!(
            describe_action(&Action::Layer2Hold, &cfg),
            "ativa a camada 2 enquanto ficar pressionado."
        );
        assert_eq!(describe_short(&Action::Layer2Hold, &cfg), "Camada 2 enquanto segura");
        assert_eq!(
            describe_short(&Action::Scroll { dy: 1, dx: -1 }, &cfg),
            "Rolar ↑ Rolar ←"
        );
        assert_eq!(
            humanizar_teclas(&["alt".into(), "right".into()]),
            "Alt+→"
        );
    }
}
