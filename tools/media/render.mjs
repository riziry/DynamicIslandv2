// Turns a take (record.mjs) into the README media:
//   node tools/media/render.mjs <work folder> [promo] [readme] [stills] [--publish]
//
//   promo    <work>\out\flux-island-promo.mp4   1080p60 H.264, the full tour with captions (~47 s)
//   readme   <work>\out\demo.webp               the README loop, animated WebP (~27 s)
//   stills   <work>\out\banner.webp, social-preview.jpg, screenshots\*.png
//   --publish  copies them into docs\media and docs\screenshots
// With no names, all three. The drawing and the encoding happen in headless Edge (edge.mjs).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runPage } from './edge.mjs';
import { mp4, webp } from './mux.mjs';
import { JOBS } from './jobs.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const args = process.argv.slice(2);
const work = args.find(a => !a.startsWith('--') && !(a in JOBS));
if (!work) { console.error('usage: node tools/media/render.mjs <work folder> [promo] [readme] [stills] [--publish]'); process.exit(2); }
const WORK = path.resolve(work);
const wanted = Object.keys(JOBS).filter(k => args.includes(k));
const names = wanted.length ? wanted : Object.keys(JOBS);
if (!fs.existsSync(path.join(WORK, 'take', 'frames.txt'))) { console.error(`${WORK}\\take has no recording: run record.mjs first.`); process.exit(2); }

fs.mkdirSync(path.join(WORK, 'jobs'), { recursive: true });
for (const name of names) {
  const job = JOBS[name];
  fs.writeFileSync(path.join(WORK, 'jobs', `${name}.json`), JSON.stringify(job));
  console.log(`${name}:`);
  const t = Date.now();
  await runPage(WORK, `${name === 'stills' ? 'stills' : 'compose'}.html?job=jobs/${name}.json`);
  if (job.format === 'mp4') mp4(path.join(WORK, job.out));
  if (job.format === 'webp') webp(path.join(WORK, job.out));
  console.log(`  ${((Date.now() - t) / 1000).toFixed(0)} s`);
}

if (args.includes('--publish')) {
  const out = path.join(WORK, 'out');
  const copy = (from, to) => { fs.mkdirSync(path.dirname(to), { recursive: true }); fs.copyFileSync(from, to); console.log(`  ${path.relative(REPO, to)}`); };
  console.log('publish:');
  for (const f of ['flux-island-promo.mp4', 'demo.webp', 'banner.webp', 'social-preview.jpg']) {
    if (fs.existsSync(path.join(out, f))) copy(path.join(out, f), path.join(REPO, 'docs', 'media', f));
  }
  const shots = path.join(out, 'screenshots');
  if (fs.existsSync(shots)) for (const f of fs.readdirSync(shots)) copy(path.join(shots, f), path.join(REPO, 'docs', 'screenshots', f));
}
