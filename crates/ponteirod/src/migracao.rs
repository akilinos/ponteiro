//! Reconhece vestígios do daemon antigo sem iniciar, remover ou encerrar nada.
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const AVISO: &str = "Versão antiga detectada. Encerre o ponteirod antigo e desative seu início automático; mova o binário e a unidade antigos conforme o guia antes de continuar.";

fn bloqueio() -> io::Error {
    io::Error::new(io::ErrorKind::AlreadyExists, AVISO)
}

fn recusar_itens(caminhos: &[PathBuf], proc: &Path) -> io::Result<()> {
    for p in caminhos {
        match fs::symlink_metadata(p) {
            Ok(_) => return Err(bloqueio()),
            Err(e)
                if e.kind() == io::ErrorKind::NotFound
                    || e.kind() == io::ErrorKind::NotADirectory => {}
            Err(e) => return Err(e),
        }
    }
    for entrada in fs::read_dir(proc)? {
        let p = entrada?;
        if !p
            .file_name()
            .as_encoded_bytes()
            .iter()
            .all(u8::is_ascii_digit)
        {
            continue;
        }
        // comm do legado cabe no limite Linux; não ler argumentos/ambiente.
        if fs::read(p.path().join("comm")).is_ok_and(|n| n == b"ponteirod\n") {
            return Err(bloqueio());
        }
    }
    Ok(())
}

pub fn verificar() -> io::Result<()> {
    let home =
        PathBuf::from(env::var_os("HOME").ok_or_else(|| io::Error::other("HOME indisponível."))?);
    let mut caminhos = vec![
        home.join(".local/bin/ponteirod"),
        env::current_exe()?.with_file_name("ponteirod"),
    ];
    if let Some(path) = env::var_os("PATH") {
        caminhos.extend(
            env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("ponteirod")),
        );
    }
    let mut configs = vec![home.join(".config"), PathBuf::from("/etc/xdg")];
    if let Some(p) = env::var_os("XDG_CONFIG_HOME") {
        configs.push(p.into());
    }
    if let Some(p) = env::var_os("XDG_CONFIG_DIRS") {
        configs.extend(env::split_paths(&p));
    }
    let mut units = vec![
        home.join(".local/share/systemd/user"),
        PathBuf::from("/etc/systemd/user"),
        PathBuf::from("/usr/lib/systemd/user"),
        PathBuf::from("/usr/local/lib/systemd/user"),
    ];
    for d in configs.into_iter().filter(|p| p.is_absolute()) {
        caminhos.push(d.join("autostart/ponteirod.desktop"));
        units.push(d.join("systemd/user"));
    }
    if let Some(p) = env::var_os("XDG_RUNTIME_DIR") {
        let r = PathBuf::from(p);
        units.extend([r.join("systemd/user"), r.join("systemd/transient")]);
    }
    for d in units {
        for nome in [
            "ponteirod.service",
            "default.target.wants/ponteirod.service",
            "graphical-session.target.wants/ponteirod.service",
        ] {
            caminhos.push(d.join(nome));
        }
    }
    recusar_itens(&caminhos, Path::new("/proc"))
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::os::unix::fs::symlink;
    #[test]
    fn nao_ativa_com_binario_unidade_pendente_ou_processo_legado() {
        let tmp = env::temp_dir().join(format!("ponteiro-migracao-{}", std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let proc = tmp.join("proc");
        fs::create_dir_all(proc.join("123")).unwrap();
        fs::write(proc.join("123/comm"), "ponteirod-sessao\n").unwrap();
        let unit = tmp.join("ponteirod.service");
        assert!(recusar_itens(&[unit.clone()], &proc).is_ok());
        symlink(tmp.join("unidade-ausente"), &unit).unwrap();
        assert!(recusar_itens(&[unit.clone()], &proc).is_err());
        fs::remove_file(&unit).unwrap();
        fs::write(&unit, "unidade antiga").unwrap();
        assert!(recusar_itens(&[unit], &proc).is_err());
        fs::write(proc.join("123/comm"), "ponteirod\n").unwrap();
        assert!(recusar_itens(&[], &proc).is_err());
        fs::remove_dir_all(tmp).unwrap();
    }
}
