//! Sample pages with room to breathe, for the pictures and the short films on the site.
use super::*;

impl State {
    pub fn shot(what: &str) -> Self {
        let mut s = Self::demo();
        s.settings.width = 640.;
        s.settings.hints = u8::MAX;
        s.size.set((1440., 900.));
        s.library.notes.retain(|n| {
            [
                "Kyoto after dark",
                "The first ferry",
                "Designing for silence",
                "Tokyo listening bars",
                "Morning pages",
                "Kyoto on foot",
                "Books to come back to",
                "The art of noticing",
            ]
            .contains(&n.title.as_str())
        });
        // Paragraphs with air between them.
        for n in &mut s.library.notes {
            let lines: Vec<_> = n.content.lines().filter(|l| !l.is_empty()).collect();
            n.content = lines.join("\n\n").into()
        }
        // Late enough for all of today's notes to have been written.
        s.easel.fixed = Some(22.8);
        s.model.page = "all".into();
        s.refresh();
        if what == "home" {
            return s;
        }
        let text = match what {
            "write" => "",
            "code" => {
                "# Serving the page\n\nTwo lines are enough.\n\n```sh\ncd web\npython3 -m http.server\n```\n\nThen open it in a browser.\n"
            }
            "row" => {
                "# Three days away\n\nThe line runs along the water.\n\n![The river|320](river.jpg)\n\n![The field|320](field.jpg)\n"
            }
            "size" => {
                "# Three days away\n\nThe line runs along the water.\n\n![The river|360](river.jpg)\n\nWe got off at the last stop.\n"
            }
            "all" => {
                "# Three days away\n\nThe line runs along the water.\n\n![The river](river.jpg) ![The field](field.jpg)\n\nWe got off at the last stop.\n\n![The coast](coast.jpg)\n"
            }
            "table" => {
                "# Three days away\n\nWhat it came to.\n\n| Day | Where | Spent |\n| :-- | :-- | --: |\n| Friday | The river, by train | 1,850 |\n| Saturday | The field | 300 |\n| Sunday | *Nowhere at all* | 0 |\n\nWorth it.\n"
            }
            "hush" => {
                "# Kyoto after dark\n\nWe crossed the river just as the lanterns came on. The water turned into a long ribbon of broken orange light, and somewhere a shop was playing music far too loud.\n\nThe last bus had gone, so we walked. It was further than it looked on the map, and neither of us said so.\n\nAt the top of the hill the whole city was quiet. We sat on the wall and shared the second peach.\n\nNobody minded the time.\n"
            }
            "messy" => {
                "# Three days away\nWhat to bring:\n* The camera\n      * and its strap\n+ Two peaches\n## The plan\n1) Wake at five\n1) Catch the first ferry\n\n\n\n|Day|Where|Spent|\n|-|-|-:|\n|Friday|The river, by train|1,850|\n|Saturday|The field|300|\n"
            }
            "vim" | "page" => {
                "# Kyoto after dark\n\nWe crossed the river just as the lanterns came on.\n\nThe last bus had gone, so we walked.\n\nNobody minded.\n"
            }
            _ => {
                "# Three days away\n\nThe line runs along the water.\n\n![The river|560](river.jpg)\n"
            }
        };
        // The tab goes by the note's own first line.
        if let Some(name) = title(text) {
            let n = &mut s.library.notes[0];
            n.id = n.id.replace(&n.title, name);
            n.title = name.into();
            n.content = text.into();
        }
        // Begun late in the evening, and the sky stays that way when it is saved.
        s.library.notes[0].born = chrono::Local::now()
            .date_naive()
            .and_hms_opt(22, 42, 0)
            .and_then(|t| t.and_local_timezone(chrono::Local).single())
            .map(Into::into);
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
        s.edit = TextEdit::new(text);
        s.edit.set_caret(match what {
            "row" => 0,
            "hush" => text.find("We crossed").unwrap_or(0),
            "table" | "messy" => text.find("Friday").unwrap_or(0),
            _ => text.find("![").unwrap_or(0),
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
fn title(text: &str) -> Option<&str> {
    Some(text.lines().next()?.trim_start_matches(['#', ' '])).filter(|t| !t.is_empty())
}
