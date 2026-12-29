//! Dithered artist/album shuffle (ported from `ytm-rs` / Spotify 2014):
//! spreads each artist's songs and albums evenly across the shuffled range
//! so one artist never lands back-to-back when avoidable.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use serde::{Deserialize, Serialize};

use crate::catalog::types::Track;

/// How shuffled queues order upcoming context tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShuffleMode {
    /// Dithered artist/album-spreading shuffle (default).
    #[default]
    Balanced,
    /// Plain Fisher-Yates shuffle without artist spacing.
    #[serde(rename = "random")]
    TrueRandom,
}

/// Returns a permutation of `0..tracks.len()` using `mode`.
pub fn shuffle_order(
    mode: ShuffleMode,
    tracks: &[&Track],
    before: &[&Track],
    seed: u64,
) -> Vec<usize> {
    match mode {
        ShuffleMode::Balanced => dithered_order(tracks, before, seed),
        ShuffleMode::TrueRandom => fisher_yates_order(tracks.len(), seed),
    }
}

fn fisher_yates_order(len: usize, seed: u64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    if len <= 1 {
        return order;
    }
    let mut rng = Rng::new(seed);
    for j in (1..len).rev() {
        order.swap(j, rng.below(j + 1));
    }
    if order.iter().enumerate().all(|(pos, &idx)| pos == idx) {
        order.swap(0, 1);
    }
    order
}

/// Returns a permutation of `0..tracks.len()` that spreads artists and albums,
/// avoiding the artist that ends `before` at index 0 when possible.
pub fn dithered_order(tracks: &[&Track], before: &[&Track], seed: u64) -> Vec<usize> {
    let n = tracks.len();
    if n <= 1 {
        return (0..n).collect();
    }
    let mut rng = Rng::new(seed);
    let artists = groups(tracks.iter().enumerate().map(|(i, t)| (i, artist_key(t))));

    let songs: Vec<Vec<usize>> = artists
        .iter()
        .map(|group| {
            let mut albums = groups(
                group
                    .iter()
                    .map(|&i| (i, norm_key(tracks[i].album.as_ref().map(|a| a.name.as_str())))),
            );
            for album in &mut albums {
                for j in (1..album.len()).rev() {
                    album.swap(j, rng.below(j + 1));
                }
            }
            merge(&albums, None, &mut rng)
        })
        .collect();

    let last = before
        .last()
        .and_then(|t| artist_key(t))
        .and_then(|k| {
            let g = artists
                .iter()
                .position(|s| artist_key(tracks[s[0]]).as_ref() == Some(&k))?;
            let run = before
                .iter()
                .rev()
                .take_while(|t| artist_key(t).as_ref() == Some(&k))
                .count();
            Some((g, run))
        });

    let mut order = merge(&songs, last, &mut rng);
    if order.iter().enumerate().all(|(pos, &idx)| pos == idx) {
        order.swap(0, 1);
    }
    order
}

fn merge(groups: &[Vec<usize>], last: Option<(usize, usize)>, rng: &mut Rng) -> Vec<usize> {
    let placed: Vec<Vec<(f64, usize)>> = groups.iter().map(|g| dither(g, rng)).collect();
    let n: usize = placed.iter().map(Vec::len).sum();
    let ahead = |g| last.filter(|l| l.0 == g).map_or(0, |l| l.1);
    let most = placed
        .iter()
        .enumerate()
        .map(|(g, q)| (q.len() + ahead(g)).div_ceil(n - q.len() + 1))
        .max()
        .unwrap_or(1)
        .max(1);

    let mut taken = vec![0usize; placed.len()];
    let left_in = |g: usize, taken: &[usize]| placed[g].len() - taken[g];

    let mut fronts: BinaryHeap<Reverse<Front>> = placed
        .iter()
        .enumerate()
        .filter(|(_, q)| !q.is_empty())
        .map(|(g, q)| {
            Reverse(Front {
                place: q[0].0,
                group: g,
                at: 0,
            })
        })
        .collect();
    let mut sizes: BinaryHeap<(usize, Reverse<usize>)> = placed
        .iter()
        .enumerate()
        .map(|(g, q)| (q.len(), Reverse(g)))
        .collect();

    let mut order = Vec::with_capacity(n);
    let mut prev = last.map(|l| l.0);
    for left in (1..=n).rev() {
        while sizes
            .peek()
            .is_some_and(|&(len, Reverse(g))| len != left_in(g, &taken))
        {
            sizes.pop();
        }
        let tight = sizes
            .peek()
            .filter(|&&(len, _)| len > most * (left - len))
            .map(|&(_, Reverse(g))| g);
        let Some(g) = tight
            .or_else(|| earliest(&mut fronts, &taken, prev))
            .or_else(|| earliest(&mut fronts, &taken, None))
        else {
            break;
        };
        order.push(placed[g][taken[g]].1);
        taken[g] += 1;
        prev = Some(g);
        if let Some(&(place, _)) = placed[g].get(taken[g]) {
            fronts.push(Reverse(Front {
                place,
                group: g,
                at: taken[g],
            }));
        }
        sizes.push((left_in(g, &taken), Reverse(g)));
    }
    order
}

struct Front {
    place: f64,
    group: usize,
    at: usize,
}

impl Ord for Front {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.place
            .total_cmp(&other.place)
            .then(self.group.cmp(&other.group))
    }
}

impl PartialOrd for Front {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Front {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Front {}

fn earliest(
    fronts: &mut BinaryHeap<Reverse<Front>>,
    taken: &[usize],
    skip: Option<usize>,
) -> Option<usize> {
    let mut held = None;
    let found = loop {
        let Some(Reverse(f)) = fronts.peek() else {
            break None;
        };
        if f.at != taken[f.group] {
            fronts.pop();
        } else if Some(f.group) == skip && held.is_none() {
            held = fronts.pop();
        } else {
            break Some(f.group);
        }
    };
    fronts.extend(held);
    found
}

fn dither(items: &[usize], rng: &mut Rng) -> Vec<(f64, usize)> {
    let n = items.len() as f64;
    let start = rng.unit();
    items
        .iter()
        .enumerate()
        .map(|(j, &i)| ((j as f64 + start + (rng.unit() - 0.5) * 0.2) / n, i))
        .collect()
}

fn groups(items: impl Iterator<Item = (usize, Option<String>)>) -> Vec<Vec<usize>> {
    let mut at = HashMap::new();
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, k) in items {
        match k.map(|k| *at.entry(k).or_insert(out.len())) {
            Some(g) if g < out.len() => out[g].push(i),
            _ => out.push(vec![i]),
        }
    }
    out
}

fn artist_key(t: &Track) -> Option<String> {
    norm_key(t.artists.first().map(|a| a.name.as_str()))
}

fn norm_key(name: Option<&str>) -> Option<String> {
    name.map(|n| n.trim().to_lowercase())
        .filter(|n| !n.is_empty())
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::types::ArtistRef;

    fn song(id: &str, artist: &str) -> Track {
        Track {
            video_id: id.into(),
            title: id.into(),
            artists: vec![ArtistRef {
                name: artist.into(),
                id: None,
            }],
            album: None,
            duration_sec: None,
            explicit: false,
            thumbnail: None,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }

    #[test]
    fn spreads_artists_without_back_to_back_repeats() {
        let tracks = [
            song("a1", "Alpha"),
            song("a2", "Alpha"),
            song("a3", "Alpha"),
            song("b1", "Beta"),
            song("b2", "Beta"),
            song("c1", "Gamma"),
            song("c2", "Gamma"),
        ];
        let cur = song("a0", "Alpha");
        let refs: Vec<&Track> = tracks.iter().collect();
        let order = dithered_order(&refs, &[&cur], 7);
        assert_eq!(order.len(), tracks.len());
        assert_ne!(tracks[order[0]].artists[0].name, "Alpha");
        for w in order.windows(2) {
            assert_ne!(
                tracks[w[0]].artists[0].name,
                tracks[w[1]].artists[0].name
            );
        }
    }

    #[test]
    fn true_random_preserves_all_items_and_mode_serde_round_trips() {
        let tracks: Vec<Track> = (0..12)
            .map(|i| song(&format!("t{i}"), "Same Artist"))
            .collect();
        let refs: Vec<&Track> = tracks.iter().collect();
        let mut order = shuffle_order(ShuffleMode::TrueRandom, &refs, &[], 12345);
        assert_ne!(order, (0..12).collect::<Vec<_>>());
        order.sort_unstable();
        assert_eq!(order, (0..12).collect::<Vec<_>>());

        let json = serde_json::to_string(&ShuffleMode::TrueRandom).unwrap();
        assert_eq!(json, "\"random\"");
        assert_eq!(
            serde_json::from_str::<ShuffleMode>(&json).unwrap(),
            ShuffleMode::TrueRandom
        );
        assert_eq!(
            serde_json::from_str::<ShuffleMode>("\"balanced\"").unwrap(),
            ShuffleMode::Balanced
        );
    }
}
