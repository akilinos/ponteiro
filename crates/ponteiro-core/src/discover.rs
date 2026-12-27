use evdev::{Device, KeyCode, RelativeAxisCode};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct MouseInfo {
    pub caminho: PathBuf,
    pub no: String,
    pub nome: String,
    pub botoes: usize,
    pub codes: Vec<u16>,
}

pub const NOME_VIRTUAL: &str = "Ponteiro Virtual";

fn contar_botoes(dev: &Device) -> Option<(usize, Vec<u16>)> {
    let keys = dev.supported_keys()?;
    let rel = dev.supported_relative_axes()?;
    if !(rel.contains(RelativeAxisCode::REL_X) && rel.contains(RelativeAxisCode::REL_Y)) {
        return None;
    }
    if !keys.contains(KeyCode::BTN_LEFT) {
        return None;
    }
    let mut codes = Vec::new();
    for k in [
        KeyCode::BTN_LEFT,
        KeyCode::BTN_RIGHT,
        KeyCode::BTN_MIDDLE,
        KeyCode::BTN_SIDE,
        KeyCode::BTN_EXTRA,
        KeyCode::BTN_FORWARD,
        KeyCode::BTN_BACK,
        KeyCode::BTN_TASK,
    ] {
        if keys.contains(k) {
            codes.push(k.0);
        }
    }
    let tem_roda = rel.contains(RelativeAxisCode::REL_WHEEL);
    let total = codes.len() + if tem_roda { 2 } else { 0 };
    Some((total, codes))
}

pub fn escanear_mouses() -> Vec<MouseInfo> {
    let mut encontrados = Vec::new();
    for (caminho, dev) in evdev::enumerate() {
        let nome = dev.name().unwrap_or("Dispositivo sem nome").to_string();
        if nome.starts_with(NOME_VIRTUAL) {
            continue;
        }
        if let Some((botoes, codes)) = contar_botoes(&dev) {
            if botoes < 3 {
                continue;
            }
            let no = caminho
                .file_name()
                .map(|s| format!("/dev/input/{}", s.to_string_lossy()))
                .unwrap_or_else(|| caminho.to_string_lossy().to_string());
            encontrados.push(MouseInfo {
                caminho,
                no,
                nome,
                botoes,
                codes,
            });
        }
    }
    encontrados.sort_by(|a, b| a.no.cmp(&b.no));
    encontrados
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
