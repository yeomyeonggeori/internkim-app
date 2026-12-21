use crate::menu_bar_update_check;
use tauri::{
    menu::{Menu, MenuEvent, MenuItem, MenuItemKind},
    AppHandle, Runtime,
};

const CHECK_FOR_UPDATES_ITEM_ID: &str = "check-for-updates";
const CHECK_FOR_UPDATES_LABEL: &str = "Check for Updates…";
const POSITION_AFTER_ABOUT: usize = 1;

pub fn default_menu_with_update_check<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
    let Some(MenuItemKind::Submenu(application_menu)) = menu.items()?.into_iter().next() else {
        return Ok(menu);
    };
    let check = MenuItem::with_id(
        app,
        CHECK_FOR_UPDATES_ITEM_ID,
        CHECK_FOR_UPDATES_LABEL,
        true,
        None::<&str>,
    )?;
    application_menu.insert(&check, POSITION_AFTER_ABOUT)?;
    Ok(menu)
}

pub fn check_for_updates_on_click<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    if is_update_check(&event) {
        menu_bar_update_check::start(app);
    }
}

fn is_update_check(event: &MenuEvent) -> bool {
    event.id() == CHECK_FOR_UPDATES_ITEM_ID
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::menu::MenuId;

    fn click_on(item: &str) -> MenuEvent {
        MenuEvent {
            id: MenuId::new(item),
        }
    }

    #[test]
    fn only_the_update_item_checks_for_updates() {
        assert!(is_update_check(&click_on(CHECK_FOR_UPDATES_ITEM_ID)));
        assert!(!is_update_check(&click_on("quit")));
    }
}
