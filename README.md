# zelline

Zellijのシンプルな1行ステータスバープラグイン。

このpluginはClaude Codeに書いてもらいました．

## 特徴

- モードインジケーター
- タブリスト
- キーバインド表示（設定ファイルから動的に読み取り）

## ビルド

```bash
cargo build --release --target wasm32-wasip1
```

## インストール

```bash
cp target/wasm32-wasip1/release/zelline.wasm ~/.config/zellij/plugins/
```

## 設定

`~/.config/zellij/config.kdl`:

```kdl
layout {
    pane

    pane size=1 borderless=true {
        plugin location="file:~/.config/zellij/plugins/zelline.wasm" {
            pane_hints "New,Move,Close,Rename,Fullscreen,Floating"
            tab_hints "New,Move,Close,Rename,Sync"
            resize_hints "Increase/Decrease,Increase,Decrease"
            // scroll_hints "Search,Scroll,Edit"
            search_hints "Search,Scroll,Down,Up,Case,Wrap"
            session_hints "Detach,Manager"
        }
    }
}
```

## 表示内容

### Normalモード

デフォルトと同様に、モード切り替えキーのみを表示:

- Lock, Pane, Tab, Resize, Move, Scroll, Session, Quit

### その他のモード

そのモードで使用可能な全アクションを表示

## ライセンス

MIT
