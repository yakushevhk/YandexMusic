//! Глобальные media-shortcuts, работающие даже для свернутого окна.
//! На Linux поддержка зависит от X11; на Wayland crate корректно становится no-op.

use global_hotkey::hotkey::{Code, HotKey, Modifiers, CMD_OR_CTRL};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

pub struct GlobalHotkeys {
    _manager: GlobalHotKeyManager,
    toggle: HotKey,
    next: HotKey,
    previous: HotKey,
}

impl GlobalHotkeys {
    pub fn new() -> Option<Self> {
        let manager = GlobalHotKeyManager::new().ok()?;
        let mods = CMD_OR_CTRL | Modifiers::ALT;
        let toggle = HotKey::new(Some(mods), Code::Space);
        let next = HotKey::new(Some(mods), Code::ArrowRight);
        let previous = HotKey::new(Some(mods), Code::ArrowLeft);
        manager.register_all(&[toggle, next, previous]).ok()?;
        Some(Self {
            _manager: manager,
            toggle,
            next,
            previous,
        })
    }

    pub fn drain_actions(&self) -> Vec<GlobalHotkeyAction> {
        let mut actions = Vec::new();
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state != HotKeyState::Pressed {
                continue;
            }
            let action = if event.id == self.toggle.id {
                Some(GlobalHotkeyAction::Toggle)
            } else if event.id == self.next.id {
                Some(GlobalHotkeyAction::Next)
            } else if event.id == self.previous.id {
                Some(GlobalHotkeyAction::Previous)
            } else {
                None
            };
            if let Some(action) = action {
                actions.push(action);
            }
        }
        actions
    }
}

#[derive(Clone, Copy, Debug)]
pub enum GlobalHotkeyAction {
    Toggle,
    Next,
    Previous,
}
