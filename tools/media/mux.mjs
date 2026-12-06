// Containers for what compose.html encodes, written by hand (no external tools):
//   mp4(base)   <base>.h264 + <base>.meta.json         -> <base>.mp4  (H.264, moov first so it streams)
//   webp(base)  <base>.webpframes + <base>.webpmeta.json -> <base>.webp (animated, loops forever)
import fs from 'node:fs';

const u8 = (n) => Buffer.from([n & 255]);
const u16 = (n) => { const b = Buffer.alloc(2); b.writeUInt16BE(n); return b; };
const u24 = (n) => Buffer.from([(n >> 16) & 255, (n >> 8) & 255, n & 255]);
const u32 = (n) => { const b = Buffer.alloc(4); b.writeUInt32BE(n >>> 0); return b; };
const i32 = (n) => { const b = Buffer.alloc(4); b.writeInt32BE(n); return b; };
const str = (s) => Buffer.from(s, 'latin1');
const box = (type, ...body) => { const payload = Buffer.concat(body.flat()); return Buffer.concat([u32(payload.length + 8), str(type), payload]); };
const full = (type, version, flags, ...body) => box(type, u8(version), u24(flags), ...body);
const matrix = Buffer.concat([u32(0x00010000), u32(0), u32(0), u32(0), u32(0x00010000), u32(0), u32(0), u32(0), u32(0x40000000)]);

export function mp4(base) {
  const meta = JSON.parse(fs.readFileSync(`${base}.meta.json`, 'utf8'));
  const data = fs.readFileSync(`${base}.h264`);
  const { width, height, fps, samples } = meta;
  const avcC = Buffer.from(meta.avcC, 'base64');
  // Encoders tend to declare a level from the resolution alone; 1080p60 needs 4.2. The level is only
  // a capability label, so raising it in avcC and its SPS (byte 3 of the SPS NAL) is safe.
  const mbps = Math.ceil(width / 16) * Math.ceil(height / 16) * fps, fs_ = Math.ceil(width / 16) * Math.ceil(height / 16);
  const levels = [[30, 40500, 1620], [31, 108000, 3600], [32, 216000, 5120], [40, 245760, 8192], [41, 245760, 8192], [42, 522240, 8704], [50, 589824, 22080], [51, 983040, 36864]];
  const need = levels.find(([, m, f]) => m >= mbps && f >= fs_)[0];
  if (avcC[3] < need) {
    console.log(`level ${avcC[3] / 10} -> ${need / 10}`);
    avcC[3] = need;
    if ((avcC[5] & 0x1f) >= 1 && (avcC[8] & 0x1f) === 7) avcC[11] = need;
    let pos = 0;   // in-band SPS too, if the encoder repeats it on keyframes
    for (const s of samples) {
      if (s.key) for (let p = pos; p + 4 < pos + s.size;) { const len = data.readUInt32BE(p); if ((data[p + 4] & 0x1f) === 7) data[p + 4 + 3] = need; p += 4 + len; }
      pos += s.size;
    }
  }
  const timescale = fps * 1000, delta = 1000;          // one frame = 1000 ticks
  const n = samples.length, duration = n * delta;
  const msDuration = Math.round(duration / timescale * 1000);
  // decode order is output order; composition offsets only if the encoder reordered frames
  const ptsTicks = samples.map(s => Math.round(s.ts * timescale / 1e6));
  const reordered = ptsTicks.some((p, i) => p !== i * delta);
  if (reordered) console.log('note: reordered frames, writing ctts');

  const avc1 = box('avc1', Buffer.alloc(6), u16(1), u16(0), u16(0), Buffer.alloc(12), u16(width), u16(height),
    u32(0x00480000), u32(0x00480000), u32(0), u16(1), Buffer.alloc(32), u16(0x0018), u16(0xffff),
    box('avcC', avcC),
    box('pasp', u32(1), u32(1)));
  const stsd = full('stsd', 0, 0, u32(1), avc1);
  const stts = full('stts', 0, 0, u32(1), u32(n), u32(delta));
  const keys = samples.map((s, i) => s.key ? i + 1 : 0).filter(Boolean);
  const stss = full('stss', 0, 0, u32(keys.length), ...keys.map(u32));
  const ctts = reordered ? full('ctts', 1, 0, u32(n), ...ptsTicks.flatMap((p, i) => [u32(1), i32(p - i * delta)])) : null;
  const stsc = full('stsc', 0, 0, u32(1), u32(1), u32(n), u32(1));
  const stsz = full('stsz', 0, 0, u32(0), u32(n), ...samples.map(s => u32(s.size)));
  const build = (offset) => {
    const stco = full('stco', 0, 0, u32(1), u32(offset));
    const stbl = box('stbl', stsd, stts, stss, ...(ctts ? [ctts] : []), stsc, stsz, stco);
    const minf = box('minf', full('vmhd', 0, 1, u16(0), u16(0), u16(0), u16(0)),
      box('dinf', full('dref', 0, 0, u32(1), full('url ', 0, 1))), stbl);
    const mdia = box('mdia', full('mdhd', 0, 0, u32(0), u32(0), u32(timescale), u32(duration), u16(0x55c4), u16(0)),
      full('hdlr', 0, 0, u32(0), str('vide'), Buffer.alloc(12), str('VideoHandler\0')), minf);
    const tkhd = full('tkhd', 0, 3, u32(0), u32(0), u32(1), u32(0), u32(msDuration), Buffer.alloc(8), u16(0), u16(0), u16(0), u16(0),
      matrix, u32(width << 16), u32(height << 16));
    const mvhd = full('mvhd', 0, 0, u32(0), u32(0), u32(1000), u32(msDuration), u32(0x00010000), u16(0x0100), Buffer.alloc(10), matrix, Buffer.alloc(24), u32(2));
    return box('moov', mvhd, box('trak', tkhd, mdia));
  };
  const ftyp = box('ftyp', str('isom'), u32(0x200), str('isom'), str('iso2'), str('avc1'), str('mp41'));
  const moovProbe = build(0);
  const offset = ftyp.length + moovProbe.length + 8;   // mdat header
  const moov = build(offset);
  const mdat = Buffer.concat([u32(data.length + 8), str('mdat'), data]);
  fs.writeFileSync(`${base}.mp4`, Buffer.concat([ftyp, moov, mdat]));
  console.log(`${base}.mp4: ${n} frames, ${(duration / timescale).toFixed(2)} s, ${(fs.statSync(`${base}.mp4`).size / 1048576).toFixed(1)} MB, ${keys.length} keyframes`);
}

export function webp(base) {
  const meta = JSON.parse(fs.readFileSync(`${base}.webpmeta.json`, 'utf8'));
  const blob = fs.readFileSync(`${base}.webpframes`);
  const le24 = (n) => Buffer.from([n & 255, (n >> 8) & 255, (n >> 16) & 255]);
  const le16 = (n) => Buffer.from([n & 255, (n >> 8) & 255]);
  const le32 = (n) => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b; };
  const chunk = (id, payload) => Buffer.concat([str(id), le32(payload.length), payload, payload.length & 1 ? Buffer.alloc(1) : Buffer.alloc(0)]);
  let pos = 0; const anmf = [];
  for (const f of meta.frames) {
    const still = blob.subarray(pos, pos + f.size); pos += f.size;
    if (still.toString('latin1', 0, 4) !== 'RIFF' || still.toString('latin1', 8, 12) !== 'WEBP') throw new Error('not a webp still');
    // keep the image chunks (VP8 / VP8L, and ALPH if present); drop VP8X etc.
    let p = 12; const keep = [];
    while (p + 8 <= still.length) {
      const id = still.toString('latin1', p, p + 4), len = still.readUInt32LE(p + 4), end = p + 8 + len + (len & 1);
      if (id === 'VP8 ' || id === 'VP8L' || id === 'ALPH') keep.push(still.subarray(p, end));
      p = end;
    }
    // ANMF: x/2, y/2, w-1, h-1, duration, flags (bit 1: don't blend; bit 0: dispose none)
    anmf.push(chunk('ANMF', Buffer.concat([le24(f.x / 2), le24(f.y / 2), le24(f.w - 1), le24(f.h - 1), le24(f.dur), u8(0b10), ...keep])));
  }
  const vp8x = chunk('VP8X', Buffer.concat([u8(0b00000010), Buffer.alloc(3), le24(meta.width - 1), le24(meta.height - 1)]));
  const anim = chunk('ANIM', Buffer.concat([le32(0xff000000), le16(0)]));
  const body = Buffer.concat([str('WEBP'), vp8x, anim, ...anmf]);
  fs.writeFileSync(`${base}.webp`, Buffer.concat([str('RIFF'), le32(body.length), body]));
  const ms = meta.frames.reduce((a, f) => a + f.dur, 0);
  console.log(`${base}.webp: ${meta.frames.length} frames, ${(ms / 1000).toFixed(2)} s, ${(fs.statSync(`${base}.webp`).size / 1048576).toFixed(2)} MB`);
}

