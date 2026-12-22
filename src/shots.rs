//! Sample pages with room to breathe, for the pictures and the short films on the site.
use super::*;

impl State {
    pub fn shot(what: &str) -> Self {
        let mut s = Self::demo();
        s.settings.width = 580.;
        s.settings.hints = u8::MAX;
        s.size.set((960., 640.));
        s.library.notes.retain(|n| {
            [
                "Kyoto after dark",
                "The first ferry",
                "Designing for silence",
                "Tokyo listening bars",
                "Morning pages",
            ]
            .contains(&n.title.as_str())
        });
        s.model.page = "all".into();
        s.refresh();
        if what == "home" {
            return s;
        }
        s.demo_editor();
        s.tabs.truncate(1);
        for (name, art) in [
            ("river", "railway"),
            ("field", "flowers"),
            ("coast", "comet"),
        ] {
            let file = std::path::PathBuf::from(format!("/sample/{name}.jpg"));
            if let Some(px) = large(name).or_else(|| worlds::photo(art)) {
                s.pics.put(&file, false, px);
                s.found
                    .insert(("Travel".into(), format!("{name}.jpg")), file);
            }
        }
        let text = match what {
            "write" => "",
            "code" => {
                "# Serving the page\n\nTwo lines are enough.\n\n```sh\ncd web\npython3 -m http.server\n```\n\nThen open it in a browser.\n"
            }
            "row" => {
                "# Three days away\n\nThe line runs along the water.\n\n![The river|270](river.jpg)\n\n![The field|270](field.jpg)\n"
            }
            "size" => {
                "# Three days away\n\nThe line runs along the water.\n\n![The river|300](river.jpg)\n\nWe got off at the last stop.\n"
            }
            "all" => {
                "# Three days away\n\nThe line runs along the water.\n\n![The river](river.jpg) ![The field](field.jpg)\n\nWe got off at the last stop.\n\n![The coast](coast.jpg)\n"
            }
            "vim" | "page" => {
                "# Kyoto after dark\n\nWe crossed the river just as the lanterns came on.\n\nThe last bus had gone, so we walked.\n\nNobody minded.\n"
            }
            _ => {
                "# Three days away\n\nThe line runs along the water.\n\n![The river|440](river.jpg)\n"
            }
        };
        s.edit = TextEdit::new(text);
        s.edit.set_caret(if what == "row" {
            0
        } else {
            text.find("![").unwrap_or(0)
        });
        s.vim.reset(what != "write");
        s.bare = what == "page";
        s
    }
}
/// The same paintings at their full size, when Scripts/site.py has made them.
fn large(name: &str) -> Option<Pixels> {
    let dir = std::env::var_os("HUSH_SCENE_PICTURES")?;
    let data = std::fs::read(std::path::Path::new(&dir).join(format!("{name}.jpg"))).ok()?;
    let (w, h, px) = rune::raster_rgba_contain(&data, 1800, 1200, ImageLimits::new()).ok()?;
    Some(Pixels::from_rgba(w, h, px))
}
