use evdev::{Device, KeyCode, RelativeAxisCode};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Debug, Clone)]
pub struct MouseInfo {
    pub caminho: PathBuf,
    pub no: String,
    pub nome: String,
    pub botoes: usize,
    pub codes: Vec<u16>,
    pub instancia: String,
}

pub const NOME_VIRTUAL: &str = "Ponteiro Virtual";

fn erro(texto: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, texto)
}

fn no_evento(path: &Path) -> bool {
    path.parent() == Some(Path::new("/dev/input"))
        && path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("event"))
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

// O sysfs apresenta palavras hexadecimais da mais significativa para a menos.
fn bits(campo: &str) -> Option<Vec<u16>> {
    let mut ativos = Vec::new();
    for (indice, grupo) in campo.split_whitespace().rev().enumerate() {
        let palavra = usize::from_str_radix(grupo, 16).ok()?;
        for bit in 0..usize::BITS {
            if (palavra >> bit) & 1 == 1 {
                ativos.push(u16::try_from(indice * usize::BITS as usize + bit as usize).ok()?);
            }
        }
    }
    Some(ativos)
}

// Não tomar teclados, touchpads ou interfaces compostas cujos eventos o daemon não reproduz.
fn suportado(nome: &str, keys: &[u16], rel: &[u16], absoluto: bool) -> bool {
    !nome.starts_with(NOME_VIRTUAL)
        && !absoluto
        && keys.contains(&KeyCode::BTN_LEFT.0)
        && keys.iter().all(|k| (272..=279).contains(k))
        && rel.contains(&RelativeAxisCode::REL_X.0)
        && rel.contains(&RelativeAxisCode::REL_Y.0)
        && rel.iter().all(|r| matches!(r, 0 | 1 | 6 | 8 | 11 | 12))
}

fn instancia(meta: &fs::Metadata) -> String {
    format!(
        "{}:{}:{}:{}:{}",
        meta.dev(),
        meta.ino(),
        meta.rdev(),
        meta.ctime(),
        meta.ctime_nsec()
    )
}

fn descrever(caminho: PathBuf, nome: String, keys: Vec<u16>, rel: &[u16], id: String) -> MouseInfo {
    let botoes = keys.len()
        + if rel.contains(&RelativeAxisCode::REL_WHEEL.0) {
            2
        } else {
            0
        };
    MouseInfo {
        no: caminho.to_string_lossy().into_owned(),
        caminho,
        nome,
        botoes,
        codes: keys,
        instancia: id,
    }
}

fn candidato(evento: fs::DirEntry) -> Option<MouseInfo> {
    let caminho = Path::new("/dev/input").join(evento.file_name());
    if !no_evento(&caminho) {
        return None;
    }
    let meta = fs::symlink_metadata(&caminho).ok()?;
    if !meta.file_type().is_char_device() {
        return None;
    }
    let d = evento.path().join("device");
    let nome = fs::read_to_string(d.join("name")).ok()?.trim().to_string();
    let capacidades = |k| bits(&fs::read_to_string(d.join("capabilities").join(k)).ok()?);
    let keys = capacidades("key")?;
    let rel = capacidades("rel")?;
    if !suportado(&nome, &keys, &rel, !capacidades("abs")?.is_empty()) {
        return None;
    }
    Some(descrever(caminho, nome, keys, &rel, instancia(&meta)))
}

/// A descoberta consulta metadados do kernel: não abre nenhum fluxo de eventos.
pub fn escanear_mouses() -> Vec<MouseInfo> {
    let mut v: Vec<_> = fs::read_dir("/sys/class/input")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(candidato)
        .collect();
    v.sort_by(|a, b| a.no.cmp(&b.no));
    v
}

/// A validação e a captura usam a mesma descrição de arquivo; não procurar substituto.
pub fn abrir_escolhido(caminho: &Path, esperado: &str) -> io::Result<(Device, MouseInfo)> {
    if !no_evento(caminho) {
        return Err(erro(
            "Seleção inválida. Detecte e escolha o mouse novamente.",
        ));
    }
    let f = fs::File::open(caminho)?;
    let meta = f.metadata()?;
    if !meta.file_type().is_char_device() || instancia(&meta) != esperado {
        return Err(erro("O dispositivo mudou. Detecte e escolha novamente."));
    }
    let d = Device::from_fd(f.into())?;
    let nome = d.name().unwrap_or_default().to_string();
    let keys: Vec<_> = d
        .supported_keys()
        .into_iter()
        .flat_map(|s| s.iter())
        .map(|k| k.0)
        .collect();
    let rel: Vec<_> = d
        .supported_relative_axes()
        .into_iter()
        .flat_map(|s| s.iter())
        .map(|k| k.0)
        .collect();
    if !suportado(&nome, &keys, &rel, d.supported_absolute_axes().is_some()) {
        return Err(erro("Este dispositivo não é um mouse relativo compatível."));
    }
    Ok((
        d,
        descrever(caminho.to_owned(), nome, keys, &rel, esperado.into()),
    ))
}

#[cfg(test)]
mod testes_selecao {
    use super::*;
    #[test]
    fn somente_mouse_relativo_sem_teclado_ou_superficie_absoluta() {
        assert!(suportado("Mouse", &[272, 273], &[0, 1, 8], false));
        assert!(!suportado("Mouse + teclado", &[30, 272], &[0, 1], false));
        assert!(!suportado("Touchpad", &[272], &[0, 1], true));
        assert!(!suportado(NOME_VIRTUAL, &[272], &[0, 1], false));
        assert!(!suportado("Volume", &[272], &[8], false));
        assert!(!suportado("Disco", &[272], &[0, 1, 7], false));
    }
    #[test]
    fn traduz_capacidades_de_mais_de_uma_palavra_do_kernel() {
        assert_eq!(bits("1 00000003"), Some(vec![0, 1, usize::BITS as u16]));
        assert_eq!(bits("g"), None);
    }
    #[test]
    fn rejeita_caminhos_nao_selecionaveis_antes_de_abrir() {
        for s in [
            "/dev/uinput",
            "event2",
            "/dev/input/event",
            "/dev/input/event4/../event2",
            "/dev/input/by-id/a",
        ] {
            assert!(abrir_escolhido(Path::new(s), "").is_err());
        }
        assert!(no_evento(Path::new("/dev/input/event12")));
    }
}

pub fn codigo_bt_label(code: u16) -> &'static str {
    match code {
        272 => "BTN_LEFT",
        273 => "BTN_RIGHT",
        274 => "BTN_MIDDLE",
        275 => "BTN_SIDE",
        276 => "BTN_EXTRA",
        277 => "BTN_FORWARD",
        278 => "BTN_BACK",
        279 => "BTN_TASK",
        _ => "BTN",
    }
}
