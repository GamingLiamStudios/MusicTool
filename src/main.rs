use tracing::{
    Level,
    event,
    info,
    instrument,
};
use tracing_subscriber::{
    Layer,
    filter::Targets,
    layer::SubscriberExt,
};

mod font;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stdout = tracing_subscriber::fmt::layer();
    let registry = tracing_subscriber::registry().with(
        stdout.with_filter(
            Targets::default()
                .with_target("musictool", Level::TRACE)
                .with_target("egui", Level::TRACE)
                .with_default(Level::INFO),
        ),
    );
    tracing::subscriber::set_global_default(registry)?;

    let viewport = egui::ViewportBuilder::default()
        .with_title("MusicTool")
        .with_app_id("musictool")
        .with_min_inner_size([300.0, 220.0]);

    let native_options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..eframe::NativeOptions::default()
    };

    eframe::run_native(
        "musictool",
        native_options,
        Box::new(|cc| {
            // Load system font via fontconfig/DirectWrite
            let fonts = font::load_system_fonts()?;
            cc.egui_ctx.set_fonts(fonts);
            // TODO: Async load fonts as they become required during render

            Ok(Box::new(App {}))
        }),
    )?;

    Ok(())
}

struct App {}

impl eframe::App for App {
    fn update(
        &mut self,
        ctx: &egui::Context,
        _frame: &mut eframe::Frame,
    ) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add(egui::Label::new("Hello World!"));
            ui.label("A shorter and more convenient way to add a label.");
            if ui.button("Click me").clicked() {
                info!("chicked");
            }
        });
    }
}
