#!/usr/bin/env python3
"""
Example Decoupled Plugin for AuraKaraoke.
Demonstrates searching USDB songs and downloading them with audio/video.
This script runs in a separate process, isolating any external downloading
tools (yt-dlp, web scrapers) from the main game code.
"""

import sys
import json
import os
from pathlib import Path

# Mock database of songs available via USDB for demonstration & testing
SAMPLE_DATABASE = [
    {
        "id": "usdb_101",
        "title": "Bohemian Rhapsody",
        "artist": "Queen",
        "year": 1975,
        "language": "English",
        "genre": "Rock",
        "has_video": True,
        "bpm": 72.0,
        "gap": 1500,
        "notes": [
            ": 0 4 60 Is",
            ": 4 4 62 this",
            ": 8 8 64 the",
            ": 16 8 65 real",
            ": 24 12 64 life?",
            "- 40",
            ": 42 4 60 Is",
            ": 46 4 62 this",
            ": 50 8 64 just",
            ": 58 12 65 fan-",
            "* 70 8 67 ta-",
            ": 78 8 65 sy?",
            "E"
        ]
    },
    {
        "id": "usdb_102",
        "title": "Never Gonna Give You Up",
        "artist": "Rick Astley",
        "year": 1987,
        "language": "English",
        "genre": "Pop",
        "has_video": True,
        "bpm": 113.3,
        "gap": 800,
        "notes": [
            ": 0 2 61 We're",
            ": 2 2 63 no",
            ": 4 4 65 stran-",
            ": 8 4 63 gers",
            ": 12 4 61 to",
            ": 16 8 63 love",
            "- 28",
            ": 30 2 61 You",
            ": 32 2 63 know",
            ": 34 4 65 the",
            ": 38 4 63 rules",
            "* 42 4 66 and",
            ": 46 4 65 so",
            ": 50 8 63 do",
            ": 58 8 61 I",
            "E"
        ]
    },
    {
        "id": "usdb_103",
        "title": "Take On Me",
        "artist": "a-ha",
        "year": 1985,
        "language": "English",
        "genre": "Synthpop",
        "has_video": True,
        "bpm": 168.0,
        "gap": 2100,
        "notes": [
            ": 0 4 66 We're",
            ": 4 4 66 talk-",
            ": 8 4 66 ing",
            ": 12 4 64 a-",
            ": 16 4 62 way",
            "- 24",
            "* 26 8 74 Take",
            ": 34 8 71 on",
            ": 42 8 67 me",
            "E"
        ]
    }
]

def handle_search(params):
    query = params.get("query", "").lower()
    results = []
    for item in SAMPLE_DATABASE:
        if not query or query in item["title"].lower() or query in item["artist"].lower():
            results.append({
                "id": item["id"],
                "title": item["title"],
                "artist": item["artist"],
                "year": item["year"],
                "language": item["language"],
                "genre": item["genre"],
                "has_video": item["has_video"]
            })
    return results

def handle_download(params):
    song_id = params.get("song_id")
    target_dir = params.get("target_directory")
    
    song_data = next((s for s in SAMPLE_DATABASE if s["id"] == song_id), None)
    if not song_data:
        return {
            "success": False,
            "song_folder": None,
            "message": f"Song ID '{song_id}' not found in USDB database."
        }

    # Create destination directory
    folder_name = f"{song_data['artist']} - {song_data['title']}"
    # Sanitize folder name
    clean_folder_name = "".join(c for c in folder_name if c.isalnum() or c in " ._-")
    dest_path = Path(target_dir) / clean_folder_name
    dest_path.mkdir(parents=True, exist_ok=True)

    # Generate UltraStar .txt file
    txt_filename = f"{clean_folder_name}.txt"
    txt_path = dest_path / txt_filename

    lines = [
        f"#TITLE:{song_data['title']}",
        f"#ARTIST:{song_data['artist']}",
        f"#MP3:audio.mp3",
        f"#BPM:{song_data['bpm']}",
        f"#GAP:{song_data['gap']}",
        f"#GENRE:{song_data['genre']}",
        f"#YEAR:{song_data['year']}",
        f"#LANGUAGE:{song_data['language']}"
    ]
    lines.extend(song_data["notes"])

    with open(txt_path, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")

    return {
        "success": True,
        "song_folder": str(dest_path),
        "message": f"Successfully fetched '{song_data['title']}' UltraStar track."
    }

def main():
    try:
        raw_input = sys.stdin.readline()
        if not raw_input:
            return
        
        request = json.loads(raw_input)
        req_id = request.get("id", 1)
        method = request.get("method")
        params = request.get("params", {})

        if method == "search":
            result = handle_search(params)
            response = {"jsonrpc": "2.0", "id": req_id, "result": result, "error": None}
        elif method == "download":
            result = handle_download(params)
            response = {"jsonrpc": "2.0", "id": req_id, "result": result, "error": None}
        else:
            response = {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": None,
                "error": {"code": -32601, "message": f"Method '{method}' not found"}
            }

        print(json.dumps(response), flush=True)
    except Exception as e:
        err_resp = {
            "jsonrpc": "2.0",
            "id": 1,
            "result": None,
            "error": {"code": -32000, "message": str(e)}
        }
        print(json.dumps(err_resp), flush=True)

if __name__ == "__main__":
    main()
