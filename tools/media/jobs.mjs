// What the README media show, in one place: the storyboard record.mjs plays while the island
// records itself, and the jobs render.mjs runs on that take. Times are seconds into the take.

/** The storyboard: [seconds into the take, what, the --ipc command (or "play": the demo song starts)] */
export const TAKE_SECONDS = 54;
export const STORYBOARD = [
  [2.6, 'play'],
  [6.6, ['timer', '600']],
  [10.2, ['simulate', 'notify']],
  [15.6, ['simulate', 'volume']],
  [18.2, ['expand', 'home']],
  [21.2, ['page', 'media']],
  [23.6, ['page', 'timer']],
  [25.6, ['page', 'todo']],
  [27.6, ['page', 'system']],
  [29.4, ['game', 'sudoku']],
  [31.4, ['page', 'home']],
  [37.0, ['collapse']],
  [38.4, ['launcher', '12*7']],
  [41.4, ['collapse']],
  [42.4, ['set', 'appearance:style', 'notch']],
  [45.8, ['simulate', 'charging']],
  [49.0, ['set', 'appearance:style', 'pill']],
];

const ZOOM = [[0, 1.3], [17.7, 1.06], [36.95, 1.3], [38.1, 1.06], [41.45, 1.3]];
const CAPTIONS = [
  { from: 3.0, to: 6.45, title: 'Live activities', sub: "The song that's playing, with bars that move to the beat" },
  { from: 6.95, to: 10.05, title: 'Liquid bubbles', sub: 'A running timer splits off into a bubble of its own' },
  { from: 10.5, to: 15.3, title: 'Notifications', sub: 'Messages from any app, grouped and one click away' },
  { from: 15.85, to: 18.05, title: 'Volume & brightness', sub: 'Drag the bar right on the island' },
  { from: 18.5, to: 21.05, title: 'Home', sub: 'Your day at a glance, with the shortcuts you choose' },
  { from: 21.45, to: 23.45, title: 'Media', sub: 'Artwork, controls, a live visualizer and synced lyrics' },
  { from: 23.85, to: 25.45, title: 'Timer & Focus', sub: 'Countdowns and focus sessions with a ring' },
  { from: 25.85, to: 27.45, title: 'To-do', sub: 'Quick tasks, or pop the list out into its own window' },
  { from: 27.85, to: 29.25, title: 'System', sub: 'CPU, memory and disk at a glance' },
  { from: 29.65, to: 31.3, title: 'Games', sub: 'Sudoku, Blocks, Mines and Merge for a quick break' },
  { from: 38.6, to: 41.3, title: 'Launcher', sub: 'Alt+Space for apps, files, math and timers' },
  { from: 42.6, to: 45.6, title: 'Pill or notch', sub: 'Switch styles and watch it morph to the screen edge' },
  { from: 46.0, to: 49.0, title: 'Reacts to your PC', sub: 'Charging, battery, Wi-Fi, Bluetooth, displays and more' },
];
const TAGLINE = 'A living island for the top of your Windows screen';

export const JOBS = {
  // the promo: 1080p60 MP4, the whole tour (31–36.9 s, the Home page between games and closing, is cut)
  promo: {
    take: 'take', width: 1920, fps: 60, mockup: true, islandScale: 1, captionY: 905,
    segments: [[0, 31.0], [36.9, 53.6]], xfade: 0.35, zoom: ZOOM, zoomDur: 0.9, captions: CAPTIONS,
    cards: [
      { from: 0.15, to: 2.75, y: 600, lines: [TAGLINE] },
      { from: 43.15, to: 99, y: 560, lines: [TAGLINE, 'Free and open source  ·  Windows 10 & 11', 'mono:github.com/riziry/DynamicIslandv2'] },
    ],
    format: 'mp4', out: 'out/flux-island-promo', bitrate: 6e6,
  },
  // the README loop: animated WebP, the highlights, cropped close so the text reads at README width
  readme: {
    take: 'take', width: 840, fps: 30, mockup: true, islandScale: 1, captionY: 905, crop: { x: 360, y: 24, w: 1200, h: 980 },
    segments: [[2.4, 15.4], [18.0, 29.25], [42.2, 45.9]], xfade: 0.3, zoom: ZOOM, zoomDur: 0.9,
    captions: CAPTIONS.filter(c => !['Volume & brightness', 'Games', 'Launcher', 'Reacts to your PC'].includes(c.title)),
    cards: [], fadeIn: 0.3, fadeOut: 0.3, format: 'webp', out: 'out/demo', quality: 0.85,
  },
  // the banner, the GitHub social card, and the screenshots (2x crops of steady moments in the take)
  stills: {
    take: 'take',
    banners: [
      { out: 'out/banner.webp', width: 1760, height: 700, radius: 28, k: 1, t: 10.0, islandScale: 1.25, islandTop: 0, quality: 0.9,
        titleY: 410, titleSize: 124, tagline: TAGLINE, taglineGap: 76, taglineSize: 40, chipsY: 548, chipSize: 23,
        chips: ['Live activities', 'Notifications', 'Music & lyrics', 'AI chat', 'Launcher', 'Timers & to-dos', 'Themes'] },
      { out: 'out/social-preview.jpg', width: 1280, height: 640, radius: 0, k: 0.8, t: 10.0, islandScale: 0.95, islandTop: 6, quality: 0.9,
        titleY: 352, titleSize: 100, tagline: TAGLINE, taglineGap: 64, taglineSize: 32, chipsY: 466, chipSize: 19,
        chips: ['Live activities', 'Notifications', 'Music & lyrics', 'AI chat', 'Launcher', 'Themes'] },
    ],
    crops: [
      [2.0, 'pill-idle'], [6.4, 'pill-music'], [10.0, 'pill-music-timer'], [13.5, 'event-notify'], [17.0, 'event-volume'],
      [21.0, 'home'], [23.4, 'media'], [25.4, 'timer'], [27.4, 'todo'], [29.2, 'system'], [31.0, 'sudoku'],
      [41.0, 'launcher'], [45.5, 'pill-notch'], [47.6, 'event-charging'],
    ].map(([t, name]) => ({ t, out: `out/screenshots/${name}.png` })).concat([
      { file: 'snaps/ai-island.png', out: 'out/screenshots/ai.png' },
      { file: 'snaps/settings-settings.png', out: 'out/screenshots/settings.png', pad: 18 },
    ]),
  },
};
