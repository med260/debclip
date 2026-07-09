pub mod generic;
pub mod gnome;
pub mod i3;
pub mod kde;
pub mod sway;
pub mod xfce;

use anyhow::Result;

pub enum DesktopEnvironment {
    Gnome,
    Kde,
    Xfce,
    Sway,
    I3,
    Cinnamon,
    Mate,
    Budgie,
    Lxqt,
    Deepin,
    Generic,
}

pub fn detect_de() -> DesktopEnvironment {
    let de = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();

    macro_rules! check {
        ($name:expr, $variant:ident) => {
            if de.contains($name) {
                return DesktopEnvironment::$variant;
            }
        };
    }

    check!("gnome", Gnome);
    check!("kde", Kde);
    check!("plasma", Kde);
    check!("xfce", Xfce);
    check!("sway", Sway);
    check!("i3", I3);
    check!("cinnamon", Cinnamon);
    check!("mate", Mate);
    check!("budgie", Budgie);
    check!("lxqt", Lxqt);
    check!("deepin", Deepin);

    DesktopEnvironment::Generic
}

pub fn register_hotkey() -> Result<(bool, String)> {
    match detect_de() {
        DesktopEnvironment::Gnome => gnome::register_gnome_hotkey(),
        DesktopEnvironment::Kde => kde::register_kde_hotkey(),
        DesktopEnvironment::Xfce => xfce::register_xfce_hotkey(),
        DesktopEnvironment::Sway => sway::register_sway_hotkey(),
        DesktopEnvironment::I3 => i3::register_i3_hotkey(),
        _ => generic::register_generic_hotkey(),
    }
}
