use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap,
};

use crate::layout::theme::Theme;
use crate::markdown::parser::{DocBlock, TextSpan};

pub struct LayoutNode {
    pub block_index: usize,
    pub y_offset: f32,
    pub height: f32,
    pub buffer: Option<Buffer>,
}

pub struct LayoutEngine {
    pub font_system: FontSystem,
    pub viewport_width: f32,
    pub nodes: Vec<LayoutNode>,
    pub total_content_height: f32,
}

impl LayoutEngine {
    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        let fonts = [
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\consola.ttf",
            r"C:\Windows\Fonts\cascadiamono.ttf",
            r"C:\Windows\Fonts\cascadiacode.ttf",
        ];
        for f in fonts {
            let _ = db.load_font_file(f);
        }
        let font_system = FontSystem::new_with_locale_and_db("zh-CN".to_string(), db);
        Self {
            font_system,
            viewport_width: 800.0,
            nodes: Vec::new(),
            total_content_height: 0.0,
        }
    }

    pub fn layout(&mut self, blocks: &[DocBlock], viewport_width: f32, theme: &Theme) {
        self.viewport_width = viewport_width;
        self.nodes.clear();
        let mut y = 0.0f32;
        let padding = 16.0f32;
        let content_width = (viewport_width - 2.0 * padding).max(1.0);
        for (idx, block) in blocks.iter().enumerate() {
            let (height, buffer) = self.measure_block(block, content_width, theme);
            self.nodes.push(LayoutNode {
                block_index: idx,
                y_offset: y,
                height,
                buffer,
            });
            y += height;
        }
        self.total_content_height = y;
    }

    fn measure_block(
        &mut self,
        block: &DocBlock,
        content_width: f32,
        theme: &Theme,
    ) -> (f32, Option<Buffer>) {
        match block {
            DocBlock::Heading { level, spans } => {
                let size = theme
                    .heading_sizes
                    .get((*level as usize).saturating_sub(1))
                    .copied()
                    .unwrap_or(14.0);
                let metrics = Metrics::new(size, size * 1.3);
                let mut buffer = Buffer::new(&mut self.font_system, metrics);
                let width = content_width.max(1.0);
                buffer.set_size(&mut self.font_system, Some(width), None);
                buffer.set_wrap(&mut self.font_system, Wrap::WordOrGlyph);
                let rich: Vec<(&str, Attrs)> = spans
                    .iter()
                    .map(|s| (s.text.as_str(), span_attrs(s, size, true)))
                    .collect();
                if rich.is_empty() {
                    buffer.set_text(&mut self.font_system, "", Attrs::new().metrics(Metrics::new(size, size)), Shaping::Advanced);
                } else {
                    let default_attrs = Attrs::new().family(Family::SansSerif).metrics(Metrics::new(size, size)).weight(Weight::BOLD);
                    buffer.set_rich_text(&mut self.font_system, rich, default_attrs, Shaping::Advanced);
                }
                let h = buffer_height(&buffer, metrics).max(metrics.line_height) + 12.0;
                (h, Some(buffer))
            }
            DocBlock::Paragraph { spans } => {
                let size = theme.body_size;
                let metrics = Metrics::new(size, size * 1.6);
                let mut buffer = Buffer::new(&mut self.font_system, metrics);
                let width = content_width.max(1.0);
                buffer.set_size(&mut self.font_system, Some(width), None);
                buffer.set_wrap(&mut self.font_system, Wrap::WordOrGlyph);
                let rich: Vec<(&str, Attrs)> = spans
                    .iter()
                    .map(|s| (s.text.as_str(), span_attrs(s, size, false)))
                    .collect();
                if rich.is_empty() {
                    buffer.set_text(&mut self.font_system, "", Attrs::new().metrics(Metrics::new(size, size)), Shaping::Advanced);
                } else {
                    let default_attrs = Attrs::new().family(Family::SansSerif).metrics(Metrics::new(size, size));
                    buffer.set_rich_text(&mut self.font_system, rich, default_attrs, Shaping::Advanced);
                }
                let h = buffer_height(&buffer, metrics).max(metrics.line_height);
                (h, Some(buffer))
            }
            DocBlock::CodeBlock { code, .. } => {
                let size = theme.code_size;
                let metrics = Metrics::new(size, size * 1.4);
                let mut buffer = Buffer::new(&mut self.font_system, metrics);
                let width = content_width.max(1.0);
                buffer.set_size(&mut self.font_system, Some(width), None);
                buffer.set_wrap(&mut self.font_system, Wrap::Glyph);
                let attrs = Attrs::new().family(Family::Monospace).metrics(Metrics::new(size, size));
                buffer.set_text(&mut self.font_system, code, attrs, Shaping::Advanced);
                let h = buffer_height(&buffer, metrics).max(metrics.line_height) + 16.0;
                (h, Some(buffer))
            }
            DocBlock::BlockQuote { blocks } => {
                let inner_width = (content_width - 16.0).max(1.0);
                let mut y = 0.0f32;
                for b in blocks {
                    let (h, _) = self.measure_block(b, inner_width, theme);
                    y += h;
                }
                let h = (y + 8.0).max(16.0);
                (h, None)
            }
            DocBlock::ListItem {
                depth, spans, ..
            } => {
                let indent = (*depth as f32) * 24.0;
                let width = (content_width - indent).max(1.0);
                let size = theme.body_size;
                let metrics = Metrics::new(size, size * 1.6);
                let mut buffer = Buffer::new(&mut self.font_system, metrics);
                buffer.set_size(&mut self.font_system, Some(width), None);
                buffer.set_wrap(&mut self.font_system, Wrap::WordOrGlyph);
                let rich: Vec<(&str, Attrs)> = spans
                    .iter()
                    .map(|s| (s.text.as_str(), span_attrs(s, size, false)))
                    .collect();
                if rich.is_empty() {
                    buffer.set_text(&mut self.font_system, "", Attrs::new().metrics(Metrics::new(size, size)), Shaping::Advanced);
                } else {
                    let default_attrs = Attrs::new().family(Family::SansSerif).metrics(Metrics::new(size, size));
                    buffer.set_rich_text(&mut self.font_system, rich, default_attrs, Shaping::Advanced);
                }
                let h = buffer_height(&buffer, metrics).max(metrics.line_height);
                (h, Some(buffer))
            }
            DocBlock::Table { headers, rows, .. } => {
                let mut height = 0.0f32;
                if !headers.is_empty() {
                    height += self.measure_table_row(headers, content_width, theme);
                }
                for row in rows {
                    height += self.measure_table_row(row, content_width, theme);
                }
                height += 4.0;
                (height.max(16.0), None)
            }
            DocBlock::ThematicBreak => (32.0, None),
        }
    }

    fn measure_table_row(&mut self, cells: &[Vec<TextSpan>], width: f32, theme: &Theme) -> f32 {
        if cells.is_empty() {
            return 20.0;
        }
        let cell_width = (width / cells.len() as f32).max(1.0);
        let size = theme.body_size;
        let mut max_h = 0.0f32;
        for cell in cells {
            let metrics = Metrics::new(size, size * 1.6);
            let mut buffer = Buffer::new(&mut self.font_system, metrics);
            buffer.set_size(&mut self.font_system, Some(cell_width), None);
            buffer.set_wrap(&mut self.font_system, Wrap::WordOrGlyph);
            let rich: Vec<(&str, Attrs)> = cell
                .iter()
                .map(|s| (s.text.as_str(), span_attrs(s, size, false)))
                .collect();
            if rich.is_empty() {
                buffer.set_text(&mut self.font_system, "", Attrs::new().metrics(Metrics::new(size, size)), Shaping::Advanced);
            } else {
                let default_attrs = Attrs::new().family(Family::SansSerif).metrics(Metrics::new(size, size));
                buffer.set_rich_text(&mut self.font_system, rich, default_attrs, Shaping::Advanced);
            }
            max_h = max_h.max(buffer_height(&buffer, metrics));
        }
        max_h + 8.0
    }
}

fn span_attrs(span: &TextSpan, size: f32, bold: bool) -> Attrs<'static> {
    let mut a = Attrs::new().family(Family::SansSerif).metrics(Metrics::new(size, size));
    if bold || span.bold {
        a = a.weight(Weight::BOLD);
    }
    if span.italic {
        a = a.style(Style::Italic);
    }
    if span.code {
        a = a.family(Family::Monospace);
    }
    if let Some(_url) = &span.link_url {
        a = a.color(cosmic_text::Color::rgb(0x09, 0x69, 0xDA));
    }
    a
}

fn buffer_height(buffer: &Buffer, metrics: Metrics) -> f32 {
    let mut h = 0.0f32;
    for run in buffer.layout_runs() {
        h = h.max(run.line_top + run.line_height);
    }
    if h == 0.0 {
        metrics.line_height
    } else {
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::theme::Theme;
    use crate::markdown::parser::parse_markdown;

    #[test]
    fn total_height_positive() {
        let md = "# Title\n\nHello world paragraph with some text.\n";
        let blocks = parse_markdown(md);
        let mut engine = LayoutEngine::new();
        engine.layout(&blocks, 800.0, &Theme::light());
        assert!(engine.total_content_height > 0.0);
        assert_eq!(engine.nodes.len(), blocks.len());
    }

    #[test]
    fn width_affects_height() {
        let md = "This is a fairly long paragraph that should wrap differently at different viewport widths.\n";
        let blocks = parse_markdown(md);
        let mut e1 = LayoutEngine::new();
        e1.layout(&blocks, 400.0, &Theme::light());
        let mut e2 = LayoutEngine::new();
        e2.layout(&blocks, 1000.0, &Theme::light());
        // narrower viewport -> greater or equal height
        assert!(e1.total_content_height >= e2.total_content_height);
    }

    #[test]
    fn cjk_no_truncation() {
        let md = "这是一段中文混排 English text 测试内容，用于验证换行不截断。\n";
        let blocks = parse_markdown(md);
        let mut engine = LayoutEngine::new();
        engine.layout(&blocks, 400.0, &Theme::light());
        assert!(engine.total_content_height > 0.0);
    }

    #[test]
    fn multi_column_table() {
        let md = "| a | b | c | d |\n|---|---|---|---|\n| 1 | 2 | 3 | 4 |\n| 5 | 6 | 7 | 8 |\n";
        let blocks = parse_markdown(md);
        let mut engine = LayoutEngine::new();
        engine.layout(&blocks, 600.0, &Theme::light());
        assert!(engine.total_content_height > 0.0);
        assert!(engine.total_content_height.is_finite());
    }

    #[test]
    fn long_code_line() {
        let md = "```\naaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n```
";
        let blocks = parse_markdown(md);
        let mut engine = LayoutEngine::new();
        engine.layout(&blocks, 300.0, &Theme::light());
        assert!(engine.total_content_height > 0.0);
        assert!(engine.total_content_height.is_finite());
    }
}