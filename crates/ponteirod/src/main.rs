mod migracao;
mod sessao;

use std::collections::HashMap;
use std::fs;
use std::io;
use std::io::Write;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, Device, EventType, InputEvent, KeyCode, RelativeAxisCode};
use ponteiro_core::discover::{abrir_escolhido, MouseInfo, NOME_VIRTUAL};
use ponteiro_core::model::{builtin_keys, Action, Behavior, Binding, Config, MacroStep};
use ponteiro_core::runtime::{escrever_status, consumir_pedido_troca, PedidoTroca, Status};
use ponteiro_core::storage::config_path;
use ponteiro_core::{ascii_to_key, key_code, slot_from_evdev_code};

type Vdev = Arc<Mutex<VirtualDevice>>;

struct Compartilhado {
    config: Config,
    perfil_ativo: String,
    layer: u8,
    modo_janela: ModoJanela,
    dispositivo: Option<String>,
    no: Option<String>,
    botoes: usize,
    ultima_janela: Option<String>,
}

fn main() {
    if let Err(e) = iniciar() {
        eprintln!("Ponteiro: {e}");
        std::process::exit(match e.kind() {
            io::ErrorKind::PermissionDenied => 13,
            io::ErrorKind::AlreadyExists => 73,
            io::ErrorKind::InvalidData => 65,
            _ => 1,
        });
    }
}

fn iniciar() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--verificar-migracao"] { return migracao::verificar(); }
    let [modo, no, instancia] = args.as_slice() else {
        return Err(io::Error::other("Abra o aplicativo Ponteiro. Detecte e selecione um mouse antes de iniciar."));
    };
    if modo != "--sessao" || !fs::metadata("/proc/self/fd/0")?.file_type().is_fifo() {
        return Err(io::Error::other("Inicie a sessão pela interface do Ponteiro."));
    }
    let cfg = ponteiro_core::protocolo::receber(io::stdin())?;
    migracao::verificar()?;
    ponteiro_core::protocolo::conferir(&config_path(), &cfg)?;
    // Encerrar a interface (inclusive por falha) fecha o pipe. O kernel libera
    // o grab e remove o dispositivo virtual ao encerrar todo o processo.
    thread::spawn(|| {
        let fim = sessao::supervisionar(io::stdin(), Duration::from_secs(15));
        std::process::exit(if fim == sessao::Fim::Expirada { 75 } else { 0 });
    });
    let dir = std::env::var_os("XDG_RUNTIME_DIR").filter(|p| !p.is_empty())
        .ok_or_else(|| io::Error::other("Sessão gráfica sem diretório de execução."))?;
    let meta = fs::symlink_metadata(&dir)?;
    if !Path::new(&dir).is_absolute() || !meta.is_dir() || meta.uid() != fs::metadata("/proc/self")?.uid() || meta.mode() & 0o077 != 0 {
        return Err(io::Error::other("O diretório de sessão deve ser privado e pertencer ao usuário."));
    }
    let trava = fs::OpenOptions::new().write(true).create(true).truncate(false).mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(Path::new(&dir).join("ponteiro-sessao.lock"))?;
    let meta_trava = trava.metadata()?;
    if !meta_trava.is_file() || meta_trava.nlink() != 1 || meta_trava.uid() != meta.uid() {
        return Err(io::Error::other("Trava de sessão inválida."));
    }
    trava.try_lock().map_err(|_| io::Error::other("Já existe uma sessão do Ponteiro. Pare-a antes de iniciar outra."))?;
    let _ = fs::remove_file(ponteiro_core::storage::status_path());
    let (dev, info) = abrir_escolhido(Path::new(no), instancia)?;
    let modo = detectar_modo();
    let shared = Arc::new(Mutex::new(Compartilhado {
        perfil_ativo: cfg.ajustes.perfil_ativo.clone(),
        config: cfg,
        layer: 1,
        modo_janela: modo,
        dispositivo: None,
        no: None,
        botoes: 0,
        ultima_janela: None,
    }));

    // Uma desconexão encerra esta sessão: nunca capturar outro mouse.
    rodar_dispositivo(dev, &info, &shared)
}

fn status_atual(guard: &Compartilhado) -> Status {
    Status {
        pid: std::process::id(),
        rodando: true,
        dispositivo: guard.dispositivo.clone(),
        no: guard.no.clone(),
        botoes: guard.botoes,
        perfil_ativo: Some(guard.perfil_ativo.clone()),
        modo_janela: guard.modo_janela.descricao().into(),
    }
}

// O modo técnico não é o texto traduzido exibido na interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModoJanela { X11, Wayland, Manual }

impl ModoJanela {
    fn descricao(self) -> &'static str {
        match self {
            Self::X11 => "janela ativa via X11",
            Self::Wayland => "Wayland: troca automática limitada pelo compositor",
            Self::Manual => "sem sessão gráfica detectada",
        }
    }
}

fn modo_da_sessao(tipo: &str, tem_display: bool, tem_wayland: bool) -> ModoJanela {
    if tipo.eq_ignore_ascii_case("wayland") || (!tipo.eq_ignore_ascii_case("x11") && tem_wayland) {
        ModoJanela::Wayland
    } else if tem_display {
        ModoJanela::X11
    } else {
        ModoJanela::Manual
    }
}

fn detectar_modo() -> ModoJanela {
    let tipo = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    let tem_display = std::env::var("DISPLAY").is_ok_and(|v| !v.is_empty());
    let tem_wayland = std::env::var("WAYLAND_DISPLAY").is_ok_and(|v| !v.is_empty());
    modo_da_sessao(&tipo, tem_display, tem_wayland)
}

#[derive(Debug, PartialEq, Eq)]
struct Janela { id: String, classe: String }

fn aplicar_troca(guard: &mut Compartilhado, pedido: Option<PedidoTroca>, janela: Option<Janela>) {
    // Uma seleção explícita vence uma mudança de foco observada no mesmo
    // ciclo. A próxima janela diferente volta a acionar o perfil automático.
    let manual = pedido.filter(|p| guard.config.perfil(&p.perfil).is_some());
    if let Some(janela) = janela {
        if guard.ultima_janela.as_deref() != Some(janela.id.as_str()) {
            guard.ultima_janela = Some(janela.id);
            if manual.is_none() {
                let candidato = guard.config.perfis.iter().find(|p| p.automatico &&
                    p.classes.iter().any(|c| !c.trim().is_empty() && janela.classe.contains(&c.trim().to_ascii_lowercase())));
                guard.perfil_ativo = candidato.map(|p| p.id.clone())
                    .unwrap_or_else(|| guard.config.perfil_ativo().id.clone());
            }
        }
    }
    if let Some(pedido) = manual {
        guard.perfil_ativo = pedido.perfil;
    }
}

fn sincronizar(shared: &Arc<Mutex<Compartilhado>>) {
    let modo = shared.lock().unwrap().modo_janela;
    // Não mantenha o mutex de entrada durante a consulta externa ao X11.
    let janela = if modo == ModoJanela::X11 { janela_ativa_x11() } else { None };
    let novo = fs::read_to_string(config_path()).ok()
        .and_then(|text| serde_json::from_str::<Config>(&text).ok())
        .filter(|cfg| !cfg.perfis.is_empty());
    let pedido = consumir_pedido_troca();
    let mut guard = shared.lock().unwrap();
    if let Some(novo) = novo {
        if novo != guard.config {
            guard.config = novo;
            if guard.config.perfil(&guard.perfil_ativo).is_none() {
                guard.perfil_ativo = guard.config.perfil_ativo().id.clone();
            }
        }
    }
    aplicar_troca(&mut guard, pedido, janela);
    escrever_status(&status_atual(&guard));
}

fn id_janela_x11(saida: &str) -> Option<String> {
    let id = saida.split('#').nth(1)?.trim().split(',').next()?.trim();
    let numero = u64::from_str_radix(id.strip_prefix("0x")?, 16).ok()?;
    (numero != 0).then(|| format!("0x{numero:x}"))
}

fn classe_janela_x11(saida: &str) -> Option<String> {
    let (campo, valor) = saida.split_once('=')?;
    if campo.trim() != "WM_CLASS(STRING)" { return None; }
    let valor = valor.trim();
    (!valor.is_empty() && valor.starts_with('"') && valor.ends_with('"'))
        .then(|| valor.to_ascii_lowercase())
}

fn janela_ativa_x11() -> Option<Janela> {
    let saida = Command::new("xprop").args(["-root", "_NET_ACTIVE_WINDOW"]).output().ok()?;
    if !saida.status.success() { return None; }
    let id = id_janela_x11(&String::from_utf8_lossy(&saida.stdout))?;
    let saida = Command::new("xprop").args(["-id", &id, "WM_CLASS"]).output().ok()?;
    if !saida.status.success() { return None; }
    let classe = classe_janela_x11(&String::from_utf8_lossy(&saida.stdout))?;
    Some(Janela { id, classe })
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
    let dev = VirtualDevice::builder()?
        .name(NOME_VIRTUAL)
        .with_keys(&keys)?
        .with_relative_axes(&rel)?
        .build()?;
    Ok(Arc::new(Mutex::new(dev)))
}

fn rodar_dispositivo(mut dev: Device, info: &MouseInfo, shared: &Arc<Mutex<Compartilhado>>) -> io::Result<()> {
    let vdev = montar_virtual()?;
    if dev.get_key_state()?.iter().next().is_some() {
        return Err(io::Error::other("Solte os botões antes de iniciar."));
    }
    ponteiro_core::protocolo::conferir(&config_path(), &shared.lock().unwrap().config)?;
    dev.grab()?;
    if dev.get_key_state()?.iter().next().is_some() {
        return Err(io::Error::other("Um botão estava pressionado ao iniciar. Tente novamente."));
    }
    {
        let mut guard = shared.lock().unwrap();
        guard.dispositivo = Some(info.nome.clone());
        guard.no = Some(info.no.clone());
        guard.botoes = info.botoes;
        guard.layer = 1;
        escrever_status(&status_atual(&guard));
    }
    {
        let shared = Arc::clone(shared);
        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(700));
            sincronizar(&shared);
        });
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
            break;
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
                    if code == RelativeAxisCode::REL_WHEEL.0 || code == RelativeAxisCode::REL_WHEEL_HI_RES.0 {
                        if value == 0 { continue; }
                        let slot = if value > 0 { "wheel_up" } else { "wheel_down" };
                        tratar_roda(slot, value, code == RelativeAxisCode::REL_WHEEL_HI_RES.0, &vdev, shared, &mut held_keys)?;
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
    // Na soltura, não consulte o perfil atual: ele pode ter mudado
    // desde o pressionamento. Solte os códigos registrados originalmente.
    if value == 0 {
        if let Some(flag) = repeat_flags.remove(slot) {
            flag.store(true, Ordering::SeqCst);
        }
        if deve_soltar_no_release(toggles, slot) {
            soltar_chaves(vdev, held_keys, slot)?;
        }
        return Ok(());
    }
    let (binding, _) = binding_para(shared, slot);
    if value == 1 {
        // Um toggle antigo nunca deve ser confundido com o novo mapeamento.
        if toggles.remove(slot).unwrap_or(false) {
            soltar_chaves(vdev, held_keys, slot)?;
            if binding.comportamento == Behavior::Toggle { return Ok(()); }
        }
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
                if let Some(codes) = codigos_pressionar(&binding.acao) {
                    let mut guard = vdev.lock().unwrap();
                    for c in &codes {
                        emit_key(&mut guard, *c, 1)?;
                    }
                    held_keys.insert(slot, codes);
                    toggles.insert(slot.to_string(), true);
                }
            }
        }
    }
    Ok(())
}

fn deve_soltar_no_release(toggles: &HashMap<String, bool>, slot: &str) -> bool {
    !toggles.get(slot).copied().unwrap_or(false)
}

fn nomes_pressionar(acao: &Action) -> Option<Vec<String>> {
    match acao {
        Action::Shortcut { teclas } => Some(teclas.clone()),
        Action::Builtin { acao } => builtin_keys(acao),
        _ => None,
    }
}

fn codigos_pressionar(acao: &Action) -> Option<Vec<u16>> {
    if let Action::Click { botao, duplo: false } = acao {
        return Some(vec![botao_code(botao)]);
    }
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

fn deslocamento_roda(repeticoes: i32, direcao: i8) -> i32 {
    repeticoes.saturating_abs().saturating_mul(i32::from(direcao))
}

fn tratar_roda(
    slot: &'static str,
    value: i32,
    alta_resolucao: bool,
    vdev: &Vdev,
    shared: &Arc<Mutex<Compartilhado>>,
    held_keys: &mut HashMap<&'static str, Vec<u16>>,
) -> io::Result<()> {
    let (binding, _) = binding_para(shared, slot);
    match binding.acao {
        Action::None => Ok(()),
        Action::Scroll { dy, dx } => {
            let mut guard = vdev.lock().unwrap();
            let y = if alta_resolucao { RelativeAxisCode::REL_WHEEL_HI_RES } else { RelativeAxisCode::REL_WHEEL };
            let x = if alta_resolucao { RelativeAxisCode::REL_HWHEEL_HI_RES } else { RelativeAxisCode::REL_HWHEEL };
            if dy != 0 { emit_rel(&mut guard, y, deslocamento_roda(value, dy))?; }
            if dx != 0 { emit_rel(&mut guard, x, deslocamento_roda(value, dx))?; }
            Ok(())
        }
        // O evento fino acompanha a rolagem discreta; não repetir atalhos ou macros.
        _ if alta_resolucao => Ok(()),
        _ => executar(&binding.acao, vdev, shared, None, held_keys),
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
        Action::Shortcut { .. } | Action::Builtin { .. } | Action::Click { duplo: false, .. } => {
            if let Some(codes) = codigos_pressionar(acao) {
                let mut guard = vdev.lock().unwrap();
                for c in &codes {
                    emit_key(&mut guard, *c, 1)?;
                }
                if let Some(s) = slot {
                    held_keys.insert(s, codes);
                } else {
                    for c in codes.iter().rev() { emit_key(&mut guard, *c, 0)?; }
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
                let _ = Command::new("sh").stdin(Stdio::null()).arg("-c").arg(comando).spawn();
            }
            Ok(())
        }
        Action::Open { alvo } => {
            if !alvo.trim().is_empty() {
                let _ = Command::new("xdg-open").stdin(Stdio::null()).arg(alvo.trim()).spawn();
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
                let _ = Command::new("sh").stdin(Stdio::null()).arg("-c").arg(comando).spawn();
            }
            Ok(())
        }
        Action::Open { alvo } => {
            if !alvo.trim().is_empty() {
                let _ = Command::new("xdg-open").stdin(Stdio::null()).arg(alvo.trim()).spawn();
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

#[cfg(test)]
mod testes_perfis {
    use super::*;

    fn estado(modo: ModoJanela) -> Compartilhado {
        Compartilhado { config: ponteiro_core::config_padrao(), perfil_ativo: "desktop".into(),
            layer: 1, modo_janela: modo, dispositivo: None, no: None, botoes: 0, ultima_janela: None }
    }
    fn janela(id: &str, classe: &str) -> Option<Janela> {
        Some(Janela { id: id.into(), classe: classe.into() })
    }

    #[test]
    fn modo_tecnico_e_rotulo_sao_distintos() {
        assert_eq!(modo_da_sessao("x11", true, false), ModoJanela::X11);
        assert_eq!(modo_da_sessao("wayland", true, true), ModoJanela::Wayland);
        assert_eq!(modo_da_sessao("", true, true), ModoJanela::Wayland);
        assert_eq!(modo_da_sessao("", false, false), ModoJanela::Manual);
        assert_eq!(status_atual(&estado(ModoJanela::X11)).modo_janela, "janela ativa via X11");
    }

    #[test]
    fn foco_alterna_perfis_e_retorna_ao_padrao() {
        let mut e = estado(ModoJanela::X11);
        aplicar_troca(&mut e, None, janela("0x1", "firefox"));
        assert_eq!(e.perfil_ativo, "navegador");
        aplicar_troca(&mut e, None, janela("0x2", "krita"));
        assert_eq!(e.perfil_ativo, "edicao");
        aplicar_troca(&mut e, None, janela("0x3", "app-desconhecido"));
        assert_eq!(e.perfil_ativo, "desktop");
    }

    #[test]
    fn escolha_manual_vence_ciclo_e_dura_ate_nova_janela() {
        let mut e = estado(ModoJanela::X11);
        aplicar_troca(&mut e, Some(PedidoTroca { perfil: "edicao".into() }), janela("0x1", "firefox"));
        assert_eq!(e.perfil_ativo, "edicao");
        aplicar_troca(&mut e, None, janela("0x1", "firefox"));
        assert_eq!(e.perfil_ativo, "edicao");
        aplicar_troca(&mut e, None, janela("0x2", "firefox"));
        assert_eq!(e.perfil_ativo, "navegador");
    }

    #[test]
    fn recusa_pedido_invalido_e_respeita_perfil_manual() {
        let mut e = estado(ModoJanela::X11);
        e.config.perfil_mut("navegador").unwrap().automatico = false;
        aplicar_troca(&mut e, Some(PedidoTroca { perfil: "inexistente".into() }), janela("0x1", "firefox"));
        assert_eq!(e.perfil_ativo, "desktop");
        aplicar_troca(&mut e, Some(PedidoTroca { perfil: "edicao".into() }), None);
        aplicar_troca(&mut e, None, None);
        assert_eq!(e.perfil_ativo, "edicao");
    }

    #[test]
    fn soltura_depende_do_estado_original_nao_do_novo_perfil() {
        let mut toggles = HashMap::new();
        // Atalho comum pressionado, ainda que o novo mapeamento seja Toggle.
        assert!(deve_soltar_no_release(&toggles, "side"));
        toggles.insert("side".into(), true);
        // Toggle efetivamente ativo continua até desativação explícita.
        assert!(!deve_soltar_no_release(&toggles, "side"));
        assert!(deve_soltar_no_release(&toggles, "extra"));
        toggles.remove("side");
        assert!(deve_soltar_no_release(&toggles, "side"));
    }

    #[test]
    fn interpreta_apenas_respostas_x11_validas() {
        assert_eq!(id_janela_x11("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x00ab"), Some("0xab".into()));
        for invalido in ["nada", "# 0x0", "# --help", "# 0xZZ"] { assert_eq!(id_janela_x11(invalido), None); }
        assert_eq!(classe_janela_x11("WM_CLASS(STRING) = \"Navigator\", \"Firefox\""), Some("\"navigator\", \"firefox\"".into()));
        assert_eq!(classe_janela_x11("WM_CLASS: not found."), None);
        assert_eq!(classe_janela_x11("OTHER = \"firefox\""), None);
    }
}

#[cfg(test)]
mod regressao_arrasto {
    use super::*;
    #[test]
    fn roda_preserva_direcao_configurada_e_magnitude_inclusive_alta_resolucao() {
        assert_eq!(deslocamento_roda(-2, -1), -2);
        assert_eq!(deslocamento_roda(3, -1), -3);
        assert_eq!(deslocamento_roda(-120, 1), 120);
        assert_eq!(deslocamento_roda(0, 1), 0);
    }
    #[test]
    fn clique_simples_mantem_o_botao_pressionado_ate_a_soltura_fisica() {
        for (nome, codigo) in [("left", 272), ("right", 273), ("middle", 274)] {
            let acao = Action::Click { botao: nome.into(), duplo: false };
            assert_eq!(codigos_pressionar(&acao), Some(vec![codigo]));
        }
        assert_eq!(codigos_pressionar(&Action::Click { botao: "left".into(), duplo: true }), None);
    }
}
