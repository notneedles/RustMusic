//! Live check against the real Spotify Web API. Ignored by default; run it with
//! `cargo test --test live -- --ignored` and `SPOTIFY_CLIENT_ID` / `SPOTIFY_CLIENT_SECRET` set.

use rustmusic::Config;
use rustmusic::spotify::SpotifyClient;

#[tokio::test]
#[ignore = "needs Spotify credentials and network access"]
async fn real_token_and_search_deserialise() {
    let config = Config::from_lookup(|name| match name {
        "SPOTIFY_CLIENT_ID" | "SPOTIFY_CLIENT_SECRET" => std::env::var(name).ok(),
        _ => None,
    })
    .expect("SPOTIFY_CLIENT_ID and SPOTIFY_CLIENT_SECRET must be set");
    let client = SpotifyClient::new(&config).expect("HTTP client");

    let response = client
        .search_tracks("Daft Punk One More Time", 5)
        .await
        .expect("token request and search succeed");
    assert!(
        !response.tracks.items.is_empty(),
        "the search returned no tracks"
    );
    let track = &response.tracks.items[0];
    assert!(!track.id.is_empty());
    assert!(!track.name.is_empty());
    assert!(!track.artists.is_empty());
    assert!(!track.album.id.is_empty());

    let candidates = client
        .match_candidates("Daft Punk", "One More Time")
        .await
        .expect("candidate search succeeds");
    assert!(
        rustmusic::matching::best_match("Daft Punk", "One More Time", &candidates).is_some(),
        "the matching rule finds the track"
    );
}
