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
pub static SEARCH: Icon = Icon {
    name: "hush-search",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="10.5" cy="10.5" r="7.5"/><path d="m16 16 5 5"/></g>"#,
};
pub static PEN: Icon = Icon {
    name: "hush-pen",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M12 4H6a3 3 0 0 0-3 3v11a3 3 0 0 0 3 3h11a3 3 0 0 0 3-3v-6M10 14l1-4L19 2q1-1 2.5.5t.5 2.5l-8 8Z"/></g>"#,
};
pub static DOWN: Icon = Icon {
    name: "hush-down",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="m6 9 6 6 6-6"/></g>"#,
};
pub static BACK: Icon = Icon {
    name: "hush-back",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="m14 5-7 7 7 7"/></g>"#,
};
pub static PIN: Icon = Icon {
    name: "hush-pin",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><g transform="rotate(35 12 12)"><path d="M6 3h12m-10 0v7l-3 3v2h14v-2l-3-3V3M12 15v7"/></g></g>"#,
};
pub static THEME: Icon = Icon {
    name: "hush-theme",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><circle cx="12" cy="12" r="9"/><path d="M12 3v18A9 9 0 0 0 12 3" fill="currentColor"/></g>"#,
};
pub static MORE: Icon = Icon {
    name: "hush-more",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M5 12h.1m7 0h.1m7 0h.1" stroke-width="3.5"/></g>"#,
};
pub static CHECK: Icon = Icon {
    name: "hush-check",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="2"><path d="m5 12.5 4.5 4.5L19 7.5"/></g>"#,
};
pub static IMAGE: Icon = Icon {
    name: "hush-image",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="m3 16 5-5 4 4 3-3 6 6"/><circle cx="16" cy="8.5" r="1.3"/></g>"#,
};
pub static OPEN: Icon = Icon {
    name: "hush-open",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M3 18V6a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V10"/><path d="M3 18 6 11h16l-3 7Z"/></g>"#,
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
pub static RETRY: Icon = Icon {
    name: "hush-retry",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><path d="M20 12a8 8 0 1 1-2.5-5.8M20 3.5V8h-4.5"/></g>"#,
};
pub static KEYS: Icon = Icon {
    name: "hush-keys",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.7"><rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6.5 10h.1m3.6 0h.1m3.6 0h.1m3.6 0h.1M8 14h8"/></g>"#,
};
pub static PLUS: Icon = Icon {
    name: "hush-plus",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.8"><path d="M12 5.5v13M5.5 12h13"/></g>"#,
};
