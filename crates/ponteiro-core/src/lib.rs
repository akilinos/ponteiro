pub mod discover;
pub mod keys;
pub mod model;
pub mod protocolo;
pub mod runtime;
pub mod storage;

pub use keys::{ascii_to_key, chord_label, key_code, key_label, slot_from_evdev_code, slot_label, BUTTONS};
pub use model::{
    behavior_label, builtin_keys, builtin_label, click_label, config_padrao, describe_action, describe_binding,
    describe_short, Action, Behavior, Binding, Config, Macro, MacroStep, Profile, Settings, BUILTINS,
};

#[cfg(test)]
pub(crate) mod fixture {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Mutex, MutexGuard};

    static ENV_LOCK: Mutex<()> = Mutex::new(());
    static SEQ: AtomicU64 = AtomicU64::new(0);

    pub fn travar_env() -> MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub struct DirTemporario(pub PathBuf);

    impl Drop for DirTemporario {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub fn dir_temporario(nome: &str) -> DirTemporario {
        let seq = SEQ.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "ponteiro-teste-{}-{}-{}-{}",
            env!("CARGO_PKG_NAME"),
            std::process::id(),
            nome,
            seq
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("criar diretório temporário");
        DirTemporario(dir)
    }

    pub struct EnvFixture {
        chave: &'static str,
        anterior: Option<String>,
    }

    pub fn definir_env(chave: &'static str, valor: &Path) -> EnvFixture {
        let anterior = std::env::var(chave).ok();
        std::env::set_var(chave, valor);
        EnvFixture { chave, anterior }
    }

    impl Drop for EnvFixture {
        fn drop(&mut self) {
            match &self.anterior {
                Some(v) => std::env::set_var(self.chave, v),
                None => std::env::remove_var(self.chave),
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn atalho_vira_frase() {
        let cfg = config_padrao();
        let b = Binding::nova(Action::Shortcut { teclas: vec!["alt".into(), "left".into()] });
        let frase = describe_binding("Área de trabalho", 1, "side", &b, &cfg);
        assert!(frase.contains("envia a combinação Alt+←"), "{frase}");
    }

    #[test]
    fn config_padrao_tem_sete_botoes_por_perfil() {
        let cfg = config_padrao();
        for p in &cfg.perfis {
            for slot in BUTTONS {
                assert!(p.camada1.contains_key(slot.0), "{} sem {}", p.id, slot.0);
            }
        }
    }

    #[test]
    fn config_ida_e_volta_em_json() {
        let cfg = config_padrao();
        let json = serde_json::to_string(&cfg).unwrap();
        let de: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, de);
    }

    #[test]
    fn restaurar_padroes_perfil_recupera_mapeamento_padrao() {
        let mut cfg = config_padrao();
        let p = cfg.perfil_mut("navegador").unwrap();
        p.camada1.clear();
        p.camada2.clear();
        cfg.restaurar_padroes_perfil("navegador");
        let esperado = config_padrao();
        let nav = cfg.perfil("navegador").unwrap();
        let nav_padrao = esperado.perfil("navegador").unwrap();
        assert_eq!(nav.camada1, nav_padrao.camada1);
        assert_eq!(nav.camada2, nav_padrao.camada2);
        let esquerdo = nav.camada1.get("left").expect("botão esquerdo restaurado");
        assert!(matches!(&esquerdo.acao, Action::Click { botao, duplo: false } if botao == "left"));
    }

    #[test]
    fn restaurar_padroes_perfil_novo_volta_ao_mouse_padrao() {
        let mut cfg = config_padrao();
        cfg.perfis.push(Profile {
            id: "perfil-99".into(),
            nome: "Novo".into(),
            descricao: String::new(),
            classes: Vec::new(),
            automatico: true,
            camada1: Default::default(),
            camada2: Default::default(),
        });
        cfg.restaurar_padroes_perfil("perfil-99");
        let p = cfg.perfil("perfil-99").unwrap();
        assert_eq!(p.camada1.len(), BUTTONS.len());
        for slot in BUTTONS {
            assert!(p.camada1.contains_key(slot.0), "sem {}", slot.0);
        }
        assert!(matches!(p.camada1.get("right").unwrap().acao, Action::Click { .. }));
        assert!(p.camada2.is_empty());
    }

    #[test]
    fn teclado_americano_cobre_acentos_comuns() {
        assert_eq!(ascii_to_key('A'), key_code("a").map(|c| (c, true)));
        assert_eq!(ascii_to_key('?'), key_code("slash").map(|c| (c, true)));
        assert!(ascii_to_key('ç').is_none());
    }
}
