//! Cover images, loaded lazily off the window's thread and kept as textures in a bounded cache.
//!
//! The sources are the server's: the picture embedded in the file, then an image file next to
//! it, then (when online extras are on) the Cover Art Archive, found through MusicBrainz. Only
//! bytes that are recognisably JPEG, PNG, GIF, WebP or BMP are decoded and shown. Requests are
//! served newest first, so the covers on screen come before those scrolled past.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions, load::SizedTexture};
use rustmusic_core::config::{DEFAULT_COVERART_URL, DEFAULT_MUSICBRAINZ_URL, parse_base_url};
use rustmusic_core::covers::{embedded_cover, folder_cover, sniff_image_type};
use rustmusic_core::online::{CoverAddress, CoverQuery, OnlineClient};

use crate::audio::Repaint;
use crate::cover_store::{CoverStore, Stored};

/// Side of the square textures, in pixels.
pub const COVER_PIXELS: u32 = 320;
/// Most textures kept at once (about 400 KB each).
pub const MAX_TEXTURES: usize = 160;
/// Largest image file read from a music folder.
const MAX_FILE_BYTES: u64 = 30 * 1024 * 1024;
/// Threads looking for local covers.
const LOCAL_WORKERS: usize = 2;

/// What is needed to find a cover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverRequest {
    /// Identifies the cover in the cache (an album or track id).
    pub key: String,
    /// The audio file whose cover is wanted.
    pub file: PathBuf,
    /// Album artist (or artist) and album name, for the online lookup.
    pub artist: Option<String>,
    pub album: Option<String>,
}

/// The state of one cover.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cover {
    Ready(SizedTexture),
    Loading,
    Missing,
}

enum Slot {
    Loading,
    Ready {
        texture: TextureHandle,
        used: u64,
        /// A deep version of the cover's main colour, for backgrounds.
        colour: Color32,
    },
    Missing,
}

/// A stack of requests shared by worker threads; the newest request is served first, except
/// that the requests marked as urgent are served before all others.
struct Jobs<T> {
    pending: Mutex<Vec<T>>,
    wake: Condvar,
    closed: AtomicBool,
    urgent: fn(&T) -> bool,
}

impl<T> Jobs<T> {
    fn new() -> Arc<Self> {
        Self::with_urgent(|_| false)
    }

    /// A stack whose requests for which `urgent` says yes go first (the newest of them first).
    fn with_urgent(urgent: fn(&T) -> bool) -> Arc<Self> {
        Arc::new(Self {
            pending: Mutex::new(Vec::new()),
            wake: Condvar::new(),
            closed: AtomicBool::new(false),
            urgent,
        })
    }

    fn push(&self, request: T) {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request);
        self.wake.notify_one();
    }

    /// The newest urgent request, or else the newest request, waiting for one; `None` once
    /// closed.
    fn pop(&self) -> Option<T> {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if self.closed.load(Ordering::Relaxed) {
                return None;
            }
            if let Some(index) = pending.iter().rposition(self.urgent) {
                return Some(pending.remove(index));
            }
            if let Some(request) = pending.pop() {
                return Some(request);
            }
            pending = self
                .wake
                .wait(pending)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Takes out the waiting requests for which `drop` says yes.
    fn remove(&self, mut drop: impl FnMut(&T) -> bool) -> Vec<T> {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let mut removed = Vec::new();
        let mut kept = Vec::new();
        for request in pending.drain(..) {
            if drop(&request) {
                removed.push(request);
            } else {
                kept.push(request);
            }
        }
        *pending = kept;
        removed
    }

    fn close(&self) {
        self.closed.store(true, Ordering::Relaxed);
        self.wake.notify_all();
    }
}

type Found = (String, Option<Decoded>);

/// The answer about a cover's web address: the key, and the address with how it was found
/// (`Ok(None)`: none was found) or `Err` when the services could not be asked.
pub type AddressFound = (String, Result<Option<CoverAddress>, ()>);

/// What a cover's web address is looked up for (for Discord): a track, with its album when
/// tagged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressQuery {
    pub album_artist: String,
    pub album: Option<String>,
    pub artist: String,
    pub title: String,
}

/// A job of the online thread.
enum OnlineJob {
    /// Find and download a cover.
    Picture(CoverRequest),
    /// Find the web address of a track's album cover, without downloading it.
    Address { key: String, query: AddressQuery },
}

impl OnlineJob {
    /// The address question of the playing track goes before any picture: a picture can take
    /// many seconds, and Discord waits for the address.
    fn is_address(&self) -> bool {
        matches!(self, Self::Address { .. })
    }
}

/// The cover cache of the window.
pub struct CoverCache {
    slots: HashMap<String, Slot>,
    clock: u64,
    local: Arc<Jobs<CoverRequest>>,
    online_jobs: Arc<Jobs<OnlineJob>>,
    results: Receiver<Found>,
    /// The answers about covers' web addresses (for Discord).
    addresses: Receiver<AddressFound>,
    online: Arc<AtomicBool>,
}

impl CoverCache {
    /// Starts the worker threads. `online` says whether the Cover Art Archive may be asked.
    /// `store` keeps the covers found online on disk (`None`: nothing is written).
    pub fn new(online: bool, repaint: Repaint, store: Option<CoverStore>) -> Self {
        let (sender, results) = mpsc::channel();
        let (address_sender, addresses) = mpsc::channel();
        let local = Jobs::new();
        let online_jobs = Jobs::with_urgent(OnlineJob::is_address);
        let online_flag = Arc::new(AtomicBool::new(online));
        for index in 0..LOCAL_WORKERS {
            let worker = LocalWorker {
                jobs: Arc::clone(&local),
                online_jobs: Arc::clone(&online_jobs),
                online: Arc::clone(&online_flag),
                sender: sender.clone(),
                repaint: Arc::clone(&repaint),
            };
            let spawned = std::thread::Builder::new()
                .name(format!("rustmusic-covers-{index}"))
                .spawn(move || worker.run());
            if let Err(error) = spawned {
                log::error!("cannot start a cover thread: {error}");
            }
        }
        let worker = OnlineWorker {
            jobs: Arc::clone(&online_jobs),
            online: Arc::clone(&online_flag),
            store,
            sender,
            address_sender,
            repaint,
        };
        let spawned = std::thread::Builder::new()
            .name("rustmusic-online-covers".to_owned())
            .spawn(move || worker.run());
        if let Err(error) = spawned {
            log::error!("cannot start the online cover thread: {error}");
        }
        Self {
            slots: HashMap::new(),
            clock: 0,
            local,
            online_jobs,
            results,
            addresses,
            online: online_flag,
        }
    }

    /// Turns the online lookups on or off. Turning them on retries the covers not found.
    pub fn set_online(&mut self, online: bool) {
        self.online.store(online, Ordering::Relaxed);
        if online {
            self.slots.retain(|_, slot| !matches!(slot, Slot::Missing));
        }
    }

    /// The cover for `key`; when it is not known yet, `request` is called and the cover is
    /// looked for in the background.
    pub fn get(&mut self, key: &str, request: impl FnOnce() -> CoverRequest) -> Cover {
        self.clock += 1;
        match self.slots.get_mut(key) {
            Some(Slot::Ready { texture, used, .. }) => {
                *used = self.clock;
                Cover::Ready(SizedTexture::from_handle(texture))
            }
            Some(Slot::Loading) => Cover::Loading,
            Some(Slot::Missing) => Cover::Missing,
            None => {
                self.slots.insert(key.to_owned(), Slot::Loading);
                self.local.push(request());
                Cover::Loading
            }
        }
    }

    /// Turns finished lookups into textures. Call once per frame.
    pub fn poll(&mut self, ctx: &egui::Context) {
        for (key, image) in self.results.try_iter() {
            // A cover the cache gave up waiting for is not stored again.
            let Some(slot) = self.slots.get_mut(&key) else {
                continue;
            };
            *slot = match image {
                Some(decoded) => Slot::Ready {
                    texture: ctx.load_texture(
                        format!("cover:{key}"),
                        decoded.image,
                        TextureOptions::LINEAR,
                    ),
                    used: self.clock,
                    colour: decoded.colour,
                },
                None => Slot::Missing,
            };
        }
        self.evict();
    }

    /// Drops the least recently used textures beyond [`MAX_TEXTURES`].
    fn evict(&mut self) {
        let held = self
            .slots
            .values()
            .filter(|slot| matches!(slot, Slot::Ready { .. }))
            .count();
        if held <= MAX_TEXTURES {
            return;
        }
        let mut ready: Vec<(u64, String)> = self
            .slots
            .iter()
            .filter_map(|(key, slot)| match slot {
                Slot::Ready { used, .. } => Some((*used, key.clone())),
                _ => None,
            })
            .collect();
        if ready.len() <= MAX_TEXTURES {
            return;
        }
        ready.sort_unstable();
        let excess = ready.len() - MAX_TEXTURES;
        for (_, key) in ready.into_iter().take(excess) {
            self.slots.remove(&key);
        }
    }

    /// Asks for the web address of the cover of a track's album (for Discord), through the same
    /// online thread, queue and pace as the covers; the answer comes back through
    /// [`Self::take_addresses`] under `key`.
    pub fn find_address(&self, key: &str, query: AddressQuery) {
        self.online_jobs.push(OnlineJob::Address {
            key: key.to_owned(),
            query,
        });
    }

    /// Drops the waiting address questions other than the one for `key` (the track playing
    /// now) and returns their keys. A question already being answered goes on.
    pub fn drop_addresses_except(&self, key: Option<&str>) -> Vec<String> {
        drop_other_addresses(&self.online_jobs, key)
    }

    /// The answers about covers' web addresses that have arrived. It reads no texture, so it
    /// may be called while the window is hidden.
    pub fn take_addresses(&self) -> Vec<AddressFound> {
        self.addresses.try_iter().collect()
    }

    /// Number of covers being looked for.
    pub fn pending(&self) -> usize {
        self.slots
            .values()
            .filter(|slot| matches!(slot, Slot::Loading))
            .count()
    }

    /// Number of textures held.
    pub fn textures(&self) -> usize {
        self.slots
            .values()
            .filter(|slot| matches!(slot, Slot::Ready { .. }))
            .count()
    }
}

impl Drop for CoverCache {
    fn drop(&mut self) {
        self.local.close();
        self.online_jobs.close();
    }
}

struct LocalWorker {
    jobs: Arc<Jobs<CoverRequest>>,
    online_jobs: Arc<Jobs<OnlineJob>>,
    online: Arc<AtomicBool>,
    sender: Sender<Found>,
    repaint: Repaint,
}

impl LocalWorker {
    fn run(self) {
        while let Some(request) = self.jobs.pop() {
            if let Some(image) = local_cover(&request.file) {
                self.answer(request.key, Some(image));
            } else if self.online.load(Ordering::Relaxed)
                && request.artist.is_some()
                && request.album.is_some()
            {
                self.online_jobs.push(OnlineJob::Picture(request));
            } else {
                self.answer(request.key, None);
            }
        }
    }

    fn answer(&self, key: String, image: Option<Decoded>) {
        // The window may be gone; then nobody needs the answer.
        let _ = self.sender.send((key, image));
        (self.repaint)();
    }
}

struct OnlineWorker {
    jobs: Arc<Jobs<OnlineJob>>,
    online: Arc<AtomicBool>,
    store: Option<CoverStore>,
    sender: Sender<Found>,
    address_sender: Sender<AddressFound>,
    repaint: Repaint,
}

impl OnlineWorker {
    fn run(self) {
        let mut connection: Option<(tokio::runtime::Runtime, OnlineClient)> = None;
        while let Some(job) = self.jobs.pop() {
            let request = match job {
                OnlineJob::Picture(request) => request,
                OnlineJob::Address { key, query } => {
                    let answer = if self.online.load(Ordering::Relaxed) {
                        if connection.is_none() {
                            connection = connect();
                        }
                        match &connection {
                            Some((runtime, client)) => runtime
                                .block_on(client.try_cover_url(&CoverQuery {
                                    album_artist: &query.album_artist,
                                    album: query.album.as_deref(),
                                    artist: &query.artist,
                                    title: &query.title,
                                }))
                                .map_err(|_| ()),
                            None => Err(()),
                        }
                    } else {
                        Err(())
                    };
                    let _ = self.address_sender.send((key, answer));
                    (self.repaint)();
                    continue;
                }
            };
            let mut image = None;
            if self.online.load(Ordering::Relaxed)
                && let (Some(artist), Some(album)) = (&request.artist, &request.album)
            {
                let stored = self
                    .store
                    .as_ref()
                    .map_or(Stored::Unknown, |store| store.lookup(artist, album));
                match stored {
                    Stored::Image(bytes) => image = decode(&bytes),
                    Stored::NotFound => {}
                    Stored::Unknown => {
                        if connection.is_none() {
                            connection = connect();
                        }
                        if let Some((runtime, client)) = &connection {
                            match runtime.block_on(client.try_cover(artist, album)) {
                                Ok(Some(cover)) => {
                                    if let Some(store) = &self.store {
                                        store.store_image(artist, album, &cover.bytes);
                                    }
                                    image = decode(&cover.bytes);
                                }
                                Ok(None) => {
                                    if let Some(store) = &self.store {
                                        store.store_not_found(artist, album);
                                    }
                                }
                                // Not reachable: nothing is written down, it is asked again later.
                                Err(_) => {}
                            }
                        }
                    }
                }
            }
            let _ = self.sender.send((request.key, image));
            (self.repaint)();
        }
    }
}

/// The runtime and client for the online lookups; nothing is sent until a cover is asked for.
fn connect() -> Option<(tokio::runtime::Runtime, OnlineClient)> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .inspect_err(|error| log::error!("cannot start the online runtime: {error}"))
        .ok()?;
    let musicbrainz = parse_base_url(DEFAULT_MUSICBRAINZ_URL).ok()?;
    let coverart = parse_base_url(DEFAULT_COVERART_URL).ok()?;
    let client = OnlineClient::new(musicbrainz, coverart)
        .inspect_err(|error| log::error!("cannot create the online client: {error}"))
        .ok()?;
    Some((runtime, client))
}

impl CoverCache {
    /// The deep main colour of the cover `key`, once it is loaded.
    pub fn colour(&self, key: &str) -> Option<Color32> {
        match self.slots.get(key) {
            Some(Slot::Ready { colour, .. }) => Some(*colour),
            _ => None,
        }
    }
}

/// A decoded cover: the square texture image and a deep version of its main colour.
#[derive(Debug, Clone)]
pub struct Decoded {
    pub image: ColorImage,
    pub colour: Color32,
}

/// The embedded picture of `file`, or else the image file next to it, decoded.
pub fn local_cover(file: &Path) -> Option<Decoded> {
    if let Some(image) = embedded_cover(file).and_then(|cover| decode(&cover.bytes)) {
        return Some(image);
    }
    let path = folder_cover(file)?;
    let too_big = std::fs::metadata(&path).is_ok_and(|metadata| metadata.len() > MAX_FILE_BYTES);
    if too_big {
        return None;
    }
    let bytes = std::fs::read(&path)
        .inspect_err(|error| log::debug!("cannot read {}: {error}", path.display()))
        .ok()?;
    decode(&bytes)
}

/// Decodes image bytes into a square texture image, if they are a recognised image format.
pub fn decode(bytes: &[u8]) -> Option<Decoded> {
    sniff_image_type(bytes)?;
    let image = image::load_from_memory(bytes)
        .inspect_err(|error| log::debug!("cannot decode a cover: {error}"))
        .ok()?;
    let square = image
        .resize_to_fill(
            COVER_PIXELS,
            COVER_PIXELS,
            image::imageops::FilterType::Triangle,
        )
        .to_rgba8();
    let size = [square.width() as usize, square.height() as usize];
    let colour = deep_colour(square.pixels().map(|pixel| pixel.0));
    Some(Decoded {
        image: ColorImage::from_rgba_unmultiplied(size, square.as_raw()),
        colour,
    })
}

/// The main colour of some pixels (an average that favours saturated pixels), made deep:
/// saturated but dark, so that white text stays readable on it.
pub fn deep_colour(pixels: impl Iterator<Item = [u8; 4]>) -> Color32 {
    let (mut r, mut g, mut b, mut total) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
    for [pr, pg, pb, _] in pixels {
        let (fr, fg, fb) = (f32::from(pr), f32::from(pg), f32::from(pb));
        let max = fr.max(fg).max(fb);
        let min = fr.min(fg).min(fb);
        let weight = 0.1 + (max - min) / 255.0;
        r += fr * weight;
        g += fg * weight;
        b += fb * weight;
        total += weight;
    }
    if total <= 0.0 {
        return Color32::BLACK;
    }
    let average = egui::Rgba::from_srgba_unmultiplied(
        (r / total) as u8,
        (g / total) as u8,
        (b / total) as u8,
        255,
    );
    let mut hsva = egui::ecolor::HsvaGamma::from(average);
    hsva.s = hsva.s.clamp(0.45, 0.85);
    hsva.v = 0.36;
    Color32::from(hsva)
}

/// Takes the address questions other than the one for `key` out of `jobs`; returns their keys.
fn drop_other_addresses(jobs: &Jobs<OnlineJob>, key: Option<&str>) -> Vec<String> {
    jobs.remove(|job| match job {
        OnlineJob::Address { key: asked, .. } => Some(asked.as_str()) != key,
        OnlineJob::Picture(_) => false,
    })
    .into_iter()
    .filter_map(|job| match job {
        OnlineJob::Address { key, .. } => Some(key),
        OnlineJob::Picture(_) => None,
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageFormat;

    #[test]
    fn only_real_images_are_decoded() {
        let png = crate::fixture::cover_bytes(100.0, 0, 50, ImageFormat::Png).unwrap();
        let decoded = decode(&png).unwrap();
        assert_eq!(decoded.image.resolution(), [COVER_PIXELS as usize; 2]);
        let [r, g, b, _] = decoded.colour.to_array();
        assert!(
            r.max(g).max(b) < 110,
            "the colour is deep: {:?}",
            decoded.colour
        );
        assert!(decode(b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_none());
        assert!(decode(b"\x89PNG\r\n\x1a\nbut broken").is_none());
        assert!(decode(b"").is_none());
    }

    #[test]
    fn local_covers_come_from_the_tags_or_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        crate::fixture::write_library(dir.path(), false).unwrap();
        let embedded = dir.path().join("The Velvet Hours/Midnight Avenue/01.wav");
        let folder = dir.path().join("Aurora Fields/Northern Lights/02.wav");
        let jpeg = dir.path().join("Compilations/Blue Monday Sessions/03.wav");
        let none = dir.path().join("Neon Bloom/Electric Garden/01.wav");
        assert!(local_cover(&embedded).is_some());
        assert!(local_cover(&folder).is_some());
        assert!(local_cover(&jpeg).is_some());
        assert!(local_cover(&none).is_none());
    }

    #[test]
    fn the_cache_loads_textures_in_the_background() {
        let dir = tempfile::tempdir().unwrap();
        crate::fixture::write_library(dir.path(), false).unwrap();
        let ctx = egui::Context::default();
        let mut cache = CoverCache::new(false, Arc::new(|| {}), None);
        let request = |key: &str, file: &str| CoverRequest {
            key: key.to_owned(),
            file: dir.path().join(file),
            artist: Some("Neon Bloom".to_owned()),
            album: Some("Electric Garden".to_owned()),
        };
        let with = request("with", "Aurora Fields/Northern Lights/01.wav");
        let without = request("without", "Neon Bloom/Electric Garden/01.wav");
        assert_eq!(cache.get("with", || with.clone()), Cover::Loading);
        assert_eq!(cache.get("without", || without.clone()), Cover::Loading);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while cache.pending() > 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
            cache.poll(&ctx);
        }
        assert!(matches!(
            cache.get("with", || unreachable!()),
            Cover::Ready(_)
        ));
        assert_eq!(
            cache.get("without", || unreachable!()),
            Cover::Missing,
            "offline"
        );
        assert_eq!(cache.textures(), 1);
    }

    #[test]
    fn a_track_change_drops_the_other_address_questions() {
        let jobs: Arc<Jobs<OnlineJob>> = Jobs::with_urgent(OnlineJob::is_address);
        let question = |key: &str| OnlineJob::Address {
            key: key.to_owned(),
            query: AddressQuery {
                album_artist: "A".to_owned(),
                album: Some(key.to_owned()),
                artist: "A".to_owned(),
                title: "T".to_owned(),
            },
        };
        jobs.push(question("old"));
        jobs.push(OnlineJob::Picture(CoverRequest {
            key: "picture".to_owned(),
            file: PathBuf::from("/m/a.mp3"),
            artist: None,
            album: None,
        }));
        jobs.push(question("older"));
        jobs.push(question("now"));
        let mut dropped = drop_other_addresses(&jobs, Some("now"));
        dropped.sort();
        assert_eq!(dropped, ["old", "older"]);
        // The question for the track playing now and the picture stay.
        let left: Vec<String> = std::iter::from_fn(|| {
            let pending = jobs.pending.lock().unwrap().len();
            (pending > 0).then(|| match jobs.pop() {
                Some(OnlineJob::Address { key, .. }) => key,
                Some(OnlineJob::Picture(request)) => request.key,
                None => String::new(),
            })
        })
        .collect();
        assert_eq!(left, ["now", "picture"]);
        // Nothing playing: every question goes.
        jobs.push(question("x"));
        assert_eq!(drop_other_addresses(&jobs, None), ["x"]);
    }

    #[test]
    fn address_questions_go_before_pictures_and_the_newest_first() {
        let jobs: Arc<Jobs<OnlineJob>> = Jobs::with_urgent(OnlineJob::is_address);
        let question = |key: &str| OnlineJob::Address {
            key: key.to_owned(),
            query: AddressQuery {
                album_artist: "A".to_owned(),
                album: Some(key.to_owned()),
                artist: "A".to_owned(),
                title: "T".to_owned(),
            },
        };
        let picture = |key: &str| {
            OnlineJob::Picture(CoverRequest {
                key: key.to_owned(),
                file: PathBuf::from("/m/a.mp3"),
                artist: None,
                album: None,
            })
        };
        jobs.push(question("first question"));
        for key in ["picture 1", "picture 2", "picture 3"] {
            jobs.push(picture(key));
        }
        jobs.push(question("second question"));
        jobs.push(picture("picture 4"));
        let order: Vec<String> = std::iter::from_fn(|| {
            let pending = jobs.pending.lock().unwrap().len();
            (pending > 0).then(|| match jobs.pop() {
                Some(OnlineJob::Address { key, .. }) => key,
                Some(OnlineJob::Picture(request)) => request.key,
                None => String::new(),
            })
        })
        .collect();
        assert_eq!(
            order,
            [
                "second question",
                "first question",
                "picture 4",
                "picture 3",
                "picture 2",
                "picture 1"
            ]
        );
    }
}
