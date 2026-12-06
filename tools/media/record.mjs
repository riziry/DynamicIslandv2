// Records the take the README media are made from:
//   node tools/media/record.mjs <work folder>
//
// Starts a demo instance of the release build (target\release\DynamicIsland.exe) with a throwaway
// data folder, a made-up user and to-dos, the demo song, and DI_DEBUG=1 (which allows --ipc record
// and snap), at 2x scale. It plays the storyboard in jobs.mjs while the island records itself
// (--ipc record: the island window only, rendered offscreen, so nothing else on the screen gets in),
// then snaps the AI page, and Settings at 1.5x. Your own island has to be closed first: only one
// runs at a time.
//
// Nothing from this PC shows up: the demo profile turns off app notifications, clipboard, privacy,
// network and Bluetooth notes, the file index, weather and update checks, and DI_DEMO_MEDIA replaces
// the media sessions (and the audio visualizer) with the demo song.
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { STORYBOARD, TAKE_SECONDS } from './jobs.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const EXE = process.env.DI_EXE || path.join(REPO, 'target', 'release', 'DynamicIsland.exe');
const work = path.resolve(process.argv[2] || '');
if (!process.argv[2]) { console.error('usage: node tools/media/record.mjs <work folder>'); process.exit(2); }
if (!fs.existsSync(EXE)) { console.error(`${EXE} not found: build the release first (cargo build --release).`); process.exit(2); }
const running = spawnSync('tasklist', ['/FI', 'IMAGENAME eq DynamicIsland.exe', '/NH'], { encoding: 'utf8' }).stdout || '';
if (/DynamicIsland\.exe/i.test(running)) { console.error('The island is running. Quit it first (tray icon → Quit, or DynamicIsland.exe --ipc quit): the demo needs to be the only one.'); process.exit(2); }

const sleep = (s) => new Promise(r => setTimeout(r, s * 1000));
const ipc = (...args) => spawnSync(EXE, ['--ipc', ...args], { stdio: 'ignore' });
const pauseFlag = path.join(work, 'pause.flag');
const appdata = path.join(work, 'appdata');

// the demo profile
const data = path.join(appdata, 'DynamicIsland');
fs.rmSync(appdata, { recursive: true, force: true });
fs.mkdirSync(data, { recursive: true });
fs.writeFileSync(path.join(data, 'settings.json'), JSON.stringify({ SetupDone: true, UserName: 'Sam', AutoCheckUpdates: false }));
const ticks = (minutesAgo) => (Date.now() - minutesAgo * 60000) * 10000 + 621355968000000000; // .NET ticks
fs.writeFileSync(path.join(data, 'todos.json'), JSON.stringify([
  { Text: 'Finish the launch deck', Done: false, Created: ticks(300) },
  { Text: 'Reply to Maya about Friday', Done: false, Created: ticks(240) },
  { Text: 'Book the dentist', Done: false, Created: ticks(200) },
  { Text: 'Water the plants', Done: true, Created: ticks(500) },
  { Text: 'Back up photos', Done: true, Created: ticks(600) },
], null, 2));
fs.writeFileSync(path.join(data, 'dynamicisland.conf'), `# Demo profile for the README media: nothing from the real PC shows up.
general {
    name = Sam
    auto_check_updates = false
}
island {
    visibility = always
    open_on_hover = false
}
events {
    brightness = false
    low_battery = false
    network = false
    bluetooth = false
    display = false
    mic = false
    privacy = false
    privacy_dots = false
    clipboard = false
}
notifications:enabled = false
launcher:files = false
weather:city =
`);

function startDemo(scale) {
  const env = { ...process.env, APPDATA: appdata, DI_DEBUG: '1', DI_DEMO_MEDIA: '1', DI_DEMO_MEDIA_PAUSE: pauseFlag, QT_SCALE_FACTOR: String(scale) };
  spawn(EXE, ['--silent'], { cwd: path.dirname(EXE), env, detached: true, stdio: 'ignore' }).unref();
}

const take = path.join(work, 'take');
const snaps = path.join(work, 'snaps');
fs.rmSync(take, { recursive: true, force: true });
fs.rmSync(snaps, { recursive: true, force: true });

// 1. the take, at 2x (the song starts paused, so the island opens on its idle clock)
fs.writeFileSync(pauseFlag, '');
startDemo(2);
await sleep(8); // past the start-up greeting
console.log(`recording ${TAKE_SECONDS} s into ${take}`);
const t0 = Date.now();
spawn(EXE, ['--ipc', 'record', take, String(TAKE_SECONDS)], { stdio: 'ignore' });
const cues = [];
for (const [at, what] of STORYBOARD) {
  const wait = at - (Date.now() - t0) / 1000;
  if (wait > 0) await sleep(wait);
  if (what === 'play') fs.rmSync(pauseFlag, { force: true });
  else spawn(EXE, ['--ipc', ...what], { stdio: 'ignore' });
  const actual = (Date.now() - t0) / 1000;
  cues.push({ at, what, actual });
  console.log(`  ${actual.toFixed(2)} s  ${what === 'play' ? 'the song plays' : what.join(' ')}`);
}
while (!fs.existsSync(path.join(take, 'frames.txt'))) await sleep(0.5);
fs.writeFileSync(path.join(take, 'cues.json'), JSON.stringify(cues, null, 1));
const frames = fs.readFileSync(path.join(take, 'frames.txt'), 'utf8').trim().split('\n').length;
console.log(`  ${frames} frames (${(frames / TAKE_SECONDS).toFixed(0)} fps)`);

// 2. the AI page (not in the take)
ipc('expand', 'ai'); await sleep(2);
ipc('snap', snaps, 'ai'); await sleep(1.5);
ipc('quit'); await sleep(1.5);

// 3. Settings → Appearance, at 1.5x (at 2x the screen is too short for the window)
startDemo(1.5);
await sleep(7);
ipc('settings', 'appearance'); await sleep(2.5);
ipc('snap', snaps, 'settings'); await sleep(1.5);
ipc('quit'); await sleep(1);
console.log(`snaps: ${fs.readdirSync(snaps).join(', ')}`);
console.log('done. Start your own island again, then: node tools/media/render.mjs ' + process.argv[2]);
