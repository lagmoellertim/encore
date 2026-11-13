/*
 * The workbench's 40 base songs: real, well-known songs. This file has no imports, so scripts/fetch-workbench-covers.ts
 * can read the same list under plain Node and download each song's album cover (see that script).
 * The flags keep the mix the screens need: duets (indices 11, 18, 28, 35), with and without video, long titles and
 * artists (9, 12, 18, 32, 39), favorites (4, 22) and golden notes (6, 24, 37). Years are release years; durations
 * are approximate.
 */

export interface SongSpec {
  title: string;
  artist: string;
  year: number;
  /** m:ss */
  duration: string;
  genre: string;
  video?: boolean;
  duet?: boolean;
  favorite?: boolean;
  golden?: boolean;
}

export const SONG_SPECS: SongSpec[] = [
  { title: 'Dancing Queen', artist: 'ABBA', year: 1976, duration: '3:50', genre: 'Pop', video: true },
  { title: 'Mr. Brightside', artist: 'The Killers', year: 2003, duration: '3:43', genre: 'Rock', video: true },
  { title: 'Take On Me', artist: 'a-ha', year: 1985, duration: '3:46', genre: 'Synth Pop' },
  { title: 'Wonderwall', artist: 'Oasis', year: 1995, duration: '4:18', genre: 'Rock' },
  { title: 'Uptown Funk', artist: 'Mark Ronson', year: 2014, duration: '4:30', genre: 'Pop', video: true, favorite: true },
  { title: 'Sweet Caroline', artist: 'Neil Diamond', year: 1969, duration: '3:21', genre: 'Pop' },
  { title: 'Levitating', artist: 'Dua Lipa', year: 2020, duration: '3:23', genre: 'Dance', video: true, golden: true },
  { title: 'Respect', artist: 'Aretha Franklin', year: 1967, duration: '2:28', genre: 'Soul' },
  { title: 'Blinding Lights', artist: 'The Weeknd', year: 2019, duration: '3:20', genre: 'Pop', video: true },
  { title: "I Still Haven't Found What I'm Looking For", artist: 'U2', year: 1987, duration: '4:37', genre: 'Rock' },
  { title: 'Oh Happy Day', artist: 'Edwin Hawkins Singers', year: 1969, duration: '2:50', genre: 'Gospel' },
  { title: 'Under Pressure', artist: 'Queen & David Bowie', year: 1981, duration: '4:08', genre: 'Rock', duet: true },
  { title: 'Killing Me Softly With His Song', artist: 'Roberta Flack', year: 1973, duration: '4:58', genre: 'Soul' },
  { title: "Sweet Child O' Mine", artist: 'Guns N\' Roses', year: 1988, duration: '5:56', genre: 'Rock', video: true },
  { title: 'Rolling in the Deep', artist: 'Adele', year: 2010, duration: '3:48', genre: 'Pop' },
  { title: 'Smells Like Teen Spirit', artist: 'Nirvana', year: 1991, duration: '5:01', genre: 'Rock', video: true },
  { title: 'Billie Jean', artist: 'Michael Jackson', year: 1983, duration: '4:54', genre: 'Pop' },
  { title: 'Fast Car', artist: 'Tracy Chapman', year: 1988, duration: '4:56', genre: 'Folk' },
  { title: 'Ain\'t No Mountain High Enough', artist: 'Marvin Gaye & Tammi Terrell', year: 1967, duration: '2:30', genre: 'Soul', duet: true },
  { title: 'Bad Guy', artist: 'Billie Eilish', year: 2019, duration: '3:14', genre: 'Pop' },
  { title: 'Hey Ya!', artist: 'OutKast', year: 2003, duration: '3:55', genre: 'Pop', video: true },
  { title: 'Born to Run', artist: 'Bruce Springsteen', year: 1975, duration: '4:30', genre: 'Rock' },
  { title: 'Shake It Off', artist: 'Taylor Swift', year: 2014, duration: '3:39', genre: 'Pop', video: true, favorite: true },
  { title: 'Lose Yourself', artist: 'Eminem', year: 2002, duration: '5:26', genre: 'Hip Hop' },
  { title: "Don't Stop Me Now", artist: 'Queen', year: 1979, duration: '3:29', genre: 'Rock', golden: true },
  { title: 'Walking on Sunshine', artist: 'Katrina and the Waves', year: 1985, duration: '3:58', genre: 'Pop', video: true },
  { title: 'Mr. Blue Sky', artist: 'Electric Light Orchestra', year: 1977, duration: '5:05', genre: 'Rock' },
  { title: 'Riptide', artist: 'Vance Joy', year: 2013, duration: '3:24', genre: 'Folk' },
  { title: "Don't Go Breaking My Heart", artist: 'Elton John & Kiki Dee', year: 1976, duration: '2:37', genre: 'Pop', duet: true },
  { title: 'Friends in Low Places', artist: 'Garth Brooks', year: 1990, duration: '4:17', genre: 'Country' },
  { title: 'Africa', artist: 'Toto', year: 1982, duration: '4:55', genre: 'Rock', video: true },
  { title: 'Lovely Day', artist: 'Bill Withers', year: 1977, duration: '3:57', genre: 'Soul' },
  { title: 'Bad Moon Rising', artist: 'Creedence Clearwater Revival', year: 1969, duration: '2:20', genre: 'Rock' },
  { title: 'Flowers', artist: 'Miley Cyrus', year: 2023, duration: '3:20', genre: 'Pop', video: true },
  { title: 'I Will Survive', artist: 'Gloria Gaynor', year: 1978, duration: '3:18', genre: 'Disco' },
  { title: 'Endless Love', artist: 'Diana Ross & Lionel Richie', year: 1981, duration: '4:24', genre: 'Soul', duet: true },
  { title: 'Happy', artist: 'Pharrell Williams', year: 2013, duration: '3:53', genre: 'Pop' },
  { title: 'Careless Whisper', artist: 'Wham!', year: 1984, duration: '5:27', genre: 'Synth Pop', golden: true },
  { title: 'Take Me Home, Country Roads', artist: 'John Denver', year: 1971, duration: '3:10', genre: 'Country', video: true },
  { title: 'Everybody Wants to Rule the World', artist: 'Tears for Fears', year: 1985, duration: '4:11', genre: 'Pop' },
];
