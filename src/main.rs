mod render;

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    DefaultTerminal, Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Clear, Paragraph},
};
use ratatui_image::{StatefulImage, picker::Picker};

fn find_readme(dir: &Path) -> Option<PathBuf> {
    let mut exact = None;
    let mut loose = None;
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "README.md" {
            exact = Some(path);
        } else if name.eq_ignore_ascii_case("readme.md") && loose.is_none() {
            loose = Some(path);
        }
    }
    exact.or(loose)
}

struct App {
    name: String,
    items: Vec<render::Item>,
    images: Vec<render::Loaded>,
    rows: render::Rows,
    width: u16,
    height: usize,
    scroll: usize,
}

impl App {
    fn relayout(&mut self, width: u16) {
        self.width = width;
        self.rows = render::layout(&self.items, &self.images, width);
    }

    fn draw(&mut self, frame: &mut Frame) {
        let [body, status] =
            Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(frame.area());
        if body.width != self.width {
            self.relayout(body.width);
        }
        self.height = body.height as usize;
        let max = self.rows.lines.len().saturating_sub(self.height);
        self.scroll = self.scroll.min(max);
        let end = (self.scroll + self.height).min(self.rows.lines.len());

        frame.render_widget(Paragraph::new(self.rows.lines[self.scroll..end].to_vec()), body);

        let placeholder = Style::new().fg(Color::DarkGray).add_modifier(Modifier::ITALIC);
        let visible_end = self.scroll + self.height;
        for slot in &self.rows.slots {
            let top = slot.first;
            let bottom = top + slot.rows as usize;
            if top >= self.scroll && bottom <= visible_end {
                let area = Rect {
                    x: body.x,
                    y: body.y + (top - self.scroll) as u16,
                    width: slot.cols.min(body.width),
                    height: slot.rows,
                };
                frame.render_widget(Clear, area);
                frame.render_stateful_widget(
                    StatefulImage::default(),
                    area,
                    &mut self.images[slot.idx].proto,
                );
            } else if top < self.scroll && bottom > self.scroll {
                let row = Rect {
                    x: body.x,
                    y: body.y,
                    width: body.width,
                    height: 1,
                };
                frame.render_widget(
                    Paragraph::new(Line::styled(format!("[image: {}]", slot.alt), placeholder)),
                    row,
                );
            }
        }

        let percent = if max == 0 { 100 } else { self.scroll * 100 / max };
        let bar = format!(" {}  {}%  ↑/↓ scroll · PgUp/PgDn · q quit ", self.name, percent);
        frame.render_widget(
            Paragraph::new(bar).style(Style::new().bg(Color::DarkGray).fg(Color::White)),
            status,
        );
    }

    fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        loop {
            terminal.draw(|frame| self.draw(frame))?;
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                let page = self.height.max(1);
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                    KeyCode::Down | KeyCode::Char('j') => self.scroll = self.scroll.saturating_add(1),
                    KeyCode::Up | KeyCode::Char('k') => self.scroll = self.scroll.saturating_sub(1),
                    KeyCode::PageDown | KeyCode::Char(' ') => {
                        self.scroll = self.scroll.saturating_add(page)
                    }
                    KeyCode::PageUp | KeyCode::Char('b') => {
                        self.scroll = self.scroll.saturating_sub(page)
                    }
                    KeyCode::Home | KeyCode::Char('g') => self.scroll = 0,
                    KeyCode::End | KeyCode::Char('G') => self.scroll = usize::MAX,
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let target = match env::args().nth(1) {
        Some(arg) => PathBuf::from(arg),
        None => env::current_dir()?,
    };
    let path = if target.is_file() {
        target
    } else {
        find_readme(&target)
            .ok_or_else(|| format!("no README.md found in {}", target.display()))?
    };

    let source = fs::read_to_string(&path)?;
    let base = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());

    let picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
    let mut items = render::parse(&source);
    let images = render::load_images(&mut items, &base, &picker);

    let mut app = App {
        name,
        items,
        images,
        rows: render::Rows {
            lines: Vec::new(),
            slots: Vec::new(),
        },
        width: 0,
        height: 0,
        scroll: 0,
    };
    app.relayout(80);

    let mut terminal = ratatui::init();
    let result = app.run(&mut terminal);
    ratatui::restore();
    result?;
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("readme: {err}");
            ExitCode::FAILURE
        }
    }
}
