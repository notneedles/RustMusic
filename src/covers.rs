//! Local cover images: the picture embedded in an audio file, or an image file next to it.
//!
//! Everything here is blocking filesystem work; callers run it on a blocking thread.

use std::fs;
use std::path::{Path, PathBuf};

use lofty::config::ParseOptions;
use lofty::picture::{Picture, PictureType};
use lofty::prelude::TaggedFileExt;
use lofty::probe::Probe;

/// File names (without extension, in order of preference) of cover images next to the music.
pub const COVER_NAMES: &[&str] = &["cover", "folder", "front", "album"];
/// Extensions (in order of preference) of cover images next to the music, with their content
/// types.
pub const COVER_EXTENSIONS: &[(&str, &str)] = &[
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("png", "image/png"),
    ("webp", "image/webp"),
];

/// An image held in memory with its content type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverImage {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// The preference of a file name as a cover image (lower is better), or `None` when the name
/// is not one of [`COVER_NAMES`] with one of [`COVER_EXTENSIONS`]. Case is ignored.
pub fn cover_file_rank(file_name: &str) -> Option<(usize, usize)> {
    let (stem, ext) = file_name.rsplit_once('.')?;
    let name_rank = COVER_NAMES
        .iter()
        .position(|name| stem.eq_ignore_ascii_case(name))?;
    let ext_rank = COVER_EXTENSIONS
        .iter()
        .position(|(candidate, _)| ext.eq_ignore_ascii_case(candidate))?;
    Some((name_rank, ext_rank))
}

/// The content type of a cover image file, from its extension.
pub fn image_content_type(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    COVER_EXTENSIONS
        .iter()
        .find(|(candidate, _)| ext.eq_ignore_ascii_case(candidate))
        .map_or("application/octet-stream", |(_, content_type)| {
            *content_type
        })
}

/// The best cover image file in the folder of `audio_file`, if any. Only regular files are
/// considered (symbolic links are not followed); ties are broken by file name.
pub fn folder_cover(audio_file: &Path) -> Option<PathBuf> {
    let folder = audio_file.parent()?;
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => {
            log::debug!("cannot read folder {}: {error}", folder.display());
            return None;
        }
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            let rank = cover_file_rank(&name)?;
            Some((rank, name, entry.path()))
        })
        .min()
        .map(|(_, _, path)| path)
}

/// Recognises common image formats from their first bytes.
pub fn sniff_image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
        Some("image/webp")
    } else if bytes.starts_with(b"BM") {
        Some("image/bmp")
    } else {
        None
    }
}

/// Chooses the picture to show: the front cover, or else the first picture.
fn choose_picture<'a>(pictures: impl Iterator<Item = &'a Picture> + Clone) -> Option<&'a Picture> {
    let mut usable = pictures.filter(|picture| !picture.data().is_empty());
    usable
        .clone()
        .find(|picture| picture.pic_type() == PictureType::CoverFront)
        .or_else(|| usable.next())
}

/// The picture embedded in `audio_file`, front cover preferred.
pub fn embedded_cover(audio_file: &Path) -> Option<CoverImage> {
    let options = ParseOptions::new()
        .read_properties(false)
        .read_cover_art(true);
    let tagged = match Probe::open(audio_file).and_then(|probe| probe.options(options).read()) {
        Ok(tagged) => tagged,
        Err(error) => {
            log::debug!("cannot read pictures of {}: {error}", audio_file.display());
            return None;
        }
    };
    let picture = choose_picture(tagged.tags().iter().flat_map(|tag| tag.pictures().iter()))?;
    let declared = picture
        .mime_type()
        .map(|mime| mime.as_str().to_ascii_lowercase())
        .filter(|mime| mime.starts_with("image/"));
    let content_type = declared
        .or_else(|| sniff_image_type(picture.data()).map(str::to_owned))
        .unwrap_or_else(|| "application/octet-stream".to_owned());
    Some(CoverImage {
        content_type,
        bytes: picture.data().to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_file_names_are_recognised_without_case() {
        assert_eq!(cover_file_rank("cover.jpg"), Some((0, 0)));
        assert_eq!(cover_file_rank("Cover.JPG"), Some((0, 0)));
        assert_eq!(cover_file_rank("FOLDER.png"), Some((1, 2)));
        assert_eq!(cover_file_rank("front.jpeg"), Some((2, 1)));
        assert_eq!(cover_file_rank("Album.WebP"), Some((3, 3)));
        for name in [
            "cover",
            "cover.gif",
            "cover.jpg.txt",
            "my cover.jpg",
            "covers.jpg",
            "back.jpg",
            ".jpg",
        ] {
            assert_eq!(cover_file_rank(name), None, "{name}");
        }
    }

    #[test]
    fn image_types_come_from_the_extension() {
        assert_eq!(image_content_type(Path::new("a/cover.JPG")), "image/jpeg");
        assert_eq!(image_content_type(Path::new("a/cover.webp")), "image/webp");
        assert_eq!(
            image_content_type(Path::new("a/cover")),
            "application/octet-stream"
        );
    }

    #[test]
    fn the_preferred_folder_image_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("song.mp3");
        fs::write(&song, b"x").unwrap();
        assert_eq!(folder_cover(&song), None);

        fs::write(dir.path().join("Album.png"), b"x").unwrap();
        fs::write(dir.path().join("back.jpg"), b"x").unwrap();
        assert_eq!(folder_cover(&song), Some(dir.path().join("Album.png")));

        fs::write(dir.path().join("FOLDER.jpg"), b"x").unwrap();
        assert_eq!(folder_cover(&song), Some(dir.path().join("FOLDER.jpg")));

        fs::create_dir(dir.path().join("cover.jpg")).unwrap();
        assert_eq!(
            folder_cover(&song),
            Some(dir.path().join("FOLDER.jpg")),
            "folders are not images"
        );
    }

    #[test]
    fn image_formats_are_sniffed() {
        assert_eq!(
            sniff_image_type(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("image/jpeg")
        );
        assert_eq!(
            sniff_image_type(b"\x89PNG\r\n\x1a\n...."),
            Some("image/png")
        );
        assert_eq!(
            sniff_image_type(b"RIFF\0\0\0\0WEBPVP8 "),
            Some("image/webp")
        );
        assert_eq!(sniff_image_type(b"GIF89a"), Some("image/gif"));
        assert_eq!(sniff_image_type(b"RIFF\0\0\0\0WAVE"), None);
        assert_eq!(sniff_image_type(b""), None);
    }

    #[test]
    fn the_front_cover_is_preferred() {
        let back = Picture::unchecked(vec![1])
            .pic_type(PictureType::CoverBack)
            .build();
        let front = Picture::unchecked(vec![2])
            .pic_type(PictureType::CoverFront)
            .build();
        let empty = Picture::unchecked(Vec::new())
            .pic_type(PictureType::CoverFront)
            .build();
        let pictures = [back.clone(), empty.clone(), front.clone()];
        assert_eq!(choose_picture(pictures.iter()), Some(&front));
        let pictures = [empty, back.clone()];
        assert_eq!(choose_picture(pictures.iter()), Some(&back));
        assert_eq!(choose_picture(std::iter::empty()), None);
    }
}
