//! YouTube Music access through RustyPipe (unofficial API).
use crate::queue::Track;
use rustypipe::{
    client::{RustyPipe, RustyPipeQuery},
    model::TrackItem,
    param::Language,
};

const LIMIT: usize = 300;

#[derive(Clone, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
}

#[derive(Clone)]
pub struct Yt(RustyPipe);

fn track(t: &TrackItem) -> Track {
    Track {
        id: t.id.clone(),
        title: t.name.clone(),
        artist: t
            .artists
            .iter()
            .map(|a| a.name.clone())
            .collect::<Vec<_>>()
            .join(", "),
        // Smallest cover that still looks sharp on a tile.
        cover: t
            .cover
            .iter()
            .find(|c| c.width >= 200)
            .or_else(|| t.cover.last())
            .map(|c| c.url.clone())
            .unwrap_or_default(),
    }
}

fn err(e: rustypipe::error::Error) -> String {
    e.to_string()
}

impl Yt {
    pub fn new() -> Result<Self, String> {
        RustyPipe::builder()
            .storage_dir(crate::settings::data_dir())
            .build()
            .map(Self)
            .map_err(err)
    }

    fn query(&self, lang: &str) -> RustyPipeQuery {
        self.0.query().lang(lang.parse().unwrap_or(Language::En))
    }

    fn mine(&self, lang: &str) -> RustyPipeQuery {
        self.query(lang).authenticated()
    }

    pub async fn sign_in(&self, cookie: String) -> Result<(), String> {
        self.0.user_auth_set_cookie(cookie).await.map_err(err)
    }

    pub async fn sign_out(&self) -> Result<(), String> {
        self.0.user_auth_remove_cookie().await.map_err(err)
    }

    pub async fn liked(&self, lang: &str) -> Result<Vec<Track>, String> {
        let q = self.mine(lang);
        let mut list = q.music_liked_tracks().await.map_err(err)?;
        list.tracks.extend_limit(&q, LIMIT).await.map_err(err)?;
        Ok(list.tracks.items.iter().map(track).collect())
    }

    pub async fn saved(&self, lang: &str) -> Result<Vec<Track>, String> {
        let q = self.mine(lang);
        let mut page = q.music_saved_tracks().await.map_err(err)?;
        page.extend_limit(&q, LIMIT).await.map_err(err)?;
        Ok(page.items.iter().map(track).collect())
    }

    pub async fn playlists(&self, lang: &str) -> Result<Vec<Playlist>, String> {
        let q = self.mine(lang);
        let mut page = q.music_saved_playlists().await.map_err(err)?;
        page.extend_limit(&q, LIMIT).await.map_err(err)?;
        Ok(page
            .items
            .into_iter()
            .map(|p| Playlist {
                id: p.id,
                name: p.name,
            })
            .collect())
    }

    pub async fn playlist(&self, lang: &str, id: &str) -> Result<Vec<Track>, String> {
        let q = self.mine(lang);
        let mut list = q.music_playlist(id).await.map_err(err)?;
        list.tracks.extend_limit(&q, LIMIT).await.map_err(err)?;
        Ok(list.tracks.items.iter().map(track).collect())
    }

    pub async fn history(&self, lang: &str) -> Result<Vec<Track>, String> {
        let page = self.mine(lang).music_history().await.map_err(err)?;
        Ok(page.items.iter().map(|h| track(&h.item)).collect())
    }

    pub async fn radio(&self, lang: &str, id: &str) -> Result<Vec<Track>, String> {
        let page = self.query(lang).music_radio_track(id).await.map_err(err)?;
        Ok(page.items.iter().map(track).collect())
    }

    pub async fn search(&self, lang: &str, text: &str) -> Result<Vec<Track>, String> {
        let found = self
            .query(lang)
            .music_search_tracks(text)
            .await
            .map_err(err)?;
        Ok(found.items.items.iter().map(track).collect())
    }

    /// Returns a temporary direct URL for the song's audio.
    pub async fn stream_url(&self, id: &str, high: bool) -> Result<String, String> {
        let player = self.0.query().player(id).await.map_err(err)?;
        let streams = player.audio_streams.iter();
        let best = if high {
            streams.max_by_key(|s| s.bitrate)
        } else {
            streams.min_by_key(|s| s.bitrate)
        };
        best.map(|s| s.url.clone())
            .ok_or_else(|| "No audio stream for this song".to_string())
    }
}
