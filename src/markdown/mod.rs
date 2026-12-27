pub mod parser;

pub use parser::*;

use pulldown_cmark::{html, Options, Parser};

const GITHUB_MARKDOWN_CSS: &str = include_str!("../../assets/github-markdown.css");

pub fn render_markdown_to_html(md_input: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);

    let parser = Parser::new_ext(md_input, options);
    let mut body_html = String::with_capacity(md_input.len() * 2);
    html::push_html(&mut body_html, parser);

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data: https: http:;">
<style>
{GITHUB_MARKDOWN_CSS}
</style>
</head>
<body>
<article class="markdown-body">
{body_html}
</article>
</body>
</html>"#
    )
}
