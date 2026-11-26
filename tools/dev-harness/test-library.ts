import * as fs from 'node:fs';
import * as path from 'node:path';
import { encodePng } from './png.ts';

/** Writes only when the content differs, so parallel test runs never see a file being rewritten. */
function writeIfChanged(file: string, content: string | Buffer): void {
  const next = typeof content === 'string' ? Buffer.from(content, 'utf8') : content;
  try {
    if (fs.readFileSync(file).equals(next)) return;
  } catch {
    // missing: write it
  }
  fs.writeFileSync(file, next);
}

type CoverStyle = 'vivid' | 'dark' | 'mono';

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  const f = (n: number) => {
    const k = (n + h / 30) % 12;
    const a = s * Math.min(l, 1 - l);
    return Math.round(255 * (l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1))));
  };
  return [f(0), f(8), f(4)];
}

/**
 * Generates a small album-style cover, so a screen that depends on real cover pixels can be judged.
 * Vivid and dark covers have a clear color; mono ones are pure gray, the case that must stay neutral.
 */
export function makeCover(style: CoverStyle, hue: number): Buffer {
  const size = 128;
  const background =
    style === 'vivid'
      ? hslToRgb(hue, 0.75, 0.42)
      : style === 'dark'
        ? hslToRgb(hue, 0.55, 0.13)
        : ([34, 34, 34] as const);
  const disc =
    style === 'vivid'
      ? hslToRgb((hue + 170) % 360, 0.9, 0.62)
      : style === 'dark'
        ? hslToRgb(hue, 0.8, 0.55)
        : ([226, 226, 226] as const);
  const rgb = Buffer.alloc(size * size * 3);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const inDisc = (x - size * 0.62) ** 2 + (y - size * 0.42) ** 2 < (size * 0.27) ** 2;
      const shade = inDisc ? 1 : 1 - (y / size) * 0.25;
      const color = inDisc ? disc : background;
      for (let c = 0; c < 3; c++) rgb[(y * size + x) * 3 + c] = Math.round(color[c] * shade);
    }
  }
  return encodePng(size, size, rgb);
}

/** The build folders test songs may be written to: this checkout's target/, and the one under the working directory. */
function generatedLibraryRoots(): string[] {
  return [path.resolve(import.meta.dirname, '../../target'), path.resolve('target')];
}

/**
 * Whether a library folder belongs to the harness. Only folders inside target/ are; any other
 * folder is a real song library, which the harness scans as it is and never writes to.
 */
export function isGeneratedLibraryDir(dir: string): boolean {
  const resolved = path.resolve(dir);
  return generatedLibraryRoots().some((root) => {
    const rel = path.relative(root, resolved);
    return rel !== '' && !rel.startsWith('..') && !path.isAbsolute(rel);
  });
}

export function ensureTestLibrary(dir: string = path.resolve('target/test-songs'), size?: number): string {
  const targetDir = path.resolve(dir);
  if (!isGeneratedLibraryDir(targetDir)) {
    throw new Error(
      `Refusing to write test songs to ${targetDir}: it is outside target/, so it may be a real song library.`
    );
  }
  fs.mkdirSync(targetDir, { recursive: true });

  const fixtureAudio = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');
  const dummyWav = Buffer.from(
    '524946462400000057415645666d7420100000000100010044ac000088580100020010006461746100000000',
    'hex'
  );

  if (size !== undefined && size > 0) {
    // A fixed set of covers, shared across songs so a large library stays quick to write.
    const styles: CoverStyle[] = ['vivid', 'vivid', 'dark', 'mono'];
    const covers = Array.from({ length: 24 }, (_, c) => makeCover(styles[c % styles.length], (c * 47) % 360));
    for (let i = 0; i < size; i++) {
      const dirName = `Song_${i.toString().padStart(5, '0')}`;
      const songDir = path.join(targetDir, dirName);
      fs.mkdirSync(songDir, { recursive: true });
      const year = 1970 + (i % 55);
      const genre = ['Rock', 'Pop', 'Synthpop', 'Dance Pop', 'Classic Rock'][i % 5];
      const duration = i + 1;
      let title = `Synthetic Track ${i}`;
      let artist = `Artist ${i % 100}`;
      let audioFile = 'audio.wav';
      if (i === 1) {
        title = 'Dancing Queen';
        artist = 'ABBA';
      } else if (i === 2) {
        title = 'Take On Me Broken';
        artist = 'A-ha';
        audioFile = 'missing.wav';
      } else if (i === 3) {
        title = 'Trio Harmony';
        artist = 'The Three';
      }
      let content = `#VERSION:1.1.0\n#TITLE:${title}\n#ARTIST:${artist}\n#MP3:${audioFile}\n#COVER:cover.png\n#BPM:120.00\n#GAP:1000\n#GENRE:${genre}\n#YEAR:${year}\n#LANGUAGE:English\n`;
      if (i === 3) {
        content += `#P1:Alpha\n#P2:Beta\n#P3:Gamma\nP1\n: 0 4 60 Syn- \n: 4 4 62 the- \n- 8\nP2\n: 10 4 64 tic \n: 14 4 65 song \n- 18\nP3\n: 20 4 67 star \n: 24 4 69 bright \nE\n`;
      } else {
        content += `: 0 ${duration} 60 Syn- \n: 4 4 62 the- \n: 8 4 64 tic \n- 14\n: 16 4 65 song \n* 20 4 67 star \nE\n`;
      }
      writeIfChanged(path.join(songDir, `${dirName}.txt`), content);
      // Every 17th song has no cover at all.
      if (i % 17 === 16) fs.rmSync(path.join(songDir, 'cover.png'), { force: true });
      else writeIfChanged(path.join(songDir, 'cover.png'), covers[i % covers.length]);
      if (audioFile === 'audio.wav') {
        writeIfChanged(path.join(songDir, 'audio.wav'), dummyWav);
      } else {
        fs.rmSync(path.join(songDir, 'audio.wav'), { force: true });
      }
    }
    return targetDir;
  }

  const songs = [
    {
      dirName: 'Encore Stars - Bohemian Star',
      txtFileName: 'Encore Stars - Bohemian Star.txt',
      content: `#TITLE:Bohemian Star
#ARTIST:Encore Stars
#MP3:audio.wav
#COVER:cover.png
#BPM:72.00
#GAP:1500
#GENRE:Classic Rock
#YEAR:2026
#LANGUAGE:English
: 0 4 60 Is 
: 4 4 62 this 
: 8 8 64 the 
: 16 8 65 real 
: 24 12 64 life?
- 40
: 42 4 60 Is 
: 46 4 62 this 
: 50 8 64 just 
: 58 12 65 fan-
* 70 8 67 ta-
: 78 8 65 sy?
E
`,
    },
    {
      dirName: 'Rick Runner - Never Gonna Glide',
      txtFileName: 'Rick Runner - Never Gonna Glide.txt',
      content: `#TITLE:Never Gonna Glide
#ARTIST:Rick Runner
#MP3:audio.wav
#COVER:cover.png
#BPM:113.30
#GAP:800
#GENRE:Dance Pop
#YEAR:2026
#LANGUAGE:English
: 0 2 61 We're 
: 2 2 63 no 
: 4 4 65 stran-
: 8 4 63 gers 
: 12 4 61 to 
: 16 8 63 love
- 28
: 30 2 61 You 
: 32 2 63 know 
: 34 4 65 the 
: 38 4 63 rules 
* 42 4 66 and 
: 46 4 65 so 
: 50 8 63 do 
: 58 8 61 I
E
`,
    },
    {
      dirName: "Elton & Kiki - Don't Go Breaking Beats",
      txtFileName: "Elton & Kiki - Don't Go Breaking Beats.txt",
      content: `#TITLE:Don't Go Breaking Beats
#ARTIST:Elton & Kiki
#DUETARTISTP1:Elton
#DUETARTISTP2:Kiki
#MP3:audio.wav
#COVER:cover.png
#BPM:131.00
#GAP:500
#GENRE:Pop Duet
#YEAR:2026
#LANGUAGE:English
P1
: 0 4 62 Don't 
: 4 4 64 go 
: 8 4 67 break-
: 12 4 64 ing 
: 16 6 62 my 
: 22 8 60 heart
- 32
P2
: 34 4 67 I 
: 38 4 69 could-
: 42 4 72 n't 
: 46 4 69 if 
: 50 6 67 I 
: 56 8 64 tried
E
`,
    },
    {
      dirName: 'Synth Wave - Take On Sound',
      txtFileName: 'Synth Wave - Take On Sound.txt',
      content: `#TITLE:Take On Sound
#ARTIST:Synth Wave
#MP3:audio.wav
#VOCALS:vocals.wav
#COVER:cover.png
#BPM:168.00
#GAP:1000
#GENRE:Synthpop
#YEAR:2026
#LANGUAGE:English
: 0 4 60 Talk-
: 4 4 62 ing 
: 8 8 64 a-
: 16 8 65 way
- 30
: 32 4 64 I 
: 36 4 62 don't 
: 40 8 60 know 
: 48 8 62 what 
: 56 12 64 to 
: 68 8 65 say
E
`,
    },
    {
      dirName: 'ABBA - Dancing Queen',
      txtFileName: 'ABBA - Dancing Queen.txt',
      content: `#TITLE:Dancing Queen
#ARTIST:ABBA
#MP3:audio.wav
#COVER:cover.png
#BPM:100.00
#GAP:1000
#GENRE:Pop
#YEAR:1976
#LANGUAGE:English
: 0 4 60 You 
: 4 4 62 can 
: 8 8 64 dance
E
`,
    },
    {
      dirName: 'A-ha - Take On Me Broken',
      txtFileName: 'A-ha - Take On Me Broken.txt',
      content: `#TITLE:Take On Me Broken
#ARTIST:A-ha
#MP3:missing.wav
#COVER:cover.png
#BPM:120.00
#GAP:1000
#GENRE:Pop
#YEAR:1985
#LANGUAGE:English
: 0 4 60 Take 
: 4 4 62 on 
: 8 8 64 me
E
`,
    },
    {
      dirName: 'Trio Stars - Three Part Harmony',
      txtFileName: 'Trio Stars - Three Part Harmony.txt',
      content: `#TITLE:Three Part Harmony
#ARTIST:Trio Stars
#P1:Alpha
#P2:Beta
#P3:Gamma
#MP3:audio.wav
#COVER:cover.png
#BPM:120.00
#GAP:500
#GENRE:Pop Trio
#YEAR:2026
#LANGUAGE:English
P1
: 0 4 60 Syn- 
: 4 4 62 the- 
- 8
P2
: 10 4 64 tic 
: 14 4 65 song 
- 18
P3
: 20 4 67 star 
: 24 4 69 bright 
E
`,
    },
  ];

  // One cover of each kind, and one song with none.
  const coverFor = new Map<string, Buffer>([
    ['Encore Stars - Bohemian Star', makeCover('vivid', 20)],
    ['Rick Runner - Never Gonna Glide', makeCover('dark', 225)],
    ["Elton & Kiki - Don't Go Breaking Beats", makeCover('mono', 0)],
  ]);

  for (const song of songs) {
    const songDir = path.join(targetDir, song.dirName);
    fs.mkdirSync(songDir, { recursive: true });
    writeIfChanged(path.join(songDir, song.txtFileName), song.content);
    const cover = coverFor.get(song.dirName);
    if (cover) writeIfChanged(path.join(songDir, 'cover.png'), cover);
    else fs.rmSync(path.join(songDir, 'cover.png'), { force: true });
    if (fs.existsSync(fixtureAudio)) {
      const audioDest = path.join(songDir, 'audio.wav');
      if (!fs.existsSync(audioDest)) {
        fs.copyFileSync(fixtureAudio, audioDest);
      }
      if (song.content.includes('#VOCALS:vocals.wav')) {
        const vocalsDest = path.join(songDir, 'vocals.wav');
        if (!fs.existsSync(vocalsDest)) {
          fs.copyFileSync(fixtureAudio, vocalsDest);
        }
      }
    }
  }

  return targetDir;
}

if (process.argv[1] && process.argv[1].endsWith('test-library.ts')) {
  const target = process.argv[2] || 'target/test-songs';
  const size = process.argv[3] ? parseInt(process.argv[3], 10) : undefined;
  const created = ensureTestLibrary(target, size);
  console.log(`Generated synthetic test library at ${created} (size: ${size ?? 'default 4'})`);
}
