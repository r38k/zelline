use std::collections::BTreeMap;
use unicode_width::UnicodeWidthStr;
use zellij_tile::prelude::*;
use zellij_tile::prelude::actions::Action;

/// 各モードで表示するヒントの設定
#[derive(Clone, Default)]
struct HintConfig {
    normal: Vec<String>,
    locked: Vec<String>,
    pane: Vec<String>,
    tab: Vec<String>,
    resize: Vec<String>,
    move_mode: Vec<String>,
    scroll: Vec<String>,
    search: Vec<String>,
    session: Vec<String>,
    tmux: Vec<String>,
}

impl HintConfig {
    fn from_configuration(config: &BTreeMap<String, String>) -> Self {
        let parse = |key: &str, default: &[&str]| -> Vec<String> {
            config
                .get(key)
                .map(|s| s.split(',').map(|x| x.trim().to_string()).collect())
                .unwrap_or_else(|| default.iter().map(|s| s.to_string()).collect())
        };

        Self {
            normal: parse("normal_hints", &["Lock", "Pane", "Tab", "Resize", "Session", "Quit"]),
            locked: parse("locked_hints", &["Unlock", "Move", "Floating", "NewTab", "NextTab"]),
            pane: parse("pane_hints", &["New", "Move", "Close", "Rename", "Fullscreen", "Floating"]),
            tab: parse("tab_hints", &["New", "Move", "Close", "Rename", "Sync"]),
            resize: parse("resize_hints", &["Increase/Decrease", "Increase", "Decrease"]),
            move_mode: parse("move_hints", &["Move"]),
            scroll: parse("scroll_hints", &["Search", "Scroll", "Edit"]),
            search: parse("search_hints", &["Search", "Scroll", "Down", "Up", "Case", "Wrap"]),
            session: parse("session_hints", &["Detach", "Manager"]),
            tmux: parse("tmux_hints", &["Move", "Down", "Right", "Fullscreen", "New", "Rename"]),
        }
    }
}

#[derive(Default)]
struct State {
    mode_info: ModeInfo,
    tabs: Vec<TabInfo>,
    active_tab_idx: usize,
    hint_config: HintConfig,
}

register_plugin!(State);

impl ZellijPlugin for State {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        self.hint_config = HintConfig::from_configuration(&configuration);
        request_permission(&[PermissionType::ReadApplicationState]);
        subscribe(&[
            EventType::ModeUpdate,
            EventType::TabUpdate,
            EventType::PermissionRequestResult,
        ]);
    }

    fn update(&mut self, event: Event) -> bool {
        match event {
            Event::ModeUpdate(mode_info) => {
                self.mode_info = mode_info;
                true
            }
            Event::TabUpdate(tabs) => {
                self.active_tab_idx = tabs.iter().position(|t| t.active).unwrap_or(0);
                self.tabs = tabs;
                true
            }
            Event::PermissionRequestResult(_) => {
                set_selectable(false);
                true
            }
            _ => false,
        }
    }

    fn render(&mut self, _rows: usize, cols: usize) {
        let mode = self.mode_info.mode;
        let bar_bg = 238;
        let reset_bg = format!("\x1b[0m\x1b[48;5;{}m", bar_bg);

        // Mode indicator
        let (mode_str, fg, bg) = mode_colors(mode);
        let mode_part = format!(
            "\x1b[1;38;5;{}m\x1b[48;5;{}m {} {}\x1b[38;5;{}m{}",
            fg, bg, mode_str, reset_bg, bg, reset_bg
        );

        // Tabs
        let tabs_str = render_tabs(&self.tabs, self.active_tab_idx, bar_bg);

        // 幅計算（キーバインド以外）
        let mode_width = mode_str.len() + 3;
        let tabs_width = tabs_display_width(&self.tabs) + 1;
        let available_width = cols.saturating_sub(mode_width + tabs_width + 1);

        // Keybinds（利用可能な幅に収まる分だけ）
        let keybinds = render_keybinds(&self.mode_info, &self.hint_config, bg, available_width);

        // スペース計算
        let keybinds_width = keybinds.1;
        let right_space = cols.saturating_sub(mode_width + tabs_width + keybinds_width);

        print!(
            "\x1b[48;5;{}m{}{} {}{}\x1b[0m",
            bar_bg,
            mode_part,
            tabs_str,
            " ".repeat(right_space),
            keybinds.0,
        );
    }
}

fn mode_colors(mode: InputMode) -> (&'static str, u8, u8) {
    match mode {
        InputMode::Normal => ("NORMAL", 235, 154),
        InputMode::Locked => ("LOCKED", 235, 203),
        InputMode::Pane => ("PANE", 235, 117),
        InputMode::Tab => ("TAB", 235, 215),
        InputMode::Resize => ("RESIZE", 235, 183),
        InputMode::Move => ("MOVE", 235, 117),
        InputMode::Scroll => ("SCROLL", 235, 111),
        InputMode::Search => ("SEARCH", 235, 183),
        InputMode::Session => ("SESSION", 235, 215),
        InputMode::Tmux => ("TMUX", 235, 203),
        InputMode::EnterSearch => ("SEARCH", 235, 183),
        InputMode::RenameTab => ("RENAME", 235, 215),
        InputMode::RenamePane => ("RENAME", 235, 215),
        InputMode::Prompt => ("PROMPT", 235, 252),
    }
}

// キーバインドを動的に表示（文字列, 幅）を返す
fn render_keybinds(mode_info: &ModeInfo, hint_config: &HintConfig, accent: u8, max_width: usize) -> (String, usize) {
    let key_bg = 236;

    let keybind_entries = {
        let entries = get_hint_entries(mode_info, hint_config);
        if entries.is_empty() {
            generic_entries(mode_info)
        } else {
            entries
        }
    };

    // 幅に収まる分だけ表示
    let mut result = String::new();
    let mut total_width = 0;

    for (key_str, action_name) in &keybind_entries {
        let entry_width = key_str.width() + action_name.width() + 3;
        if total_width + entry_width > max_width {
            break;
        }
        result.push_str(&format!(
            "\x1b[38;5;{}m\x1b[48;5;{}m {} \x1b[38;5;252m{} ",
            accent, key_bg, key_str, action_name
        ));
        total_width += entry_width;
    }

    (result, total_width)
}

fn get_hint_entries(mode_info: &ModeInfo, hint_config: &HintConfig) -> Vec<(String, String)> {
    let hints = match mode_info.mode {
        InputMode::Normal => &hint_config.normal,
        InputMode::Locked => &hint_config.locked,
        InputMode::Pane => &hint_config.pane,
        InputMode::Tab => &hint_config.tab,
        InputMode::Resize => &hint_config.resize,
        InputMode::Move => &hint_config.move_mode,
        InputMode::Scroll => &hint_config.scroll,
        InputMode::Search => &hint_config.search,
        InputMode::Session => &hint_config.session,
        InputMode::Tmux => &hint_config.tmux,
        InputMode::EnterSearch => return vec![
            find_hint_key(mode_info, "Done"),
            find_hint_key(mode_info, "Cancel"),
        ].into_iter().flatten().collect(),
        InputMode::RenameTab | InputMode::RenamePane => return vec![
            find_hint_key(mode_info, "Done"),
        ].into_iter().flatten().collect(),
        _ => return vec![],
    };

    hints.iter()
        .filter_map(|hint| find_hint_key(mode_info, hint))
        .collect()
}

fn find_hint_key(mode_info: &ModeInfo, hint_name: &str) -> Option<(String, String)> {
    use Action as A;
    use Direction as Dir;
    use actions::SearchDirection as SDir;
    use actions::SearchOption as SOpt;

    let km = mode_info.get_mode_keybinds();
    let to_normal = Action::SwitchToMode(InputMode::Normal);

    let keys = match hint_name {
        // Normal/Locked mode switches
        "Lock" => action_key(&km, &[A::SwitchToMode(InputMode::Locked)]),
        "Unlock" => action_key(&km, &[A::SwitchToMode(InputMode::Normal)]),
        "Pane" => action_key(&km, &[A::SwitchToMode(InputMode::Pane)]),
        "Tab" => action_key(&km, &[A::SwitchToMode(InputMode::Tab)]),
        "Resize" => action_key(&km, &[A::SwitchToMode(InputMode::Resize)]),
        "Session" => action_key(&km, &[A::SwitchToMode(InputMode::Session)]),
        "Quit" => action_key(&km, &[A::Quit]),
        // Floating (Locked mode uses without to_normal, Pane mode uses with to_normal)
        "Floating" => action_key_group(&km, &[
            &[A::ToggleFloatingPanes],
            &[A::ToggleFloatingPanes, to_normal.clone()],
        ]),
        "NewTab" => action_key_group(&km, &[
            &[A::NewTab(None, vec![], None, None, None, true, None)],
            &[A::NewTab(None, vec![], None, None, None, true, None), to_normal.clone()],
        ]),
        "NextTab" => action_key_group(&km, &[
            &[A::GoToNextTab],
            &[A::GoToNextTab, to_normal.clone()],
        ]),
        // Pane
        "New" => action_key_group(&km, &[
            &[A::NewPane(None, None, false), to_normal.clone()],
            &[A::NewPane(Some(Dir::Down), None, false), to_normal.clone()],
            &[A::NewPane(Some(Dir::Right), None, false), to_normal.clone()],
        ]),
        "Close" => action_key_group(&km, &[
            &[A::CloseFocus, to_normal.clone()],
            &[A::CloseTab, to_normal.clone()],
        ]),
        "Move" => action_key_group(&km, &[
            &[A::MoveFocus(Dir::Left)], &[A::MoveFocus(Dir::Down)],
            &[A::MoveFocus(Dir::Up)], &[A::MoveFocus(Dir::Right)],
            &[A::MovePane(Some(Dir::Left))], &[A::MovePane(Some(Dir::Down))],
            &[A::MovePane(Some(Dir::Up))], &[A::MovePane(Some(Dir::Right))],
            &[A::GoToPreviousTab], &[A::GoToNextTab],
        ]),
        "Rename" => action_key_group(&km, &[
            &[A::SwitchToMode(InputMode::RenamePane), A::PaneNameInput(vec![0])],
            &[A::SwitchToMode(InputMode::RenameTab), A::TabNameInput(vec![0])],
        ]),
        "Fullscreen" => action_key(&km, &[A::ToggleFocusFullscreen, to_normal.clone()]),
        "Embed" => action_key(&km, &[A::TogglePaneEmbedOrFloating, to_normal.clone()]),
        "Sync" => action_key(&km, &[A::ToggleActiveSyncTab, to_normal.clone()]),
        "Break" => action_key_group(&km, &[
            &[A::BreakPane, to_normal.clone()],
            &[A::BreakPaneLeft, to_normal.clone()],
            &[A::BreakPaneRight, to_normal.clone()],
        ]),
        "Toggle" => action_key(&km, &[A::ToggleTab]),

        // Resize
        "Increase/Decrease" => action_key_group(&km, &[
            &[A::Resize(Resize::Increase, None)],
            &[A::Resize(Resize::Decrease, None)],
        ]),
        "Increase" => action_key_group(&km, &[
            &[A::Resize(Resize::Increase, Some(Dir::Left))],
            &[A::Resize(Resize::Increase, Some(Dir::Down))],
            &[A::Resize(Resize::Increase, Some(Dir::Up))],
            &[A::Resize(Resize::Increase, Some(Dir::Right))],
        ]),
        "Decrease" => action_key_group(&km, &[
            &[A::Resize(Resize::Decrease, Some(Dir::Left))],
            &[A::Resize(Resize::Decrease, Some(Dir::Down))],
            &[A::Resize(Resize::Decrease, Some(Dir::Up))],
            &[A::Resize(Resize::Decrease, Some(Dir::Right))],
        ]),

        // Scroll/Search
        "Search" => action_key_group(&km, &[
            &[A::SwitchToMode(InputMode::EnterSearch), A::SearchInput(vec![0])],
            &[A::SwitchToMode(InputMode::Search)],
        ]),
        "Scroll" => action_key_group(&km, &[
            &[A::ScrollDown], &[A::ScrollUp],
            &[A::PageScrollDown], &[A::PageScrollUp],
            &[A::HalfPageScrollDown], &[A::HalfPageScrollUp],
        ]),
        "Edit" => action_key(&km, &[A::EditScrollback, to_normal.clone()]),
        "Down" => action_key(&km, &[A::Search(SDir::Down)]),
        "Up" => action_key(&km, &[A::Search(SDir::Up)]),
        "Case" => action_key(&km, &[A::SearchToggleOption(SOpt::CaseSensitivity)]),
        "Wrap" => action_key(&km, &[A::SearchToggleOption(SOpt::Wrap)]),
        "Whole" => action_key(&km, &[A::SearchToggleOption(SOpt::WholeWord)]),

        // Session
        "Detach" => action_key(&km, &[A::Detach]),
        "Manager" => action_key(&km, &[A::LaunchOrFocusPlugin(Default::default(), true, true, false, false), to_normal.clone()]),

        // EnterSearch/Rename
        "Done" => {
            let keys = action_key(&km, &[A::SwitchToMode(InputMode::Search)]);
            if keys.is_empty() {
                action_key(&km, &[to_normal.clone()])
            } else {
                keys
            }
        }
        "Cancel" => action_key_group(&km, &[
            &[A::SearchInput(vec![27]), A::SwitchToMode(InputMode::Scroll)],
        ]),

        // Tmux specific
        "Right" => action_key(&km, &[A::NewPane(Some(Dir::Right), None, false), to_normal.clone()]),

        _ => vec![],
    };

    select_key(&keys, true).map(|key| (format_key_with_modifier(&key), hint_name.to_string()))
}

fn generic_entries(mode_info: &ModeInfo) -> Vec<(String, String)> {
    let current_keybinds = mode_info.get_mode_keybinds();
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut seen_actions: Vec<String> = Vec::new();

    let mut sorted_keybinds: Vec<_> = current_keybinds.iter().collect();
    sorted_keybinds.sort_by_key(|(k, _)| k.key_modifiers.len());

    for (key_with_mod, actions) in sorted_keybinds {
        if is_default_back_key(&key_with_mod.bare_key) {
            continue;
        }
        for action in actions {
            let action_name = action_to_name(action);
            if !action_name.is_empty() && !seen_actions.contains(&action_name) {
                let key_str = format_key_with_modifier(key_with_mod);
                entries.push((key_str, action_name.clone()));
                seen_actions.push(action_name);
            }
        }
    }

    entries
}

fn select_key(keys: &[KeyWithModifier], allow_back_keys: bool) -> Option<KeyWithModifier> {
    let mut candidates = keys.to_vec();
    candidates.sort_by_key(|k| k.key_modifiers.len());
    candidates
        .into_iter()
        .find(|k| allow_back_keys || !is_default_back_key(&k.bare_key))
}

fn is_default_back_key(key: &BareKey) -> bool {
    matches!(key, BareKey::Char(' ') | BareKey::Enter | BareKey::Esc)
}

fn action_key(keymap: &[(KeyWithModifier, Vec<Action>)], action: &[Action]) -> Vec<KeyWithModifier> {
    keymap
        .iter()
        .filter_map(|(key, acvec)| {
            let matching = acvec
                .iter()
                .zip(action)
                .filter(|(a, b)| a.shallow_eq(b))
                .count();

            if matching == acvec.len() && matching == action.len() {
                Some(key.clone())
            } else {
                None
            }
        })
        .collect::<Vec<KeyWithModifier>>()
}

fn action_key_group(
    keymap: &[(KeyWithModifier, Vec<Action>)],
    actions: &[&[Action]],
) -> Vec<KeyWithModifier> {
    let mut ret = vec![];
    for action in actions {
        ret.extend(action_key(keymap, action));
    }
    ret
}


// Actionからアクション名を生成
fn action_to_name(action: &actions::Action) -> String {
    match action {
        // モード切替
        Action::SwitchToMode(mode) => match mode {
            InputMode::Normal => "Unlock".into(),
            InputMode::Locked => "Lock".into(),
            InputMode::Pane => "Pane".into(),
            InputMode::Tab => "Tab".into(),
            InputMode::Resize => "Resize".into(),
            InputMode::Move => "Move".into(),
            InputMode::Scroll => "Search".into(),
            InputMode::Search => "Search".into(),
            InputMode::Session => "Session".into(),
            InputMode::Tmux => "Tmux".into(),
            InputMode::EnterSearch => "Search".into(),
            InputMode::RenameTab => "Rename".into(),
            InputMode::RenamePane => "Rename".into(),
            _ => String::new(),
        },
        // ペイン操作
        Action::NewPane(dir, _, _) => match dir {
            Some(d) => format!("{:?}", d),
            None => "New".into(),
        },
        Action::CloseFocus => "Close".into(),
        Action::ToggleFocusFullscreen => "Full".into(),
        Action::ToggleFloatingPanes => "Float".into(),
        Action::TogglePaneEmbedOrFloating => "Embed".into(),
        Action::MoveFocus(_) => "Focus".into(),
        Action::MoveFocusOrTab(_) => "Focus".into(),
        Action::MovePane(_) => "Move".into(),
        Action::SwitchFocus => "Switch".into(),
        Action::TogglePaneFrames => "Frames".into(),
        // タブ操作
        Action::NewTab(..) => "New".into(),
        Action::CloseTab => "Close".into(),
        Action::GoToNextTab => "Next".into(),
        Action::GoToPreviousTab => "Prev".into(),
        Action::ToggleActiveSyncTab => "Sync".into(),
        Action::BreakPane => "Break".into(),
        Action::BreakPaneRight => "BrkR".into(),
        Action::BreakPaneLeft => "BrkL".into(),
        // スクロール
        Action::ScrollDown => "Down".into(),
        Action::ScrollUp => "Up".into(),
        Action::HalfPageScrollDown => "PgD".into(),
        Action::HalfPageScrollUp => "PgU".into(),
        Action::PageScrollDown => "PgD".into(),
        Action::PageScrollUp => "PgU".into(),
        Action::ScrollToBottom => "Bottom".into(),
        Action::EditScrollback => "Edit".into(),
        // 検索
        Action::Search(_) => "Find".into(),
        Action::SearchToggleOption(_) => "Toggle".into(),
        // リサイズ
        Action::Resize(..) => "Resize".into(),
        // セッション
        Action::Detach => "Detach".into(),
        Action::LaunchOrFocusPlugin(..) => "Plugin".into(),
        Action::Quit => "Quit".into(),
        // その他
        _ => String::new(),
    }
}

fn format_key_with_modifier(key_with_mod: &KeyWithModifier) -> String {
    let mut parts = Vec::new();

    for modifier in &key_with_mod.key_modifiers {
        match modifier {
            KeyModifier::Ctrl => parts.push("C"),
            KeyModifier::Alt => parts.push("M"),
            KeyModifier::Shift => parts.push("S"),
            KeyModifier::Super => parts.push("s"),
        }
    }

    let key_str = format_bare_key(&key_with_mod.bare_key);

    if parts.is_empty() {
        key_str
    } else {
        format!("{}-{}", parts.join("-"), key_str)
    }
}

fn format_bare_key(key: &BareKey) -> String {
    match key {
        BareKey::Char(c) => c.to_string(),
        BareKey::Left => "←".into(),
        BareKey::Right => "→".into(),
        BareKey::Up => "↑".into(),
        BareKey::Down => "↓".into(),
        BareKey::Home => "Home".into(),
        BareKey::End => "End".into(),
        BareKey::PageUp => "PgUp".into(),
        BareKey::PageDown => "PgDn".into(),
        BareKey::Tab => "Tab".into(),
        BareKey::Delete => "Del".into(),
        BareKey::Backspace => "BS".into(),
        BareKey::Insert => "Ins".into(),
        BareKey::Esc => "Esc".into(),
        BareKey::Enter => "Ret".into(),
        BareKey::F(n) => format!("F{}", n),
        BareKey::CapsLock => "Caps".into(),
        BareKey::ScrollLock => "ScLk".into(),
        BareKey::NumLock => "Num".into(),
        BareKey::PrintScreen => "PrtSc".into(),
        BareKey::Pause => "Pause".into(),
        BareKey::Menu => "Menu".into(),
    }
}

fn render_tabs(tabs: &[TabInfo], active_idx: usize, bar_bg: u8) -> String {
    if tabs.is_empty() {
        return String::new();
    }

    let mut result = String::new();

    for (i, tab) in tabs.iter().enumerate() {
        let name = if tab.name.is_empty() {
            format!("{}", i + 1)
        } else {
            tab.name.clone()
        };

        if i == active_idx {
            result.push_str(&format!(
                "\x1b[38;5;{}m\x1b[48;5;154m\x1b[38;5;235m {} \x1b[0m\x1b[48;5;{}m\x1b[38;5;154m\x1b[48;5;{}m",
                bar_bg, name, bar_bg, bar_bg
            ));
        } else {
            result.push_str(&format!("\x1b[38;5;245m\x1b[48;5;{}m {} ", bar_bg, name));
        }
    }

    result
}

fn tabs_display_width(tabs: &[TabInfo]) -> usize {
    tabs.iter()
        .enumerate()
        .map(|(i, tab)| {
            let name = if tab.name.is_empty() {
                format!("{}", i + 1)
            } else {
                tab.name.clone()
            };
            name.width() + 2
        })
        .sum()
}
