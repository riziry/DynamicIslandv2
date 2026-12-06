// Runs one of this folder's pages in headless Microsoft Edge (or Chrome), with a small local server
// for its files and its results. Nothing is installed or downloaded: the browser that ships with
// Windows does the drawing (canvas) and the video encoding (WebCodecs).
//
// The page sees:
//   GET  /t/<file>     this folder (the pages)
//   GET  /fonts/<file> the repository's fonts/
//   GET  /f/<path>     the work folder (the recorded take, snaps, job files)
//   POST /out/<path>   writes the body to <work>/<path>
//   POST /log          prints the body
//   POST /done         ends the run ("ok" = success)
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '..', '..');
const TYPES = { '.html': 'text/html', '.mjs': 'text/javascript', '.js': 'text/javascript', '.json': 'application/json',
  '.png': 'image/png', '.webp': 'image/webp', '.jpg': 'image/jpeg', '.txt': 'text/plain', '.ttf': 'font/ttf' };

export function findBrowser() {
  const pf = [process.env['ProgramFiles(x86)'], process.env.ProgramFiles, process.env.LOCALAPPDATA].filter(Boolean);
  const candidates = [process.env.FLUX_BROWSER,
    ...pf.map(p => path.join(p, 'Microsoft', 'Edge', 'Application', 'msedge.exe')),
    ...pf.map(p => path.join(p, 'Google', 'Chrome', 'Application', 'chrome.exe'))].filter(Boolean);
  const hit = candidates.find(p => fs.existsSync(p));
  if (!hit) throw new Error('No Edge or Chrome found (set FLUX_BROWSER to a Chromium browser).');
  return hit;
}

/** Serves the page and resolves when it posts /done (rejects on "fail" or after `timeoutS`). */
export function runPage(work, page, timeoutS = 1200) {
  const WORK = path.resolve(work);
  const inside = (root, p) => { const full = path.resolve(root, p); return full.startsWith(root + path.sep) || full === root ? full : null; };
  return new Promise((resolve, reject) => {
    let browser;
    const end = (err) => { try { browser && browser.kill(); } catch { /* gone */ } server.close(); clearTimeout(timer); err ? reject(err) : resolve(); };
    const server = http.createServer((req, res) => {
      const url = decodeURIComponent(req.url.split('?')[0]);
      if (req.method === 'GET') {
        const [root, rest] = url.startsWith('/t/') ? [HERE, url.slice(3)] : url.startsWith('/fonts/') ? [path.join(REPO, 'fonts'), url.slice(7)] : url.startsWith('/f/') ? [WORK, url.slice(3)] : [null, null];
        const file = root && inside(root, rest);
        if (!file) { res.writeHead(404).end(); return; }
        fs.readFile(file, (err, buf) => {
          if (err) { res.writeHead(404).end(); return; }
          res.writeHead(200, { 'content-type': TYPES[path.extname(file).toLowerCase()] || 'application/octet-stream', 'cache-control': 'no-store' });
          res.end(buf);
        });
        return;
      }
      const chunks = [];
      req.on('data', c => chunks.push(c));
      req.on('end', () => {
        const body = Buffer.concat(chunks);
        if (url.startsWith('/out/')) {
          const file = inside(WORK, url.slice(5));
          if (!file) { res.writeHead(403).end(); return; }
          fs.mkdirSync(path.dirname(file), { recursive: true });
          fs.writeFileSync(file, body);
          console.log(`  wrote ${path.relative(WORK, file)} (${Math.round(body.length / 1024)} KB)`);
        } else if (url === '/log') {
          console.log('  ' + body.toString());
        } else if (url === '/done') {
          res.end('bye');
          end(body.toString() === 'ok' ? null : new Error(`${page} failed (see the log above)`));
          return;
        }
        res.end('ok');
      });
    });
    const timer = setTimeout(() => end(new Error(`${page}: no result after ${timeoutS} s`)), timeoutS * 1000);
    server.listen(0, '127.0.0.1', () => {
      const port = server.address().port;
      browser = spawn(findBrowser(), ['--headless=new', `--user-data-dir=${path.join(WORK, '.browser-profile')}`, '--no-first-run',
        '--disable-extensions', '--disable-background-timer-throttling', '--disable-renderer-backgrounding',
        `http://127.0.0.1:${port}/t/${page}`], { stdio: 'ignore' });
      browser.on('error', end);
    });
  });
}
