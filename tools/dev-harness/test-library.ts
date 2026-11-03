import * as fs from 'node:fs';
import * as path from 'node:path';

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

export function ensureTestLibrary(dir: string = path.resolve('target/test-songs'), size?: number): string {
  const targetDir = path.resolve(dir);
  fs.mkdirSync(targetDir, { recursive: true });

  const fixtureAudio = path.resolve('crates/karaoke-audio/tests/fixtures/synthesized_test.wav');
  const dummyCover = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
    'base64'
  );
  const dummyWav = Buffer.from(
    '524946462400000057415645666d7420100000000100010044ac000088580100020010006461746100000000',
    'hex'
  );

  if (size !== undefined && size > 0) {
    for (let i = 0; i < size; i++) {
      const dirName = `Song_${i.toString().padStart(5, '0')}`;
      const songDir = path.join(targetDir, dirName);
      fs.mkdirSync(songDir, { recursive: true });
      const year = 1970 + (i % 55);
      const genre = ['Rock', 'Pop', 'Synthpop', 'Dance Pop', 'Classic Rock'][i % 5];
      const duration = (i % 1000) + 1;
      const content = `#VERSION:1.1.0\n#TITLE:Synthetic Track ${i}\n#ARTIST:Artist ${i % 100}\n#MP3:audio.wav\n#COVER:cover.png\n#BPM:120.00\n#GAP:1000\n#GENRE:${genre}\n#YEAR:${year}\n#LANGUAGE:English\n: 0 ${duration} 60 Syn- \n: 4 4 62 the- \n: 8 4 64 tic \n- 14\n: 16 4 65 song \n* 20 4 67 star \nE\n`;
      writeIfChanged(path.join(songDir, `${dirName}.txt`), content);
      writeIfChanged(path.join(songDir, 'cover.png'), dummyCover);
      writeIfChanged(path.join(songDir, 'audio.wav'), dummyWav);
    }
    return targetDir;
  }

  const songs = [
    {
      dirName: 'Aura Stars - Bohemian Star',
      txtFileName: 'Aura Stars - Bohemian Star.txt',
      content: `#TITLE:Bohemian Star
#ARTIST:Aura Stars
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
      dirName: 'Elton & Kiki - Don\'t Go Breaking Beats',
      txtFileName: 'Elton & Kiki - Don\'t Go Breaking Beats.txt',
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
  ];

  for (const song of songs) {
    const songDir = path.join(targetDir, song.dirName);
    fs.mkdirSync(songDir, { recursive: true });
    writeIfChanged(path.join(songDir, song.txtFileName), song.content);
    writeIfChanged(path.join(songDir, 'cover.png'), dummyCover);
    if (fs.existsSync(fixtureAudio)) {
      const audioDest = path.join(songDir, 'audio.wav');
      if (!fs.existsSync(audioDest)) {
        fs.copyFileSync(fixtureAudio, audioDest);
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
