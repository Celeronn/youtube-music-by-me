#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod discord;
mod queue;
mod settings;
mod yt;

use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use queue::{Queue, Repeat, Track};
use serde::Deserialize;
use serde_json::json;
use settings::Settings;
use std::sync::mpsc::Sender;
use yt::{Playlist, Yt};

const CSS: &str = include_str!("../assets/style.css");
const AUDIO_JS: &str = include_str!("audio.js");

fn main() {
    use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
    let window = WindowBuilder::new()
        .with_title("Crimson Music")
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(900.0, 600.0));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(Config::new().with_window(window).with_menu(None))
        .launch(App);
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Library,
    History,
    Settings,
}

#[derive(Deserialize)]
struct AudioEvent {
    kind: String,
    pos: f64,
    dur: f64,
}

/// Everything the screens share. Signals are cheap to copy.
#[derive(Clone, Copy)]
struct State {
    yt: Signal<Option<Yt>>,
    discord: Signal<Sender<discord::Msg>>,
    settings: Signal<Settings>,
    audio: Signal<Option<document::Eval>>,
    queue: Signal<Queue>,
    page: Signal<Page>,
    signed_in: Signal<bool>,
    liked: Signal<Vec<Track>>,
    mix: Signal<Vec<Track>>,
    list: Signal<Vec<Track>>,
    list_name: Signal<String>,
    playlists: Signal<Vec<Playlist>>,
    message: Signal<String>,
    playing: Signal<bool>,
    progress: Signal<(f64, f64)>,
    request: Signal<u64>,
}

impl State {
    fn client(self) -> Option<Yt> {
        self.yt.peek().clone()
    }

    fn send(self, cmd: serde_json::Value) {
        if let Some(eval) = *self.audio.peek() {
            let _ = eval.send(cmd);
        }
    }

    fn apply_settings(self) {
        let s = self.settings.peek().clone();
        s.save();
        self.send(json!({ "cmd": "set", "volume": s.volume as f64 / 100.0, "fade": s.fade }));
        if !s.discord {
            let _ = self.discord.peek().send(discord::Msg::Clear);
        }
    }

    fn play(mut self, track: Track) {
        let Some(yt) = self.client() else { return };
        let s = self.settings.peek().clone();
        let id = *self.request.peek() + 1;
        self.request.set(id);
        self.send(json!({ "cmd": "stop" }));
        self.message.set(format!("Loading {}...", track.title));
        spawn_forever(async move {
            let url = yt.stream_url(&track.id, s.high_quality).await;
            if *self.request.peek() != id {
                return; // a newer song was picked while this one loaded
            }
            match url {
                Ok(url) => {
                    self.send(json!({ "cmd": "load", "url": url }));
                    self.playing.set(true);
                    self.progress.set((0.0, 0.0));
                    self.message.set(String::new());
                    if s.discord && !s.discord_app_id.is_empty() {
                        let (title, artist) = if s.discord_show_song {
                            (track.title, track.artist)
                        } else {
                            ("Listening to music".into(), "Crimson Music".into())
                        };
                        let _ = self.discord.peek().send(discord::Msg::Playing {
                            app_id: s.discord_app_id,
                            title,
                            artist,
                        });
                    }
                }
                Err(e) => {
                    self.playing.set(false);
                    self.message.set(format!("Couldn't play that song: {e}"));
                }
            }
        });
    }

    fn play_from(mut self, items: Vec<Track>, index: usize) {
        self.queue.write().start(items, index);
        let current = self.queue.peek().current().cloned();
        if let Some(t) = current {
            self.play(t);
        }
    }

    fn skip(mut self, auto: bool) {
        let next = self.queue.write().next(auto);
        match next {
            Some(t) => self.play(t),
            None => self.playing.set(false),
        }
    }

    fn back(mut self) {
        let previous = self.queue.write().previous();
        if let Some(t) = previous {
            self.play(t);
        }
    }

    fn toggle(mut self) {
        let now = !*self.playing.peek();
        self.playing.set(now);
        self.send(json!({ "cmd": "toggle" }));
    }

    /// Loads the home screen. Also how we find out whether the saved sign-in still works.
    fn refresh(mut self) {
        let Some(yt) = self.client() else { return };
        let s = self.settings.peek().clone();
        self.message.set("Loading your music...".into());
        spawn_forever(async move {
            match yt.liked(&s.language).await {
                Ok(liked) => {
                    self.signed_in.set(true);
                    self.message.set(String::new());
                    let seed = liked.first().map(|t| t.id.clone());
                    self.liked.set(liked);
                    if let Ok(p) = yt.playlists(&s.language).await {
                        self.playlists.set(p);
                    }
                    match seed {
                        Some(id) if s.recommendations => {
                            self.mix
                                .set(yt.radio(&s.language, &id).await.unwrap_or_default());
                        }
                        _ => self.mix.set(Vec::new()),
                    }
                }
                Err(e) => self
                    .message
                    .set(format!("Sign in to load your music. ({e})")),
            }
        });
    }

    /// Shows a list of songs on the library or history page.
    fn open(mut self, name: String, page: Page, source: Source) {
        let Some(yt) = self.client() else { return };
        let lang = self.settings.peek().language.clone();
        self.page.set(page);
        self.list_name.set(name);
        self.list.set(Vec::new());
        self.message.set("Loading...".into());
        spawn_forever(async move {
            let result = match source {
                Source::Saved => yt.saved(&lang).await,
                Source::Playlist(id) => yt.playlist(&lang, &id).await,
                Source::History => yt.history(&lang).await,
                Source::Search(text) => yt.search(&lang, &text).await,
            };
            match result {
                Ok(tracks) => {
                    self.message.set(if tracks.is_empty() {
                        "Nothing here yet.".into()
                    } else {
                        String::new()
                    });
                    self.list.set(tracks);
                }
                Err(e) => self.message.set(format!("Couldn't load that: {e}")),
            }
        });
    }
}

enum Source {
    Saved,
    Playlist(String),
    History,
    Search(String),
}

#[component]
fn App() -> Element {
    let mut s = use_context_provider(|| {
        let client = Yt::new();
        let message = client.as_ref().err().cloned().unwrap_or_default();
        State {
            yt: Signal::new(client.ok()),
            discord: Signal::new(discord::spawn()),
            settings: Signal::new(Settings::load()),
            audio: Signal::new(None),
            queue: Signal::new(Queue::default()),
            page: Signal::new(Page::Home),
            signed_in: Signal::new(false),
            liked: Signal::new(Vec::new()),
            mix: Signal::new(Vec::new()),
            list: Signal::new(Vec::new()),
            list_name: Signal::new(String::new()),
            playlists: Signal::new(Vec::new()),
            message: Signal::new(message),
            playing: Signal::new(false),
            progress: Signal::new((0.0, 0.0)),
            request: Signal::new(0),
        }
    });

    // Start the audio bridge once and listen to it.
    use_future(move || async move {
        let mut s = s;
        let mut eval = document::eval(AUDIO_JS);
        s.audio.set(Some(eval));
        s.apply_settings();
        s.refresh();
        while let Ok(ev) = eval.recv::<AudioEvent>().await {
            match ev.kind.as_str() {
                "time" => s.progress.set((ev.pos, ev.dur)),
                "ended" => s.skip(true),
                _ => {
                    s.playing.set(false);
                    s.message
                        .set("The audio stream failed. Try another song.".into());
                }
            }
        }
    });

    let look = {
        let c = s.settings.read();
        format!(
            "--accent:{};--blur:{}px;--speed:{};--font:'{}'",
            c.accent,
            c.blur,
            100.0 / c.speed.max(1) as f64,
            c.font
        )
    };
    let flat = if s.settings.read().blur == 0 {
        "app flat"
    } else {
        "app"
    };
    let page = (s.page)();
    let message = (s.message)();

    rsx! {
        style { {CSS} }
        div { class: "{flat}", style: "{look}",
            div { class: "bg", div { class: "wedge" } div { class: "stripe a" } div { class: "stripe b" } }
            Side {}
            main { class: "content",
                SearchBar {}
                if !message.is_empty() {
                    div { class: "toast", role: "status", "{message}" }
                }
                // The key restarts the slide-in animation on every page change.
                div { key: "{page as u8}", class: "page",
                    match page {
                        Page::Home => rsx! { Home {} },
                        Page::Library => rsx! { Library {} },
                        Page::History => rsx! { Heading { text: "History" } Grid { tracks: (s.list)() } },
                        Page::Settings => rsx! { SettingsPage {} },
                    }
                }
            }
            PlayerBar {}
        }
    }
}

#[component]
fn Side() -> Element {
    let mut s = use_context::<State>();
    let page = (s.page)();
    let on = move |p: Page| if page == p { "nav on" } else { "nav" };
    rsx! {
        nav { class: "side glass",
            button { class: on(Page::Home), onclick: move |_| s.page.set(Page::Home), "HOME" }
            button { class: on(Page::Library), onclick: move |_| s.open("Saved songs".into(), Page::Library, Source::Saved), "LIBRARY" }
            if s.settings.read().show_history {
                button { class: on(Page::History), onclick: move |_| s.open("History".into(), Page::History, Source::History), "HISTORY" }
            }
            button { class: on(Page::Settings), onclick: move |_| s.page.set(Page::Settings), "SETTINGS" }
        }
    }
}

#[component]
fn SearchBar() -> Element {
    let s = use_context::<State>();
    let mut text = use_signal(String::new);
    rsx! {
        form { class: "search",
            onsubmit: move |e| {
                e.prevent_default();
                let q = text.peek().trim().to_string();
                if !q.is_empty() {
                    s.open(format!("Results for {q}"), Page::Library, Source::Search(q));
                }
            },
            input { class: "glass", placeholder: "Search music...", "aria-label": "Search music", value: "{text}",
                oninput: move |e| text.set(e.value()) }
        }
    }
}

#[component]
fn Heading(text: String) -> Element {
    rsx! { h2 { class: "heading", span { "{text}" } } }
}

#[component]
fn Grid(tracks: Vec<Track>) -> Element {
    let s = use_context::<State>();
    let current = s.queue.read().current().map(|t| t.id.clone());
    rsx! {
        div { class: "grid",
            for (i, t) in tracks.iter().cloned().enumerate() {
                button {
                    key: "{t.id}-{i}",
                    class: if current.as_ref() == Some(&t.id) { "tile on" } else { "tile" },
                    style: "--i:{i.min(17)}",
                    title: "{t.title} - {t.artist}",
                    onclick: {
                        let all = tracks.clone();
                        move |_| s.play_from(all.clone(), i)
                    },
                    img { src: "{t.cover}", alt: "", loading: "lazy", decoding: "async", referrerpolicy: "no-referrer" }
                    span { class: "label", b { "{t.title}" } small { "{t.artist}" } }
                }
            }
        }
    }
}

#[component]
fn Home() -> Element {
    let s = use_context::<State>();
    if !(s.signed_in)() {
        return rsx! { SignIn {} };
    }
    let speed_dial: Vec<Track> = s.liked.read().iter().take(18).cloned().collect();
    let mix = (s.mix)();
    rsx! {
        Heading { text: "Speed dial" }
        Grid { tracks: speed_dial }
        if s.settings.read().recommendations && !mix.is_empty() {
            Heading { text: "For you" }
            Grid { tracks: mix }
        }
    }
}

#[component]
fn SignIn() -> Element {
    let mut s = use_context::<State>();
    let mut cookie = use_signal(String::new);
    rsx! {
        div { class: "panel glass",
            Heading { text: "Sign in" }
            p { "Paste the Cookie header from a signed-in music.youtube.com tab (README has the steps). It gives access to your account, so never share it." }
            input { r#type: "password", "aria-label": "Cookie header", value: "{cookie}", oninput: move |e| cookie.set(e.value()) }
            button { class: "action", onclick: move |_| {
                    let Some(yt) = s.client() else { return };
                    let value = cookie.peek().trim().trim_start_matches("Cookie:").trim().to_string();
                    cookie.set(String::new());
                    spawn_forever(async move {
                        match yt.sign_in(value).await {
                            Ok(()) => s.refresh(),
                            Err(e) => s.message.set(format!("Sign-in failed: {e}")),
                        }
                    });
                }, "SIGN IN" }
        }
    }
}

#[component]
fn Library() -> Element {
    let s = use_context::<State>();
    let name = (s.list_name)();
    rsx! {
        div { class: "chips",
            button { class: "chip", onclick: move |_| s.open("Saved songs".into(), Page::Library, Source::Saved), "SAVED" }
            button { class: "chip", onclick: move |_| {
                    let liked = s.liked.peek().clone();
                    let mut s = s;
                    s.list.set(liked);
                    s.list_name.set("Liked songs".into());
                }, "LIKED" }
            for p in (s.playlists)() {
                button { key: "{p.id}", class: "chip",
                    onclick: {
                        let p = p.clone();
                        move |_| s.open(p.name.clone(), Page::Library, Source::Playlist(p.id.clone()))
                    },
                    "{p.name}" }
            }
        }
        Heading { text: name }
        Grid { tracks: (s.list)() }
    }
}

/// Changes one setting, saves it and applies it.
fn change(mut s: State, f: impl FnOnce(&mut Settings)) {
    f(&mut s.settings.write());
    s.apply_settings();
}

#[component]
fn Toggle(label: String, on: bool, onchange: EventHandler<bool>) -> Element {
    rsx! {
        label { class: "row", span { "{label}" }
            input { r#type: "checkbox", class: "switch", checked: on, onchange: move |e| onchange.call(e.checked()) }
        }
    }
}

#[component]
fn Slider(label: String, min: u32, max: u32, value: u32, onchange: EventHandler<u32>) -> Element {
    rsx! {
        label { class: "row", span { "{label}: {value}" }
            input { r#type: "range", min: "{min}", max: "{max}", value: "{value}",
                oninput: move |e| if let Ok(v) = e.value().parse() { onchange.call(v) } }
        }
    }
}

#[component]
fn SettingsPage() -> Element {
    let mut s = use_context::<State>();
    let c = (s.settings)();
    rsx! {
        div { class: "panel glass",
            Heading { text: "Appearance" }
            label { class: "row", span { "Accent color" }
                input { r#type: "color", value: "{c.accent}", oninput: move |e| change(s, |c| c.accent = e.value()) } }
            Slider { label: "Blur (0 = performance mode)", min: 0, max: 30, value: c.blur, onchange: move |v| change(s, |c| c.blur = v) }
            Slider { label: "Animation speed %", min: 50, max: 200, value: c.speed, onchange: move |v| change(s, |c| c.speed = v) }
            label { class: "row", span { "Title font" }
                select { value: "{c.font}", onchange: move |e| change(s, |c| c.font = e.value()),
                    for f in ["Impact", "Oswald", "Arial Black", "sans-serif"] {
                        option { value: f, selected: c.font == f, "{f}" }
                    }
                } }

            Heading { text: "Content" }
            label { class: "row", span { "Language code (en, ar, ja...)" }
                input { r#type: "text", value: "{c.language}", onchange: move |e| change(s, |c| c.language = e.value()) } }
            Toggle { label: "Recommendations", on: c.recommendations, onchange: move |v| { change(s, |c| c.recommendations = v); s.refresh(); } }

            Heading { text: "Player" }
            Toggle { label: "High audio quality", on: c.high_quality, onchange: move |v| change(s, |c| c.high_quality = v) }
            Slider { label: "Fade in and out (seconds)", min: 0, max: 8, value: c.fade, onchange: move |v| change(s, |c| c.fade = v) }

            Heading { text: "Discord" }
            Toggle { label: "Show on Discord", on: c.discord, onchange: move |v| change(s, |c| c.discord = v) }
            label { class: "row", span { "Discord application ID" }
                input { r#type: "text", value: "{c.discord_app_id}", onchange: move |e| change(s, |c| c.discord_app_id = e.value().trim().to_string()) } }
            Toggle { label: "Show song and artist", on: c.discord_show_song, onchange: move |v| change(s, |c| c.discord_show_song = v) }

            Heading { text: "Privacy" }
            Toggle { label: "Show history page", on: c.show_history, onchange: move |v| change(s, |c| c.show_history = v) }
            button { class: "action", onclick: move |_| {
                    let Some(yt) = s.client() else { return };
                    spawn_forever(async move {
                        match yt.sign_out().await {
                            Ok(()) => {
                                s.send(json!({ "cmd": "stop" }));
                                s.signed_in.set(false);
                                s.playing.set(false);
                                s.liked.set(Vec::new());
                                s.mix.set(Vec::new());
                                s.list.set(Vec::new());
                                s.playlists.set(Vec::new());
                                s.queue.set(Queue::default());
                                s.page.set(Page::Home);
                            }
                            Err(e) => s.message.set(format!("Sign-out failed: {e}")),
                        }
                    });
                }, "SIGN OUT" }
        }
    }
}

fn clock(seconds: f64) -> String {
    let t = if seconds.is_finite() {
        seconds as u64
    } else {
        0
    };
    format!("{}:{:02}", t / 60, t % 60)
}

#[component]
fn PlayerBar() -> Element {
    let mut s = use_context::<State>();
    let track = s.queue.read().current().cloned();
    let (shuffle, repeat) = {
        let q = s.queue.read();
        (q.shuffle, q.repeat)
    };
    let (pos, dur) = (s.progress)();
    let at = if dur > 0.0 {
        (pos / dur * 1000.0) as u32
    } else {
        0
    };
    let volume = s.settings.read().volume;
    rsx! {
        footer { class: "player glass",
            div { class: "seek",
                span { {clock(pos)} }
                input { r#type: "range", min: "0", max: "1000", value: "{at}", "aria-label": "Position",
                    onchange: move |e| if let Ok(v) = e.value().parse::<f64>() { s.send(json!({ "cmd": "seek", "value": v / 1000.0 })) } }
                span { {clock(dur)} }
            }
            div { class: "now",
                if let Some(t) = track {
                    img { src: "{t.cover}", alt: "", referrerpolicy: "no-referrer" }
                    div { b { "{t.title}" } small { "{t.artist}" } }
                } else {
                    div { b { "Nothing playing" } }
                }
            }
            div { class: "controls",
                button { class: "ctl", onclick: move |_| s.back(), "PREV" }
                button { class: "ctl play", onclick: move |_| s.toggle(), if (s.playing)() { "PAUSE" } else { "PLAY" } }
                button { class: "ctl", onclick: move |_| s.skip(false), "NEXT" }
            }
            div { class: "extras",
                button { class: if shuffle { "ctl on" } else { "ctl" }, "aria-pressed": "{shuffle}",
                    onclick: move |_| { let v = !s.queue.peek().shuffle; s.queue.write().shuffle = v; }, "SHUFFLE" }
                button { class: if repeat != Repeat::Off { "ctl on" } else { "ctl" },
                    onclick: move |_| {
                        let next = match s.queue.peek().repeat { Repeat::Off => Repeat::All, Repeat::All => Repeat::One, Repeat::One => Repeat::Off };
                        s.queue.write().repeat = next;
                    },
                    match repeat { Repeat::Off => "REPEAT", Repeat::All => "REPEAT ALL", Repeat::One => "REPEAT 1" } }
                input { r#type: "range", min: "0", max: "100", value: "{volume}", "aria-label": "Volume",
                    oninput: move |e| if let Ok(v) = e.value().parse() { change(s, |c| c.volume = v) } }
            }
        }
    }
}
