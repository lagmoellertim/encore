use karaoke_plugin_host::*;
use std::path::PathBuf;

#[tokio::test]
async fn test_plugin_discovery_and_search() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let plugins_dir = manifest_dir.join("../../plugins");

    let host = PluginHost::new(&plugins_dir);
    let plugins = host
        .discover_plugins()
        .await
        .expect("Plugin discovery failed");

    assert!(!plugins.is_empty(), "Should discover at least 1 plugin");
    let usdb_plugin = plugins
        .iter()
        .find(|p| p.id == "usdb-downloader")
        .expect("Should find usdb-downloader plugin");

    assert_eq!(usdb_plugin.name, "USDB & YouTube Downloader");
    assert!(usdb_plugin.has_capability(&PluginCapability::SongSearch));
    assert!(usdb_plugin.has_capability(&PluginCapability::SongDownload));

    // Test search
    let search_results = host
        .search_songs(usdb_plugin, "Bohemian")
        .await
        .expect("Search failed");

    assert_eq!(search_results.len(), 1);
    assert_eq!(search_results[0].title, "Bohemian Rhapsody");
    assert_eq!(search_results[0].artist, "Queen");

    // Test download
    let temp_dir = std::env::temp_dir().join("aura_karaoke_test_download");
    let download_result = host
        .download_song(usdb_plugin, "usdb_101", &temp_dir.to_string_lossy())
        .await
        .expect("Download failed");

    assert!(download_result.success);
    assert!(download_result.song_folder.is_some());

    let downloaded_folder = PathBuf::from(download_result.song_folder.unwrap());
    assert!(downloaded_folder.exists());

    // Verify generated UltraStar .txt file can be parsed by karaoke-core!
    let txt_path = downloaded_folder.join("Queen - Bohemian Rhapsody.txt");
    assert!(txt_path.exists());
    let txt_content = std::fs::read_to_string(&txt_path).expect("Read downloaded file");
    let parsed_song = karaoke_core::parse_ultrastar_txt(&txt_content).expect("Parse downloaded song");

    assert_eq!(parsed_song.header.title, "Bohemian Rhapsody");
    assert_eq!(parsed_song.header.artist, "Queen");
    assert_eq!(parsed_song.lines.len(), 2);
}
