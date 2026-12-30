use rune::Icon;
pub static SPLIT: Icon = Icon {
    name: "hush-split",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M13 4v16"/><path d="M16 8h2m-2 3h2" stroke-width="1.2"/></g>"#,
};
pub static FOLDER: Icon = Icon {
    name: "hush-folder",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M3 7a2 2 0 0 1 2-2h5l2.5 3H19a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></g>"#,
};
pub static PEN: Icon = Icon {
    name: "hush-pen",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M12 4H6a3 3 0 0 0-3 3v11a3 3 0 0 0 3 3h11a3 3 0 0 0 3-3v-6M10 14l1-4L19 2q1-1 2.5.5t.5 2.5l-8 8Z"/></g>"#,
};
pub static THEME: Icon = Icon {
    name: "hush-theme",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="12" cy="12" r="9"/><path d="M12 3v18A9 9 0 0 0 12 3" fill="currentColor"/></g>"#,
};
pub static CHECK: Icon = Icon {
    name: "hush-check",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="2"><path d="m5 12.5 4.5 4.5L19 7.5"/></g>"#,
};
pub static TYPE: Icon = Icon {
    name: "hush-type",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M3 18 8.5 5 14 18M5 13.5h7"/><circle cx="18" cy="15" r="3"/><path d="M21 12v6"/></g>"#,
};
pub static CLOSE: Icon = Icon {
    name: "hush-close",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="2.2"><path d="m5 5 14 14M19 5 5 19"/></g>"#,
};
/// Lines of text under a lens: search inside notes.
pub static INSIDE: Icon = Icon {
    name: "hush-inside",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M3 5h18M3 11h6M3 17h6"/><circle cx="15.5" cy="14.5" r="4"/><path d="m18.5 17.5 3 3"/></g>"#,
};
pub static SIDE: Icon = Icon {
    name: "hush-side",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9.5 4v16"/></g>"#,
};
pub static FIND: Icon = Icon {
    name: "hush-find",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.8"><circle cx="10.5" cy="10.5" r="6.5"/><path d="m15.5 15.5 5 5"/></g>"#,
};
pub static PLUS: Icon = Icon {
    name: "hush-plus",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.7"><path d="M12 5v14M5 12h14"/></g>"#,
};

pub static BACK: Icon = Icon {
    name: "hush-back",
    view: 24.,
    body: r##"<path d="M15 5l-7 7 7 7" fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="2"/>"##,
};
/// A note.
pub static PAGE: Icon = Icon {
    name: "hush-page",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M7 3.5h7l5 5V18a2.5 2.5 0 0 1-2.5 2.5h-9A2.5 2.5 0 0 1 5 18V5.5a2 2 0 0 1 2-2Z"/><path d="M14 3.5V9h5"/></g>"##,
};
/// Every note.
pub static NOTES: Icon = Icon {
    name: "hush-notes",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M8 3.5h9A2.5 2.5 0 0 1 19.5 6v10"/><rect x="4.5" y="7" width="11.5" height="13.5" rx="2.5"/><path d="M8 12h4.5M8 15.5h3"/></g>"##,
};
pub static PIN: Icon = Icon {
    name: "hush-pin",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M9 3.5h6l-.8 6.2 3.3 3.8h-11l3.3-3.8ZM12 13.5v7"/></g>"##,
};
pub static PHOTO: Icon = Icon {
    name: "hush-photo",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="3.5" y="4.5" width="17" height="15" rx="3"/><circle cx="8.8" cy="9.6" r="1.6"/><path d="m4 17 5-4 3.5 2.8L16 12l4.5 4"/></g>"##,
};
/// Code.
pub static SOURCE: Icon = Icon {
    name: "hush-source",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="m8.5 7-5 5 5 5M15.5 7l5 5-5 5"/></g>"##,
};
pub static TRASH: Icon = Icon {
    name: "hush-trash",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M4 6.5h16M9 6.5V5a1.5 1.5 0 0 1 1.5-1.5h3A1.5 1.5 0 0 1 15 5v1.5M6 6.5l.9 11.6a2.5 2.5 0 0 0 2.5 2.4h5.2a2.5 2.5 0 0 0 2.5-2.4L18 6.5M10 11v5M14 11v5"/></g>"##,
};
/// Settings, as sliders.
pub static GEAR: Icon = Icon {
    name: "hush-gear",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M4 7.5h7M17 7.5h3M4 16.5h3M13 16.5h7"/><circle cx="14" cy="7.5" r="2.7"/><circle cx="10" cy="16.5" r="2.7"/></g>"##,
};
/// The keyboard.
pub static BOARD: Icon = Icon {
    name: "hush-board",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="2.5" y="6" width="19" height="12.5" rx="2.8"/><path d="M6.5 10h.1M10.2 10h.1M13.8 10h.1M17.5 10h.1M8.5 14.5h7"/></g>"##,
};
/// Where quick thoughts land.
pub static TRAY: Icon = Icon {
    name: "hush-tray",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M4 13.5 6.4 6a2 2 0 0 1 1.9-1.5h7.4A2 2 0 0 1 17.6 6L20 13.5v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2ZM4 13.5h4.5l1.2 2.5h4.6l1.2-2.5H20"/></g>"##,
};
/// A tight list.
pub static ROWS: Icon = Icon {
    name: "hush-rows",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M4 6.5h16M4 12h16M4 17.5h16"/></g>"##,
};
pub static CROP: Icon = Icon {
    name: "hush-crop",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M7 2.5V15a2 2 0 0 0 2 2h12.5M2.5 7H15a2 2 0 0 1 2 2v12.5"/></g>"##,
};
/// Draw on a picture.
pub static PENCIL: Icon = Icon {
    name: "hush-pencil",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="m4 20 1.2-4.6L16.4 4.2a1.7 1.7 0 0 1 2.4 0l1 1a1.7 1.7 0 0 1 0 2.4L8.6 18.8ZM14.2 6.4l3.4 3.4"/></g>"##,
};
/// As large as the window.
pub static LARGE: Icon = Icon {
    name: "hush-large",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7"/></g>"##,
};
/// Two sheets.
pub static COPY: Icon = Icon {
    name: "hush-copy",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="8.5" y="8.5" width="12" height="12" rx="2.6"/><path d="M15.5 5.5V5A1.8 1.8 0 0 0 13.7 3.300H5.200A1.800 1.800 0 0 0 3.400 5.1v8.500A1.800 1.800 0 0 0 5.200 15.400h.4"/></g>"##,
};
/// A quarter turn.
pub static TURN: Icon = Icon {
    name: "hush-turn",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M19.500 12a7.500 7.500 0 1 1-2.200-5.300L20 9.400M20 4.500v4.900h-4.900"/></g>"##,
};
/// Left to right.
pub static FLIP: Icon = Icon {
    name: "hush-flip",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M12 3.500v17" stroke-dasharray="2.500 3"/><path d="M8.500 7v10L3.500 17ZM15.500 7v10l5 0Z"/></g>"##,
};
/// Keep a copy.
pub static SAVE: Icon = Icon {
    name: "hush-save",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M12 4v11M7.500 10.800 12 15.300l4.500-4.500M4.500 19.500h15"/></g>"##,
};
pub static ARROW: Icon = Icon {
    name: "hush-arrow",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M5 19 19 5M9.500 5H19v9.500"/></g>"##,
};
pub static FRAME: Icon = Icon {
    name: "hush-frame",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="4" y="5.500" width="16" height="13" rx="1.500"/></g>"##,
};
pub static LIGHT: Icon = Icon {
    name: "hush-light",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M4 9.500h16M4 14.500h16" stroke-width="4.400" stroke-opacity=".55" stroke-linecap="butt"/></g>"##,
};
pub static SMEAR: Icon = Icon {
    name: "hush-smear",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M5 5h.1M12 5h.1M19 5h.1M5 12h.1M12 12h.1M19 12h.1M5 19h.1M12 19h.1M19 19h.1" stroke-width="3.400"/></g>"##,
};
pub static WARN: Icon = Icon {
    name: "hush-warn",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V13M12 16.4h.1"/></g>"##,
};
/// How much of a list is ticked, in quarters: an open ring, slices of a pie, and a tick.
pub static RINGS: [Icon; 5] = [
    Icon {
        name: "hush-ring-0",
        view: 24.,
        body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="12" cy="12" r="8"/></g>"##,
    },
    Icon {
        name: "hush-ring-1",
        view: 24.,
        body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="12" cy="12" r="8"/><path d="M12 12V7.4A4.6 4.6 0 0 1 16.60 12.00Z" fill="currentColor" stroke="none"/></g>"##,
    },
    Icon {
        name: "hush-ring-2",
        view: 24.,
        body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="12" cy="12" r="8"/><path d="M12 12V7.4A4.6 4.6 0 0 1 12.00 16.60Z" fill="currentColor" stroke="none"/></g>"##,
    },
    Icon {
        name: "hush-ring-3",
        view: 24.,
        body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="12" cy="12" r="8"/><path d="M12 12V7.4A4.6 4.6 0 1 1 7.40 12.00Z" fill="currentColor" stroke="none"/></g>"##,
    },
    Icon {
        name: "hush-ring-4",
        view: 24.,
        body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="12" cy="12" r="8"/><path d="m8.3 12.3 2.6 2.5 4.8-5.3"/></g>"##,
    },
];
/// Words under a picture.
pub static QUOTE: Icon = Icon {
    name: "hush-quote",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="4" y="4.5" width="16" height="9.5" rx="1.500"/><path d="M7.500 19h9"/></g>"##,
};
/// Words on a picture.
pub static LETTER: Icon = Icon {
    name: "hush-letter",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M5 7.5V5h14v2.5M12 5v14M9.5 19h5"/></g>"##,
};
/// A pen's stroke.
pub static SCRIBBLE: Icon = Icon {
    name: "hush-scribble",
    view: 24.,
    body: r##"<path d="M3.5 15.5c3-8 6.500-11 7.500-9s-4.500 9.500-2.500 10.500 5-7 7-6-1.500 5 .5 6 3.500-1.500 4.500-3" fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.8"/>"##,
};
pub static MINUS: Icon = Icon {
    name: "hush-minus",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="2"><path d="M5 12h14"/></g>"#,
};
pub static LESS: Icon = Icon {
    name: "hush-less",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="2"><path d="m14.5 5-7 7 7 7"/></g>"#,
};
pub static MORE: Icon = Icon {
    name: "hush-more",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="2"><path d="m9.5 5 7 7-7 7"/></g>"#,
};
pub static DOWN: Icon = Icon {
    name: "hush-down",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="2.4"><path d="m5 9 7 7 7-7"/></g>"#,
};
/// Less light.
pub static DIM: Icon = Icon {
    name: "hush-dim",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="12" cy="12" r="4"/><path d="M12 8a4 4 0 0 1 0 8Z" fill="currentColor"/><path d="M12 3v1.500M12 19.500V21M3 12h1.500M19.500 12H21M5.600 5.600l1.100 1.100M17.300 17.300l1.100 1.100M18.400 5.600l-1.100 1.100M6.700 17.300l-1.100 1.100"/></g>"#,
};
/// A panel with words in it.
pub static BLOCK: Icon = Icon {
    name: "hush-block",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="3.500" y="5" width="17" height="14" rx="3"/><circle cx="8" cy="9.500" r="1"/><path d="M11.500 9.500H16M7.500 14.500H14"/></g>"#,
};
/// A row under another.
pub static ROW_UNDER: Icon = Icon {
    name: "hush-row-under",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="3.500" y="4" width="17" height="6.500" rx="2"/><path d="M12 14.500v6M9 17.500h6"/></g>"#,
};
/// A row taken away.
pub static ROW_OUT: Icon = Icon {
    name: "hush-row-out",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="3.500" y="4" width="17" height="6.500" rx="2"/><path d="m9.800 15.300 4.400 4.400M14.200 15.300l-4.400 4.400"/></g>"#,
};
/// A column beside another.
pub static COLUMN_AFTER: Icon = Icon {
    name: "hush-column-after",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="4" y="3.500" width="6.500" height="17" rx="2"/><path d="M14.500 12h6M17.500 9v6"/></g>"#,
};
/// A column taken away.
pub static COLUMN_OUT: Icon = Icon {
    name: "hush-column-out",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="4" y="3.500" width="6.500" height="17" rx="2"/><path d="m15.300 9.800 4.400 4.400M19.700 9.800l-4.400 4.400"/></g>"#,
};
/// A box with its tick.
pub static TICK: Icon = Icon {
    name: "hush-tick",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="4" y="4" width="16" height="16" rx="4.500"/><path d="m8.300 12.300 2.600 2.600 4.900-5.300"/></g>"#,
};
/// Lines on the middle.
pub static ALIGN: Icon = Icon {
    name: "hush-align",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M4 6h16M7.500 12h9M5.500 18h13"/></g>"#,
};
