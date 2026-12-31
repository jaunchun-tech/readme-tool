# readme

A small terminal viewer for the `README.md` in the folder you run it from.

## Usage

```sh
cd some-project
readme              # opens README.md (any casing) in the current folder
readme path/to/dir  # opens the README in that folder
readme NOTES.md     # opens a specific markdown file
```

Exits with status 1 and a message if no README is found.

## Keys

| Key                  | Action                  |
|----------------------|-------------------------|
| `↑` / `↓` or `k` / `j` | scroll one line        |
| `PgUp` / `PgDn` or `b` / `Space` | scroll one page |
| `Home` / `g`         | top                     |
| `End` / `G`          | bottom                  |
| `q` / `Esc` / `Ctrl+C` | quit                  |

## Supported markdown

- Headings, bold, italic, strikethrough, inline code
- Bulleted, numbered and task lists
- Block quotes, fenced code blocks, horizontal rules
- Tables (plain-text layout), links shown underlined

## Images

Local images (`![alt](path.png)`) are resolved relative to the README's folder and drawn inline. The renderer picks the best protocol the terminal supports (kitty, sixel, iTerm2) and falls back to half-block characters. Remote URLs and images that can't be loaded are shown as `[image: alt]`. An image that is only partly on screen shows its placeholder text instead.

## Build

```sh
cargo build --release
cp target/release/readme ~/.local/bin/
```

Requires a Rust toolchain. Dependencies are pure Rust (`ratatui`, `crossterm`, `pulldown-cmark`, `ratatui-image`, `image`); the system `chafa` library is not needed.
