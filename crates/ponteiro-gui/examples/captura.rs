use std::path::PathBuf;

use eframe::egui;
use eframe::App as _;
use ponteiro_gui::state::{App, Pagina};

struct Cap {
    app: App,
    quadros: u32,
    alvo: PathBuf,
    pedido: bool,
    pronto: bool,
}

impl eframe::App for Cap {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.update(ctx, frame);
        self.quadros += 1;
        if self.quadros == 25 && !self.pedido {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            self.pedido = true;
        }
        let mut salvo = None;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    let [w, h] = image.size;
                    let mut buf = Vec::with_capacity(w * h * 3);
                    for px in &image.pixels {
                        buf.extend_from_slice(&[px.r(), px.g(), px.b()]);
                    }
                    if let Some(img) = image::RgbImage::from_raw(w as u32, h as u32, buf) {
                        salvo = img.save(&self.alvo).ok();
                    }
                }
            }
        });
        if salvo.is_some() && !self.pronto {
            self.pronto = true;
            println!("captura salva em {}", self.alvo.display());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.quadros > 200 && !self.pronto {
            eprintln!("captura: tempo esgotado");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

fn main() -> eframe::Result<()> {
    let pagina = match std::env::var("CAP_PAGINA").unwrap_or_default().as_str() {
        "mapeamento" => Pagina::Mapeamento,
        "perfis" => Pagina::Perfis,
        "macros" => Pagina::Macros,
        "ajustes" => Pagina::Ajustes,
        _ => Pagina::Mesa,
    };
    let largura: f32 = std::env::var("CAP_LARGURA").ok().and_then(|v| v.parse().ok()).unwrap_or(1240.0);
    let altura: f32 = std::env::var("CAP_ALTURA").ok().and_then(|v| v.parse().ok()).unwrap_or(860.0);
    let alvo = PathBuf::from(std::env::var("CAP_ARQUIVO").unwrap_or_else(|_| "/tmp/ponteiro_cap.png".into()));
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([largura, altura]),
        ..Default::default()
    };
    eframe::run_native(
        "Ponteiro captura",
        opcoes,
        Box::new(move |cc| {
            let mut app = App::novo(cc);
            app.pagina = pagina;
            Ok(Box::new(Cap {
                app,
                quadros: 0,
                alvo,
                pedido: false,
                pronto: false,
            }) as Box<dyn eframe::App>)
        }),
    )
}
