use std::collections::HashMap;
use std::fs;
use std::io;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, Device, EventType, InputEvent, KeyCode, RelativeAxisCode};
use ponteiro_core::discover::{escanear_mouses, MouseInfo, NOME_VIRTUAL};
use ponteiro_core::model::{builtin_keys, Action, Behavior, Binding, Config, MacroStep};
use ponteiro_core::runtime::{escrever_status, ler_pedido_troca, Status};
use ponteiro_core::storage::{config_path, load_or_create};
use ponteiro_core::{ascii_to_key, key_code, slot_from_evdev_code};

type Vdev = Arc<Mutex<VirtualDevice>>;

struct Compartilhado {
    config: Config,
    perfil_ativo: String,
    layer: u8,
    modo_janela: String,
    dispositivo: Option<String>,
    no: Option<String>,
    botoes: usize,
    ultima_janela: Option<String>,
}

fn main() {
    let cfg = load_or_create();
    let modo = detectar_modo();
    let shared = Arc::new(Mutex::new(Compartilhado {
        perfil_ativo: cfg.ajustes.perfil_ativo.clone(),
        config: cfg,
        layer: 1,
        modo_janela: modo.1,
        dispositivo: None,
        no: None,
        botoes: 0,
        ultima_janela: None,
    }));

    {
        let shared = Arc::clone(&shared);
        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(700));
            sincronizar(&shared);
        });
    }

    loop {
        let mouses = escanear_mouses();
        let Some(info) = mouses.into_iter().next() else {
            let guard = shared.lock().unwrap();
            escrever_status(&Status {
                pid: std::process::id(),
                rodando: true,
                dispositivo: None,
                no: None,
                botoes: 0,
                perfil_ativo: Some(guard.perfil_ativo.clone()),
                modo_janela: guard.modo_janela.clone(),
            });
            drop(guard);
            thread::sleep(Duration::from_millis(1500));
            if let Ok(text) = fs::read_to_string(config_path()) {
                if let Ok(novo) = serde_json::from_str::<Config>(&text) {
                    shared.lock().unwrap().config = novo;
                }
            }
            continue;
        };
        if let Err(e) = rodar_dispositivo(&info, &shared) {
            eprintln!("ponteirod: {} ({}) — {}", info.no, info.nome, e);
        }
        {
            let mut guard = shared.lock().unwrap();
            guard.dispositivo = None;
            guard.no = None;
            guard.botoes = 0;
            guard.layer = 1;
            escrever_status(&status_atual(&guard));
        }
        thread::sleep(Duration::from_millis(900));
    }
}

fn status_atual(guard: &Compartilhado) -> Status {
    Status {
        pid: std::process::id(),
        rodando: true,
        dispositivo: guard.dispositivo.clone(),
        no: guard.no.clone(),
        botoes: guard.botoes,
        perfil_ativo: Some(guard.perfil_ativo.clone()),
        modo_janela: guard.modo_janela.clone(),
    }
}

fn detectar_modo() -> (String, String) {
    let tipo = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    let tem_display = std::env::var("DISPLAY").map(|v| !v.is_empty()).unwrap_or(false);
    if tipo.eq_ignore_ascii_case("x11") && tem_display {
        ("x11".into(), "janela ativa via X11".into())
    } else if tipo.eq_ignore_ascii_case("wayland") {
        ("wayland".into(), "Wayland: troca automática limitada pelo compositor".into())
    } else if tem_display {
        ("x11".into(), "janela ativa via X11".into())
    } else {
        ("manual".into(), "sem sessão gráfica detectada".into())
    }
}

fn sincronizar(shared: &Arc<Mutex<Compartilhado>>) {
    let mut guard = shared.lock().unwrap();
    if let Ok(text) = fs::read_to_string(config_path()) {
        if let Ok(novo) = serde_json::from_str::<Config>(&text) {
            if novo != guard.config {
                guard.config = novo;
                if guard.config.perfil(&guard.perfil_ativo).is_none() {
                    guard.perfil_ativo = guard.config.ajustes.perfil_ativo.clone();
                }
            }
        }
    }
    if let Some(pedido) = ler_pedido_troca() {
        if guard.config.perfil(&pedido.perfil).is_some() && guard.perfil_ativo != pedido.perfil {
            guard.perfil_ativo = pedido.perfil;
        }
    }
    if guard.modo_janela == "x11" {
        if let Some(classe) = janela_ativa_x11() {
            // Só troca o perfil quando a janela em foco muda, para não desfazer
            // uma escolha manual feita na interface enquanto o foco continua igual.
            if guard.ultima_janela.as_deref() != Some(classe.as_str()) {
                guard.ultima_janela = Some(classe.clone());
                let candidato = guard
                    .config
                    .perfis
                    .iter()
                    .find(|p| p.automatico && p.classes.iter().any(|c| !c.is_empty() && classe.contains(&c.to_ascii_lowercase())))
                    .map(|p| p.id.clone());
                if let Some(id) = candidato {
                    guard.perfil_ativo = id;
                } else {
                    guard.perfil_ativo = guard.config.ajustes.perfil_ativo.clone();
                }
            }
        }
    }
    escrever_status(&status_atual(&guard));
}

fn janela_ativa_x11() -> Option<String> {
    let saida = Command::new("xprop").args(["-root", "_NET_ACTIVE_WINDOW"]).output().ok()?;
    if !saida.status.success() {
        return None;
    }
    let texto = String::from_utf8_lossy(&saida.stdout);
    let id = texto.split('#').nth(1)?.trim().split(',').next()?.trim().to_string();
    if id.is_empty() || id == "0x0" {
        return None;
    }
    let saida = Command::new("xprop").args(["-id", &id, "WM_CLASS"]).output().ok()?;
    if !saida.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&saida.stdout).to_ascii_lowercase())
}

fn montar_virtual() -> io::Result<Vdev> {
    let mut keys = AttributeSet::<KeyCode>::new();
    for k in (1u16..=248).chain([272, 273, 274, 275, 276, 277, 278, 279]) {
        keys.insert(KeyCode(k));
    }
    let mut rel = AttributeSet::<RelativeAxisCode>::new();
    for r in [
        RelativeAxisCode::REL_X,
        RelativeAxisCode::REL_Y,
        RelativeAxisCode::REL_WHEEL,
        RelativeAxisCode::REL_HWHEEL,
        RelativeAxisCode::REL_WHEEL_HI_RES,
        RelativeAxisCode::REL_HWHEEL_HI_RES,
    ] {
        rel.insert(r);
    }
    let dev = evdev::uinput::VirtualDeviceBuilder::new()?
        .name(NOME_VIRTUAL)
        .with_keys(&keys)?
        .with_relative_axes(&rel)?
        .build()?;
    Ok(Arc::new(Mutex::new(dev)))
}

fn rodar_dispositivo(info: &MouseInfo, shared: &Arc<Mutex<Compartilhado>>) -> io::Result<()> {
    let mut dev = Device::open(&info.caminho)?;
    let vdev = montar_virtual()?;
    dev.grab()?;
    {
        let mut guard = shared.lock().unwrap();
        guard.dispositivo = Some(info.nome.clone());
        guard.no = Some(info.no.clone());
        guard.botoes = info.botoes;
        guard.layer = 1;
        escrever_status(&status_atual(&guard));
    }
    eprintln!(
        "ponteirod: {} conectado em {} ({} botões, perfil {})",
        info.nome,
        info.no,
        info.botoes,
        shared.lock().unwrap().perfil_ativo
    );

    let mut held_keys: HashMap<&'static str, Vec<u16>> = HashMap::new();
    let mut toggles: HashMap<String, bool> = HashMap::new();
    let mut repeat_flags: HashMap<String, Arc<AtomicBool>> = HashMap::new();
    let mut layer2_slot: Option<&'static str> = None;

    loop {
        let eventos: Vec<InputEvent> = dev.fetch_events()?.collect();
        if eventos.is_empty() {
            if !std::path::Path::new(&info.caminho).exists() {
                break;
            }
            continue;
        }
        for ev in eventos {
            match ev.event_type() {
                EventType::KEY => {
                    let code = ev.code();
                    let value = ev.value();
                    if let Some(slot) = slot_from_evdev_code(code) {
                        tratar_botao(
                            slot,
                            value,
                            &vdev,
                            shared,
                            &mut held_keys,
                            &mut toggles,
                            &mut repeat_flags,
                            &mut layer2_slot,
                        )?;
                    } else {
                        vdev.lock().unwrap().emit(&[ev])?;
                    }
                }
                EventType::RELATIVE => {
                    let code = ev.code();
                    let value = ev.value();
                    if code == RelativeAxisCode::REL_WHEEL.0 {
                        let slot = if value > 0 { "wheel_up" } else { "wheel_down" };
                        tratar_roda(slot, value, &vdev, shared, &mut held_keys)?;
                    } else {
                        vdev.lock().unwrap().emit(&[ev])?;
                    }
                }
                _ => {}
            }
        }
    }
    let _ = dev.ungrab();
    Ok(())
}

fn binding_para(shared: &Arc<Mutex<Compartilhado>>, slot: &str) -> (Binding, u8) {
    let guard = shared.lock().unwrap();
    let perfil = guard
        .config
        .perfil(&guard.perfil_ativo)
        .or_else(|| guard.config.perfis.first());
    let layer = guard.layer;
    if let Some(p) = perfil {
        if let Some(b) = p.mapa(layer).get(slot).cloned() {
            return (b, layer);
        }
        if layer == 2 {
            if let Some(b) = p.mapa(1).get(slot).cloned() {
                return (b, 1);
            }
        }
    }
    (Binding::default(), layer)
}

#[allow(clippy::too_many_arguments)]
fn tratar_botao(
    slot: &'static str,
    value: i32,
    vdev: &Vdev,
    shared: &Arc<Mutex<Compartilhado>>,
    held_keys: &mut HashMap<&'static str, Vec<u16>>,
    toggles: &mut HashMap<String, bool>,
    repeat_flags: &mut HashMap<String, Arc<AtomicBool>>,
    layer2_slot: &mut Option<&'static str>,
) -> io::Result<()> {
    if value == 0 && *layer2_slot == Some(slot) {
        *layer2_slot = None;
        shared.lock().unwrap().layer = 1;
        return Ok(());
    }
    let (binding, _) = binding_para(shared, slot);
    if value == 1 {
        if binding.acao == Action::Layer2Hold {
            *layer2_slot = Some(slot);
            shared.lock().unwrap().layer = 2;
            return Ok(());
        }
        match binding.comportamento {
            Behavior::Once => executar(&binding.acao, vdev, shared, Some(slot), held_keys)?,
            Behavior::Repeat => {
                if let Some(old) = repeat_flags.remove(slot) {
                    old.store(true, Ordering::SeqCst);
                }
                let stop = Arc::new(AtomicBool::new(false));
                repeat_flags.insert(slot.to_string(), Arc::clone(&stop));
                let config = shared.lock().unwrap().config.clone();
                let acao = binding.acao.clone();
                let vdev = Arc::clone(vdev);
                thread::spawn(move || {
                    for _ in 0..600 {
                        if stop.load(Ordering::SeqCst) {
                            break;
                        }
                        if let Ok(mut guard) = vdev.lock() {
                            let _ = executar_simples(&acao, &mut guard, &config);
                        }
                        thread::sleep(Duration::from_millis(90));
                    }
                });
            }
            Behavior::Toggle => {
                let ligado = toggles.entry(slot.to_string()).or_insert(false);
                if *ligado {
                    *ligado = false;
                    soltar_chaves(vdev, held_keys, slot)?;
                } else {
                    *ligado = true;
                    if let Some(codes) = codigos_pressionar(&binding.acao) {
                        let mut guard = vdev.lock().unwrap();
                        for c in &codes {
                            emit_key(&mut guard, *c, 1)?;
                        }
                        held_keys.insert(slot, codes);
                    }
                }
            }
        }
    } else if value == 0 {
        if let Some(flag) = repeat_flags.remove(slot) {
            flag.store(true, Ordering::SeqCst);
        }
        if binding.comportamento != Behavior::Toggle {
            soltar_chaves(vdev, held_keys, slot)?;
        }
    }
    Ok(())
}

fn nomes_pressionar(acao: &Action) -> Option<Vec<String>> {
    match acao {
        Action::Shortcut { teclas } => Some(teclas.clone()),
        Action::Builtin { acao } => builtin_keys(acao),
        _ => None,
    }
}

fn codigos_pressionar(acao: &Action) -> Option<Vec<u16>> {
    let codes: Vec<u16> = nomes_pressionar(acao)?
        .iter()
        .filter_map(|n| key_code(n))
        .collect();
    if codes.is_empty() {
        None
    } else {
        Some(codes)
    }
}

fn soltar_chaves(vdev: &Vdev, held_keys: &mut HashMap<&'static str, Vec<u16>>, slot: &str) -> io::Result<()> {
    if let Some(codes) = held_keys.remove(slot) {
        let mut guard = vdev.lock().unwrap();
        for c in codes.iter().rev() {
            emit_key(&mut guard, *c, 0)?;
        }
    }
    Ok(())
}

fn tratar_roda(
    slot: &'static str,
    value: i32,
    vdev: &Vdev,
    shared: &Arc<Mutex<Compartilhado>>,
    held_keys: &mut HashMap<&'static str, Vec<u16>>,
) -> io::Result<()> {
    let (binding, _) = binding_para(shared, slot);
    match binding.acao {
        Action::None => Ok(()),
        Action::Scroll { dy, dx } => {
            let mut guard = vdev.lock().unwrap();
            let v = dy.saturating_mul(value.signum() as i8);
            if v != 0 {
                emit_rel(&mut guard, RelativeAxisCode::REL_WHEEL, v as i32)?;
            }
            if dx != 0 {
                emit_rel(&mut guard, RelativeAxisCode::REL_HWHEEL, (dx as i32).saturating_mul(value.signum()))?;
            }
            Ok(())
        }
        _ => executar(&binding.acao, vdev, shared, Some(slot), held_keys),
    }
}

fn executar(
    acao: &Action,
    vdev: &Vdev,
    shared: &Arc<Mutex<Compartilhado>>,
    slot: Option<&'static str>,
    held_keys: &mut HashMap<&'static str, Vec<u16>>,
) -> io::Result<()> {
    match acao {
        Action::Shortcut { .. } | Action::Builtin { .. } => {
            if let Some(codes) = codigos_pressionar(acao) {
                let mut guard = vdev.lock().unwrap();
                for c in &codes {
                    emit_key(&mut guard, *c, 1)?;
                }
                if let Some(s) = slot {
                    held_keys.insert(s, codes);
                }
            }
            Ok(())
        }
        Action::Click { botao, duplo } => {
            let code = botao_code(botao);
            let vezes = if *duplo { 2 } else { 1 };
            let mut guard = vdev.lock().unwrap();
            for i in 0..vezes {
                emit_key(&mut guard, code, 1)?;
                thread::sleep(Duration::from_millis(18));
                emit_key(&mut guard, code, 0)?;
                if i + 1 < vezes {
                    thread::sleep(Duration::from_millis(55));
                }
            }
            Ok(())
        }
        Action::Scroll { dy, dx } => {
            let mut guard = vdev.lock().unwrap();
            if *dy != 0 {
                emit_rel(&mut guard, RelativeAxisCode::REL_WHEEL, *dy as i32)?;
            }
            if *dx != 0 {
                emit_rel(&mut guard, RelativeAxisCode::REL_HWHEEL, *dx as i32)?;
            }
            Ok(())
        }
        Action::Text { texto } => {
            let mut guard = vdev.lock().unwrap();
            digitar(&mut guard, texto)
        }
        Action::Macro { macro_id } => {
            let passos = {
                let guard = shared.lock().unwrap();
                guard
                    .config
                    .macros
                    .iter()
                    .find(|m| &m.id == macro_id)
                    .map(|m| m.passos.clone())
            };
            let Some(passos) = passos else { return Ok(()) };
            let mut guard = vdev.lock().unwrap();
            executar_macro_simples(&mut guard, &passos)
        }
        Action::Command { comando } => {
            if !comando.trim().is_empty() {
                let _ = Command::new("sh").arg("-c").arg(comando).spawn();
            }
            Ok(())
        }
        Action::Open { alvo } => {
            if !alvo.trim().is_empty() {
                let _ = Command::new("xdg-open").arg(alvo.trim()).spawn();
            }
            Ok(())
        }
        Action::None | Action::Layer2Hold => Ok(()),
    }
}

fn executar_macro_simples(vdev: &mut VirtualDevice, passos: &[MacroStep]) -> io::Result<()> {
    for passo in passos {
        match passo {
            MacroStep::Key { teclas } => {
                let codes: Vec<u16> = teclas.iter().filter_map(|n| key_code(n)).collect();
                for c in &codes {
                    emit_key(vdev, *c, 1)?;
                }
                thread::sleep(Duration::from_millis(18));
                for c in codes.iter().rev() {
                    emit_key(vdev, *c, 0)?;
                }
            }
            MacroStep::Text { texto } => digitar(vdev, texto)?,
            MacroStep::Delay { ms } => thread::sleep(Duration::from_millis((*ms).min(10_000) as u64)),
            MacroStep::Click { botao } => {
                let code = botao_code(botao);
                emit_key(vdev, code, 1)?;
                thread::sleep(Duration::from_millis(18));
                emit_key(vdev, code, 0)?;
            }
        }
        thread::sleep(Duration::from_millis(12));
    }
    Ok(())
}

fn executar_simples(acao: &Action, vdev: &mut VirtualDevice, config: &Config) -> io::Result<()> {
    match acao {
        Action::Shortcut { .. } | Action::Builtin { .. } => {
            if let Some(codes) = codigos_pressionar(acao) {
                for c in &codes {
                    emit_key(vdev, *c, 1)?;
                }
                thread::sleep(Duration::from_millis(22));
                for c in codes.iter().rev() {
                    emit_key(vdev, *c, 0)?;
                }
            }
            Ok(())
        }
        Action::Click { botao, duplo } => {
            let code = botao_code(botao);
            for _ in 0..if *duplo { 2 } else { 1 } {
                emit_key(vdev, code, 1)?;
                emit_key(vdev, code, 0)?;
            }
            Ok(())
        }
        Action::Scroll { dy, dx } => {
            if *dy != 0 {
                emit_rel(vdev, RelativeAxisCode::REL_WHEEL, *dy as i32)?;
            }
            if *dx != 0 {
                emit_rel(vdev, RelativeAxisCode::REL_HWHEEL, *dx as i32)?;
            }
            Ok(())
        }
        Action::Macro { macro_id } => {
            if let Some(m) = config.macros.iter().find(|m| &m.id == macro_id) {
                executar_macro_simples(vdev, &m.passos)?;
            }
            Ok(())
        }
        Action::Text { texto } => digitar(vdev, texto),
        Action::Command { comando } => {
            if !comando.trim().is_empty() {
                let _ = Command::new("sh").arg("-c").arg(comando).spawn();
            }
            Ok(())
        }
        Action::Open { alvo } => {
            if !alvo.trim().is_empty() {
                let _ = Command::new("xdg-open").arg(alvo.trim()).spawn();
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn botao_code(botao: &str) -> u16 {
    match botao {
        "right" => 273,
        "middle" => 274,
        "side" => 275,
        "extra" => 276,
        _ => 272,
    }
}

fn emit_key(vdev: &mut VirtualDevice, code: u16, value: i32) -> io::Result<()> {
    vdev.emit(&[
        InputEvent::new(EventType::KEY.0, code, value),
        InputEvent::new(EventType::SYNCHRONIZATION.0, 0, 0),
    ])
}

fn emit_rel(vdev: &mut VirtualDevice, code: RelativeAxisCode, value: i32) -> io::Result<()> {
    vdev.emit(&[
        InputEvent::new(EventType::RELATIVE.0, code.0, value),
        InputEvent::new(EventType::SYNCHRONIZATION.0, 0, 0),
    ])
}

fn colar_texto(vdev: &mut VirtualDevice, texto: &str) -> io::Result<()> {
    let wayland = std::env::var("WAYLAND_DISPLAY").map(|v| !v.is_empty()).unwrap_or(false);
    let mut tentativas: Vec<(&str, Vec<&str>)> = Vec::new();
    if wayland {
        tentativas.push(("wl-copy", vec![]));
    }
    tentativas.push(("xclip", vec!["-selection", "clipboard"]));
    tentativas.push(("xsel", vec!["--clipboard", "--input"]));
    for (cmd, args) in tentativas {
        let Ok(mut child) = Command::new(cmd)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            if stdin.write_all(texto.as_bytes()).is_err() {
                let _ = child.wait();
                continue;
            }
        }
        if child.wait().map(|s| s.success()).unwrap_or(false) {
            emit_key(vdev, 29, 1)?;
            emit_key(vdev, 47, 1)?;
            thread::sleep(Duration::from_millis(25));
            emit_key(vdev, 47, 0)?;
            emit_key(vdev, 29, 0)?;
            return Ok(());
        }
    }
    Err(io::Error::new(io::ErrorKind::NotFound, "sem ferramenta de área de transferência"))
}

fn digitar(vdev: &mut VirtualDevice, texto: &str) -> io::Result<()> {
    let shift = 42u16;
    // Texto com acentos ou outros caracteres fora do layout US vai pela área
    // de transferência, para funcionar no teclado ABNT2 sem adivinhar dead keys.
    if texto.chars().any(|c| ascii_to_key(c).is_none()) && colar_texto(vdev, texto).is_ok() {
        return Ok(());
    }
    for ch in texto.chars() {
        let Some((code, precisa_shift)) = ascii_to_key(ch) else {
            continue;
        };
        if precisa_shift {
            emit_key(vdev, shift, 1)?;
        }
        emit_key(vdev, code, 1)?;
        emit_key(vdev, code, 0)?;
        if precisa_shift {
            emit_key(vdev, shift, 0)?;
        }
        thread::sleep(Duration::from_millis(6));
    }
    Ok(())
}
