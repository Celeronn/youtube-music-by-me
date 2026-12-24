//! Play queue. No dependencies, so it can be tested on its own.

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub cover: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Clone, Default)]
pub struct Queue {
    pub items: Vec<Track>,
    pub index: usize,
    pub shuffle: bool,
    pub repeat: Repeat,
    seed: u64,
}

impl Queue {
    pub fn start(&mut self, items: Vec<Track>, index: usize) {
        self.index = index.min(items.len().saturating_sub(1));
        self.items = items;
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    }

    pub fn current(&self) -> Option<&Track> {
        self.items.get(self.index)
    }

    fn random(&mut self) -> usize {
        let mut x = self.seed | 1;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed = x;
        (x >> 16) as usize
    }

    /// `auto` is true when a song ended by itself.
    pub fn next(&mut self, auto: bool) -> Option<Track> {
        let len = self.items.len();
        if len == 0 {
            return None;
        }
        if auto && self.repeat == Repeat::One {
            return self.current().cloned();
        }
        if self.shuffle && len > 1 {
            let step = 1 + self.random() % (len - 1);
            self.index = (self.index + step) % len;
        } else if self.index + 1 < len {
            self.index += 1;
        } else if self.repeat == Repeat::All || !auto {
            self.index = 0;
        } else {
            return None;
        }
        self.current().cloned()
    }

    pub fn previous(&mut self) -> Option<Track> {
        if self.items.is_empty() {
            return None;
        }
        self.index = (self.index + self.items.len() - 1) % self.items.len();
        self.current().cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(n: usize) -> Queue {
        let mut q = Queue::default();
        q.start(
            (0..n)
                .map(|i| Track {
                    id: i.to_string(),
                    title: String::new(),
                    artist: String::new(),
                    cover: String::new(),
                })
                .collect(),
            0,
        );
        q
    }

    #[test]
    fn stops_at_the_end_unless_repeating() {
        let mut q = queue(2);
        assert_eq!(q.next(true).unwrap().id, "1");
        assert!(q.next(true).is_none());
        q.repeat = Repeat::All;
        assert_eq!(q.next(true).unwrap().id, "0");
    }

    #[test]
    fn repeat_one_only_applies_when_a_song_ends() {
        let mut q = queue(3);
        q.repeat = Repeat::One;
        assert_eq!(q.next(true).unwrap().id, "0");
        assert_eq!(q.next(false).unwrap().id, "1");
    }

    #[test]
    fn previous_wraps_and_empty_is_safe() {
        assert_eq!(queue(3).previous().unwrap().id, "2");
        assert!(queue(0).next(false).is_none());
        assert!(queue(0).previous().is_none());
    }

    #[test]
    fn shuffle_never_repeats_the_same_song_twice_in_a_row() {
        let mut q = queue(5);
        q.shuffle = true;
        for _ in 0..500 {
            let before = q.index;
            q.next(true);
            assert_ne!(before, q.index);
        }
    }
}
