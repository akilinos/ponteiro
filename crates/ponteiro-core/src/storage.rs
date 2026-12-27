use std::fs;
use std::path::PathBuf;

use crate::model::{config_padrao, Config};

pub fn config_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("ponteiro");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join(".config").join("ponteiro")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn runtime_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("ponteiro");
        }
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    std::env::temp_dir().join(format!("ponteiro-{user}"))
}

pub fn status_path() -> PathBuf {
    runtime_dir().join("status.json")
}

pub fn state_path() -> PathBuf {
    runtime_dir().join("state.json")
}

pub fn load_or_create() -> Config {
    let path = config_path();
    match fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<Config>(&text) {
            Ok(cfg) => sanitizar(cfg),
            Err(_) => {
                let _ = backup_invalido(&path);
                let cfg = config_padrao();
                let _ = save(&cfg);
                cfg
            }
        },
        Err(_) => {
            let cfg = config_padrao();
            let _ = save(&cfg);
            cfg
        }
    }
}

fn backup_invalido(path: &PathBuf) -> std::io::Result<()> {
    let backup = path.with_extension("json.invalido");
    fs::copy(path, backup).map(|_| ())
}

fn sanitizar(mut cfg: Config) -> Config {
    if cfg.perfis.is_empty() {
        let padrao = config_padrao();
        cfg.perfis = padrao.perfis;
    }
    if cfg.perfil(&cfg.ajustes.perfil_ativo).is_none() {
        cfg.ajustes.perfil_ativo = cfg.perfis[0].id.clone();
    }
    cfg
}

pub fn save(cfg: &Config) -> std::io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let json = serde_json::to_string_pretty(cfg).map_err(|e| std::io::Error::other(e.to_string()))?;
    let tmp = dir.join("config.json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(tmp, dir.join("config.json"))?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::fixture::{definir_env, dir_temporario, travar_env};
    use crate::model::{Action, Binding, Macro, MacroStep};
    use std::sync::MutexGuard;

    struct Escritorio {
        _guard: MutexGuard<'static, ()>,
        _env: crate::fixture::EnvFixture,
        _dir: crate::fixture::DirTemporario,
    }

    fn escritorio(nome: &str) -> Escritorio {
        let guard = travar_env();
        let dir = dir_temporario(nome);
        let env = definir_env("XDG_CONFIG_HOME", &dir.0);
        Escritorio { _guard: guard, _env: env, _dir: dir }
    }

    #[test]
    fn load_or_create_cria_config_padrao_quando_nao_ha_arquivo() {
        let _casa = escritorio("cria-padrao");
        assert!(!config_path().exists(), "fixture deve começar sem config");
        let cfg = load_or_create();
        assert_eq!(cfg, config_padrao());
        assert!(config_path().exists());
        let relido = load_or_create();
        assert_eq!(relido, cfg, "relida deve ser igual à criada");
    }

    #[test]
    fn save_e_load_preservam_edicoes_e_isolam_perfis() {
        let _casa = escritorio("persistencia");
        let mut cfg = load_or_create();
        cfg.ajustes.perfil_ativo = "navegador".into();
        cfg.macros.push(Macro {
            id: "m-teste".into(),
            nome: "Teste".into(),
            passos: vec![MacroStep::Delay { ms: 50 }],
        });
        cfg.perfil_mut("edicao").unwrap().camada1.clear();
        cfg.perfil_mut("edicao")
            .unwrap()
            .camada1
            .insert("side".into(), Binding::nova(Action::Macro { macro_id: "m-teste".into() }));
        save(&cfg).unwrap();

        let relido = load_or_create();
        assert_eq!(relido.ajustes.perfil_ativo, "navegador");
        assert_eq!(relido.perfil_ativo().id, "navegador");
        assert_eq!(relido.macros.len(), cfg.macros.len());
        assert_eq!(relido.macro_nome("m-teste"), Some("Teste"));
        assert!(
            relido.perfil("edicao").unwrap().camada1.contains_key("side"),
            "binding editado precisa sobreviver ao disco"
        );
        assert!(
            relido.perfil("desktop").unwrap().camada1.contains_key("left"),
            "perfil não editado deve ficar intacto"
        );
        assert!(
            relido.perfil("desktop").unwrap().camada1.contains_key("right"),
            "outros slots do perfil não editado intactos"
        );
        assert!(relido.perfil("navegador").unwrap().camada1.contains_key("wheel_up"));
    }

    #[test]
    fn load_or_create_recupera_de_json_invalido_com_backup() {
        let _casa = escritorio("json-invalido");
        fs::create_dir_all(config_dir()).unwrap();
        fs::write(config_path(), "{ isto não é json").unwrap();

        let cfg = load_or_create();
        assert_eq!(cfg, config_padrao(), "config inválida deve virar padrão");
        let backup = config_path().with_extension("json.invalido");
        assert!(backup.exists(), "backup da config inválida deve existir");
        let salvo = fs::read_to_string(&backup).unwrap();
        assert!(salvo.contains("isto não é json"));
        let relido = load_or_create();
        assert_eq!(relido, config_padrao());
    }

    #[test]
    fn load_or_create_sanitiza_perfis_vazios_e_ativo_ausente() {
        let _casa = escritorio("sanitizar");
        fs::create_dir_all(config_dir()).unwrap();
        fs::write(
            config_path(),
            r#"{"versao":1,"perfis":[],"macros":[],"ajustes":{"perfil_ativo":"fantasma"}}"#,
        )
        .unwrap();
        let cfg = load_or_create();
        assert!(!cfg.perfis.is_empty(), "perfis vazios devem ser repovoados");
        assert_eq!(cfg.ajustes.perfil_ativo, cfg.perfis[0].id);

        fs::write(
            config_path(),
            r#"{"versao":1,"perfis":[{"id":"unico","nome":"Único"}],"macros":[],"ajustes":{"perfil_ativo":"fantasma"}}"#,
        )
        .unwrap();
        let cfg = load_or_create();
        assert_eq!(cfg.perfis.len(), 1, "perfis existentes devem ser mantidos");
        assert_eq!(cfg.ajustes.perfil_ativo, "unico");
        assert_eq!(cfg.perfil_ativo().id, "unico");
    }

    #[test]
    fn diretorios_de_config_diferentes_nao_compartilham_estado() {
        let _guard = travar_env();
        let casa_a = dir_temporario("isolamento-a");
        let casa_b = dir_temporario("isolamento-b");

        let _env_a = definir_env("XDG_CONFIG_HOME", &casa_a.0);
        let mut a = load_or_create();
        a.ajustes.perfil_ativo = "edicao".into();
        a.macros.clear();
        save(&a).unwrap();
        let caminho_a = config_path();

        let _env_b = definir_env("XDG_CONFIG_HOME", &casa_b.0);
        let b = load_or_create();
        assert_eq!(b, config_padrao(), "casa B não deve enxergar edits da casa A");
        assert!(b.macros.len() > 0);
        assert_eq!(b.ajustes.perfil_ativo, "desktop");
        let caminho_b = config_path();
        assert_ne!(caminho_a, caminho_b);

        drop(_env_b);
        let _env_a2 = definir_env("XDG_CONFIG_HOME", &casa_a.0);
        let a_relido = load_or_create();
        assert_eq!(a_relido.ajustes.perfil_ativo, "edicao");
        assert!(a_relido.macros.is_empty(), "casa A preserva o próprio estado");
    }
}
