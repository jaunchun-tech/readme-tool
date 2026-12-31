use std::path::Path;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};
use ratatui_image::{picker::Picker, protocol::StatefulProtocol};

const IMAGE_MAX_COLS: u16 = 60;

pub enum Item {
    Para {
        line: Line<'static>,
        indent: usize,
        wrap: bool,
    },
    Image {
        alt: String,
        src: String,
        idx: Option<usize>,
    },
    Rule,
    Blank,
}

pub struct Loaded {
    pub proto: StatefulProtocol,
    pub width: u32,
    pub height: u32,
}

pub struct Rows {
    pub lines: Vec<Line<'static>>,
    pub slots: Vec<Slot>,
}

pub struct Slot {
    pub first: usize,
    pub cols: u16,
    pub rows: u16,
    pub idx: usize,
    pub alt: String,
}

fn dim() -> Style {
    Style::new().fg(Color::DarkGray)
}

fn code_style() -> Style {
    Style::new().fg(Color::Green)
}

fn inline_code_style() -> Style {
    Style::new().fg(Color::Yellow)
}

fn heading_depth(level: HeadingLevel) -> usize {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn heading_style(depth: usize) -> Style {
    let color = match depth {
        1 => Color::Magenta,
        2 => Color::Cyan,
        3 => Color::Green,
        _ => Color::Yellow,
    };
    Style::new().fg(color).add_modifier(Modifier::BOLD)
}

struct Builder {
    items: Vec<Item>,
    spans: Vec<Span<'static>>,
    style: Style,
    styles: Vec<Style>,
    quote: usize,
    lists: Vec<Option<u64>>,
    indents: Vec<usize>,
    image: Option<(String, String)>,
    code: Option<String>,
}

impl Builder {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            spans: Vec::new(),
            style: Style::new(),
            styles: Vec::new(),
            quote: 0,
            lists: Vec::new(),
            indents: Vec::new(),
            image: None,
            code: None,
        }
    }

    fn open(&mut self, style: Style) {
        self.styles.push(self.style);
        self.style = style;
    }

    fn close(&mut self) {
        self.style = self.styles.pop().unwrap_or_default();
    }

    fn push_text(&mut self, text: &str, style: Style) {
        if let Some((_, alt)) = self.image.as_mut() {
            alt.push_str(text);
        } else if let Some(code) = self.code.as_mut() {
            code.push_str(text);
        } else {
            self.spans.push(Span::styled(text.to_string(), style));
        }
    }

    fn flush(&mut self, wrap: bool) {
        if !self.spans.iter().any(|s| !s.content.trim().is_empty()) {
            self.spans.clear();
            return;
        }
        let mut spans = Vec::new();
        if self.quote > 0 {
            spans.push(Span::styled("│ ".repeat(self.quote), dim()));
        }
        spans.append(&mut self.spans);
        let indent = self.quote * 2 + self.indents.last().copied().unwrap_or(0);
        self.items.push(Item::Para {
            line: Line::from(spans),
            indent,
            wrap,
        });
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => {
                let style = self.style;
                self.push_text(&text, style);
            }
            Event::Code(text) => self.push_text(&text, inline_code_style()),
            Event::SoftBreak => {
                let style = self.style;
                self.push_text(" ", style);
            }
            Event::HardBreak => self.flush(true),
            Event::Rule => {
                self.flush(true);
                self.items.push(Item::Rule);
                self.items.push(Item::Blank);
            }
            Event::TaskListMarker(done) => {
                let marker = if done { "[x] " } else { "[ ] " };
                self.spans.push(Span::raw(marker));
            }
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => {
                self.flush(true);
                let depth = heading_depth(level);
                self.open(heading_style(depth));
                self.spans
                    .push(Span::styled(format!("{} ", "#".repeat(depth)), self.style));
            }
            Tag::BlockQuote(_) => {
                self.flush(true);
                self.quote += 1;
            }
            Tag::CodeBlock(_) => {
                self.flush(true);
                self.code = Some(String::new());
            }
            Tag::List(start) => {
                self.flush(true);
                self.lists.push(start);
            }
            Tag::Item => {
                let base = self.indents.last().copied().unwrap_or(0);
                let marker = match self.lists.last_mut() {
                    Some(Some(n)) => {
                        let marker = format!("{n}. ");
                        *n += 1;
                        marker
                    }
                    _ => "• ".to_string(),
                };
                if base > 0 {
                    self.spans.push(Span::raw(" ".repeat(base)));
                }
                self.indents.push(base + marker.chars().count());
                self.spans.push(Span::raw(marker));
            }
            Tag::Emphasis => {
                let style = self.style.add_modifier(Modifier::ITALIC);
                self.open(style);
            }
            Tag::Strong => {
                let style = self.style.add_modifier(Modifier::BOLD);
                self.open(style);
            }
            Tag::Strikethrough => {
                let style = self.style.add_modifier(Modifier::CROSSED_OUT);
                self.open(style);
            }
            Tag::Link { .. } => {
                let style = self.style.fg(Color::Blue).add_modifier(Modifier::UNDERLINED);
                self.open(style);
            }
            Tag::Image { dest_url, .. } => {
                self.image = Some((dest_url.to_string(), String::new()));
            }
            Tag::Table(_) => self.flush(true),
            Tag::TableHead => {
                let style = self.style.add_modifier(Modifier::BOLD);
                self.open(style);
            }
            Tag::TableCell => {
                if !self.spans.is_empty() {
                    self.spans.push(Span::styled(" │ ", dim()));
                }
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                self.flush(true);
                if self.lists.is_empty() {
                    self.items.push(Item::Blank);
                }
            }
            TagEnd::Heading(_) => {
                self.flush(true);
                self.close();
                self.items.push(Item::Blank);
            }
            TagEnd::BlockQuote(_) => {
                self.flush(true);
                self.quote -= 1;
                self.items.push(Item::Blank);
            }
            TagEnd::CodeBlock => {
                if let Some(code) = self.code.take() {
                    for line in code.lines() {
                        self.items.push(Item::Para {
                            line: Line::styled(format!("  {line}"), code_style()),
                            indent: 0,
                            wrap: false,
                        });
                    }
                }
                self.items.push(Item::Blank);
            }
            TagEnd::List(_) => {
                self.flush(true);
                self.lists.pop();
                if self.lists.is_empty() {
                    self.items.push(Item::Blank);
                }
            }
            TagEnd::Item => {
                self.flush(true);
                self.indents.pop();
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link => {
                self.close();
            }
            TagEnd::Image => {
                if let Some((src, alt)) = self.image.take() {
                    self.flush(true);
                    let alt = if alt.trim().is_empty() {
                        "image".to_string()
                    } else {
                        alt
                    };
                    self.items.push(Item::Image {
                        alt,
                        src,
                        idx: None,
                    });
                }
            }
            TagEnd::Table => self.items.push(Item::Blank),
            TagEnd::TableHead => {
                self.flush(false);
                self.close();
            }
            TagEnd::TableRow => self.flush(false),
            _ => {}
        }
    }
}

pub fn parse(source: &str) -> Vec<Item> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut builder = Builder::new();
    for event in Parser::new_ext(source, options) {
        builder.event(event);
    }
    builder.flush(true);
    builder.items
}

pub fn load_images(items: &mut [Item], base: &Path, picker: &Picker) -> Vec<Loaded> {
    let mut images = Vec::new();
    for item in items.iter_mut() {
        if let Item::Image { src, idx, .. } = item {
            if src.contains("://") || src.starts_with("data:") {
                continue;
            }
            if let Ok(img) = image::open(base.join(src.as_str())) {
                let (width, height) = (img.width(), img.height());
                let proto = picker.new_resize_protocol(img);
                *idx = Some(images.len());
                images.push(Loaded {
                    proto,
                    width,
                    height,
                });
            }
        }
    }
    images
}

fn image_size(image: &Loaded, width: usize) -> (u16, u16) {
    let cols = (width as u16).clamp(1, IMAGE_MAX_COLS);
    let ratio = image.height as f64 / image.width.max(1) as f64;
    let rows = (cols as f64 * ratio * 0.5).ceil().clamp(3.0, 24.0) as u16;
    (cols, rows)
}

pub fn layout(items: &[Item], images: &[Loaded], width: u16) -> Rows {
    let w = width.max(1) as usize;
    let mut rows = Rows {
        lines: Vec::new(),
        slots: Vec::new(),
    };
    for item in items {
        match item {
            Item::Para {
                line,
                indent,
                wrap,
            } => {
                if *wrap {
                    rows.lines.extend(wrap_line(line, *indent, w));
                } else {
                    rows.lines.push(line.clone());
                }
            }
            Item::Rule => rows.lines.push(Line::styled("─".repeat(w), dim())),
            Item::Blank => rows.lines.push(Line::default()),
            Item::Image { alt, idx: None, .. } => {
                rows.lines
                    .push(Line::styled(format!("[image: {alt}]"), dim().add_modifier(Modifier::ITALIC)));
            }
            Item::Image {
                alt,
                idx: Some(idx),
                ..
            } => {
                let (cols, height) = image_size(&images[*idx], w);
                rows.slots.push(Slot {
                    first: rows.lines.len(),
                    cols,
                    rows: height,
                    idx: *idx,
                    alt: alt.clone(),
                });
                rows.lines
                    .push(Line::styled(format!("[image: {alt}]"), dim().add_modifier(Modifier::ITALIC)));
                rows.lines
                    .extend((1..height).map(|_| Line::default()));
            }
        }
    }
    rows
}

struct Piece {
    spans: Vec<Span<'static>>,
    width: usize,
    space_before: bool,
}

fn wrap_line(line: &Line<'static>, cont: usize, width: usize) -> Vec<Line<'static>> {
    let cont = cont.min(width / 2);
    let mut lead: Vec<Span<'static>> = Vec::new();
    let mut pieces: Vec<Piece> = Vec::new();
    let mut cur: Vec<Span<'static>> = Vec::new();
    let mut cur_w = 0;
    let mut cur_space = false;
    let mut space_pending = false;

    for span in &line.spans {
        let mut runs: Vec<(String, bool)> = Vec::new();
        for ch in span.content.chars() {
            let ws = ch.is_whitespace();
            match runs.last_mut() {
                Some((text, kind)) if *kind == ws => text.push(ch),
                _ => runs.push((ch.to_string(), ws)),
            }
        }
        for (text, ws) in runs {
            if ws {
                if !cur.is_empty() {
                    pieces.push(Piece {
                        spans: std::mem::take(&mut cur),
                        width: cur_w,
                        space_before: cur_space,
                    });
                    cur_w = 0;
                    space_pending = true;
                } else if pieces.is_empty() {
                    lead.push(Span::styled(text, span.style));
                } else {
                    space_pending = true;
                }
            } else {
                if cur.is_empty() {
                    cur_space = space_pending;
                    space_pending = false;
                }
                cur_w += text.chars().count();
                cur.push(Span::styled(text, span.style));
            }
        }
    }
    if !cur.is_empty() {
        pieces.push(Piece {
            spans: cur,
            width: cur_w,
            space_before: cur_space,
        });
    }

    let mut lines = Vec::new();
    let mut spans = lead.clone();
    let mut col: usize = lead.iter().map(|s| s.content.chars().count()).sum();
    let mut has_word = false;
    for piece in pieces {
        let mut gap = usize::from(has_word && piece.space_before);
        if has_word && col + gap + piece.width > width {
            lines.push(Line::from(std::mem::take(&mut spans)));
            if cont > 0 {
                spans.push(Span::raw(" ".repeat(cont)));
            }
            col = cont;
            gap = 0;
        }
        if gap == 1 {
            spans.push(Span::raw(" "));
            col += 1;
        }
        spans.extend(piece.spans);
        col += piece.width;
        has_word = true;
    }
    lines.push(Line::from(spans));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(line: &Line) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    fn para_texts(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .filter_map(|item| match item {
                Item::Para { line, .. } => Some(text(line)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn parses_headings_lists_and_emphasis() {
        let items = parse("# Title\n\n- one\n- two\n\nSome **bold** text.\n");
        assert_eq!(
            para_texts(&items),
            vec!["# Title", "• one", "• two", "Some bold text."]
        );
    }

    #[test]
    fn parses_standalone_image() {
        let items = parse("![logo](logo.png)\n");
        assert!(matches!(
            &items[0],
            Item::Image { alt, src, idx: None } if alt == "logo" && src == "logo.png"
        ));
    }

    #[test]
    fn wraps_words_with_continuation_indent() {
        let line = Line::from("aaa bbb ccc");
        let wrapped: Vec<String> = wrap_line(&line, 2, 7).iter().map(text).collect();
        assert_eq!(wrapped, vec!["aaa bbb", "  ccc"]);
    }
}
