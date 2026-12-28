use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::storage::{runtime_dir, state_path, status_path};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Status {
    pub pid: u32,
    pub rodando: bool,
    #[serde(default)]
    pub dispositivo: Option<String>,
    #[serde(default)]
    pub no: Option<String>,
    #[serde(default)]
    pub botoes: usize,
    #[serde(default)]
    pub perfil_ativo: Option<String>,
    #[serde(default)]
    pub modo_janela: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct PedidoTroca {
    pub perfil: String,
}

pub fn ler_status() -> Option<Status> {
    let text = fs::read_to_string(status_path()).ok()?;
    let st: Status = serde_json::from_str(&text).ok()?;
    if st.pid > 0 && processo_vivo(st.pid) {
        Some(st)
    } else {
        None
    }
}

pub fn processo_vivo(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

pub fn escrever_status(st: &Status) {
    let _ = fs::create_dir_all(runtime_dir());
    if let Ok(json) = serde_json::to_string(st) {
        let _ = fs::write(status_path(), json);
    }
}

static SEQ_PEDIDO: AtomicU64 = AtomicU64::new(0);

fn temporario_pedido() -> PathBuf {
    runtime_dir().join(format!("pedido-{}-{}.tmp", std::process::id(),
        SEQ_PEDIDO.fetch_add(1, Ordering::Relaxed)))
}

pub fn pedir_troca(perfil: &str) {
    if fs::create_dir_all(runtime_dir()).is_err() { return; }
    let pedido = PedidoTroca { perfil: perfil.to_string() };
    let Ok(json) = serde_json::to_vec(&pedido) else { return; };
    let tmp = temporario_pedido();
    // Publique somente o JSON completo. Um clique novo pode substituir o
    // anterior ainda pendente, mas nunca o pedido já tomado pelo daemon.
    let Ok(mut arquivo) = fs::OpenOptions::new().write(true).create_new(true)
        .mode(0o600).open(&tmp) else { return; };
    let escrito = arquivo.write_all(&json).is_ok();
    drop(arquivo);
    if !escrito || fs::rename(&tmp, state_path()).is_err() {
        let _ = fs::remove_file(tmp);
    }
}

/// Toma o pedido uma única vez. A renomeação é atômica no mesmo diretório;
/// um pedido publicado depois permanece disponível para o próximo ciclo.
pub fn consumir_pedido_troca() -> Option<PedidoTroca> {
    let tomado = temporario_pedido();
    fs::rename(state_path(), &tomado).ok()?;
    let resultado = fs::read_to_string(&tomado).ok()
        .and_then(|texto| serde_json::from_str(&texto).ok());
    let _ = fs::remove_file(tomado);
    resultado
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::fixture::{definir_env, dir_temporario, travar_env, DirTemporario, EnvFixture};
    use std::sync::MutexGuard;

    struct Rodando {
        _guard: MutexGuard<'static, ()>,
        _env: EnvFixture,
        _dir: DirTemporario,
    }

    fn rodando(nome: &str) -> Rodando {
        let guard = travar_env();
        let dir = dir_temporario(nome);
        let env = definir_env("XDG_RUNTIME_DIR", &dir.0);
        Rodando { _guard: guard, _env: env, _dir: dir }
    }

    #[test]
    fn sem_arquivos_de_runtime_nada_e_lido() {
        let _casa = rodando("vazio");
        assert_eq!(ler_status(), None);
        assert_eq!(consumir_pedido_troca(), None);
    }

    #[test]
    fn status_de_processo_vivo_e_lido_completamente() {
        let _casa = rodando("status-vivo");
        escrever_status(&Status {
            pid: std::process::id(),
            rodando: true,
            dispositivo: Some("mouse-teste".into()),
            no: Some("/dev/hidraw9".into()),
            botoes: 8,
            perfil_ativo: Some("navegador".into()),
            modo_janela: "windowed".into(),
        });
        let st = ler_status().expect("nosso próprio processo está vivo");
        assert!(st.rodando);
        assert_eq!(st.botoes, 8);
        assert_eq!(st.dispositivo.as_deref(), Some("mouse-teste"));
        assert_eq!(st.no.as_deref(), Some("/dev/hidraw9"));
        assert_eq!(st.perfil_ativo.as_deref(), Some("navegador"));
        assert_eq!(st.modo_janela, "windowed");
    }

    #[test]
    fn status_de_processo_morto_ou_sem_pid_e_descartado() {
        let _casa = rodando("status-morto");
        escrever_status(&Status { pid: 0, rodando: true, ..Default::default() });
        assert_eq!(ler_status(), None, "pid 0 nunca é um processo válido");

        escrever_status(&Status { pid: 4_194_304, rodando: true, ..Default::default() });
        assert_eq!(ler_status(), None, "pid improvável não deve existir em /proc");
    }

    #[test]
    fn status_corrompido_e_descartado_sem_panico() {
        let _casa = rodando("status-corrompido");
        fs::create_dir_all(runtime_dir()).unwrap();
        fs::write(status_path(), "não é json").unwrap();
        assert_eq!(ler_status(), None);
    }

    #[test]
    fn pedido_de_troca_ida_e_volta_e_isolado_por_diretorio() {
        let _guard = travar_env();
        let casa_a = dir_temporario("troca-a");
        let casa_b = dir_temporario("troca-b");

        let _env_a = definir_env("XDG_RUNTIME_DIR", &casa_a.0);
        pedir_troca("edicao");
        assert_eq!(
            consumir_pedido_troca().map(|p| p.perfil),
            Some("edicao".into())
        );
        let status_path_a = status_path();
        let state_path_a = state_path();

        let _env_b = definir_env("XDG_RUNTIME_DIR", &casa_b.0);
        assert_eq!(consumir_pedido_troca(), None, "casa B não deve ler o pedido da casa A");
        assert_ne!(state_path_a, state_path());
        assert_ne!(status_path_a, status_path());

        drop(_env_b);
        let _env_a2 = definir_env("XDG_RUNTIME_DIR", &casa_a.0);
        assert_eq!(consumir_pedido_troca(), None, "pedido de A já consumido");
    }

    #[test]
    fn pedido_novo_nao_reaplica_o_anterior() {
        let _casa = rodando("troca-consumida");
        pedir_troca("edicao");
        assert_eq!(consumir_pedido_troca().unwrap().perfil, "edicao");
        assert_eq!(consumir_pedido_troca(), None, "pedido antigo não pode desfazer troca automática");
        pedir_troca("edicao");
        assert_eq!(consumir_pedido_troca().unwrap().perfil, "edicao");
        assert_eq!(consumir_pedido_troca(), None);
    }

    #[test]
    fn pedido_corrompido_nao_impede_o_proximo() {
        let _casa = rodando("troca-corrompida");
        fs::create_dir_all(runtime_dir()).unwrap();
        fs::write(state_path(), "invalido").unwrap();
        assert_eq!(consumir_pedido_troca(), None);
        assert!(!state_path().exists());
        pedir_troca("navegador");
        pedir_troca("desktop");
        assert_eq!(consumir_pedido_troca().unwrap().perfil, "desktop");
        assert_eq!(consumir_pedido_troca(), None);
    }

    #[test]
    fn status_e_pedido_usam_o_mesmo_diretorio_de_runtime() {
        let _casa = rodando("caminhos");
        let base = runtime_dir();
        assert_eq!(status_path(), base.join("status.json"));
        assert_eq!(state_path(), base.join("state.json"));
        assert!(base.starts_with(std::env::temp_dir()));
    }
}
