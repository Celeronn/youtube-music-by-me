//! Discord Rich Presence on its own thread, so a slow or closed Discord never freezes the UI.
use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::sync::mpsc::{channel, Sender};

pub enum Msg {
    Playing {
        app_id: String,
        title: String,
        artist: String,
    },
    Clear,
}

pub fn spawn() -> Sender<Msg> {
    let (tx, rx) = channel::<Msg>();
    std::thread::spawn(move || {
        let mut client: Option<(String, DiscordIpcClient)> = None;
        for msg in rx {
            match msg {
                Msg::Clear => {
                    if let Some((_, c)) = client.as_mut() {
                        let _ = c.clear_activity();
                    }
                }
                Msg::Playing {
                    app_id,
                    title,
                    artist,
                } => {
                    if client.as_ref().map(|(id, _)| id != &app_id).unwrap_or(true) {
                        let mut c = DiscordIpcClient::new(app_id.as_str());
                        client = if c.connect().is_ok() {
                            Some((app_id.clone(), c))
                        } else {
                            None
                        };
                    }
                    let Some((_, c)) = client.as_mut() else {
                        continue;
                    };
                    let act = activity::Activity::new()
                        .activity_type(activity::ActivityType::Listening)
                        .details(title.as_str())
                        .state(artist.as_str());
                    if c.set_activity(act).is_err() {
                        client = None; // reconnect on the next song
                    }
                }
            }
        }
    });
    tx
}
