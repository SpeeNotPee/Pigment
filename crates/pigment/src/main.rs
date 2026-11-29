/// just stuff
mod ui;
use adw::prelude::*;
use gtk::glib;
const APP_ID: &str = "net.pigmentlab.Pigment";
fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    //once per run, off the gtk thread (it may kick kbuildsycoca): fix up a roblox:// handler
    //file written by an older pigment, so xdg-open stops skipping it
    app.connect_startup(|_| {
        std::thread::spawn(|| {
            if let Err(e) = pigment_core::protocol::upgrade_launcher_file() {
                eprintln!("pigment: could not update the roblox:// handler file: {e}");
            }
        });
    });
    app.connect_activate(|app| ui::build_window(app).present());
    app.run()
}
