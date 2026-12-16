use crate::consent::Language;
use tauri::{
    image::Image,
    include_image,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Runtime,
};

const TRAY_ID: &str = "desktop-control";
const STOP_ITEM_ID: &str = "desktop-control-stop";
const MENU_BAR_ICON: Image<'_> = include_image!("icons/menu-bar.png");

pub fn show<R: Runtime>(app: &AppHandle<R>, language: Language) -> tauri::Result<()> {
    if app.tray_by_id(TRAY_ID).is_some() {
        return Ok(());
    }
    let wording = TrayWording::of(language);
    let stop = MenuItem::with_id(app, STOP_ITEM_ID, wording.stop, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&stop])?;
    TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip(wording.tooltip)
        .icon(MENU_BAR_ICON)
        .icon_as_template(true)
        .on_menu_event(|app, event| {
            if event.id() == STOP_ITEM_ID {
                crate::stop(app);
            }
        })
        .build(app)?;
    Ok(())
}

struct TrayWording {
    stop: &'static str,
    tooltip: &'static str,
}

impl TrayWording {
    fn of(language: Language) -> Self {
        match language {
            Language::Ko => Self {
                stop: "김인턴이 이 컴퓨터를 쓰지 않게 하기",
                tooltip: "김인턴이 이 컴퓨터를 쓸 수 있습니다",
            },
            Language::En => Self {
                stop: "Stop letting internkim use this computer",
                tooltip: "internkim can use this computer",
            },
        }
    }
}

pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    app.remove_tray_by_id(TRAY_ID);
}
