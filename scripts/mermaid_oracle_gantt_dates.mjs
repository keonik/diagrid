// Dumps what the real libraries behind Mermaid's gantt chart (dayjs 1.11 with the customParseFormat,
// advancedFormat and isoWeek plugins, d3-time, d3-time-format and d3-scale, and V8's Date parser)
// make of random dates, formats and tick intervals, as the expected side of tests/gantt_dates.rs.
// Run it in UTC (diagrid draws in UTC):
//   TZ=UTC MERMAID_NODE_DIR=<dir with node_modules/{dayjs,d3}> node scripts/mermaid_oracle_gantt_dates.mjs [seed=1] [count=3000] [out=tests/corpus/gantt-dates.json]
// Each record: [op, ...args, expected] where op is one of
//   parse [input, format, now, ms|null]       dayjs(input, format, true) read as Mermaid reads a date
//   format [ms, format, string|null]          dayjs(ms).format(format); null where dayjs throws
//   d3 [spec, ms, string]                     d3-time-format
//   jsdate [text, ms|null]                    new Date(text)
//   auto [start, stop, [ms…]]                 scaleTime().domain([start, stop]).ticks()
//   every [unit, step, weekday, start, stop, [ms…]|null]   scaleTime().ticks(interval.every(step))
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

if (new Date(2024, 0, 1).getTimezoneOffset() !== 0) { console.error('run with TZ=UTC'); process.exit(2); }
const nodeDir = process.env.MERMAID_NODE_DIR;
const req = createRequire(path.join(nodeDir, 'package.json'));
const dayjs = req('dayjs');
dayjs.extend(req('dayjs/plugin/customParseFormat'));
dayjs.extend(req('dayjs/plugin/advancedFormat'));
dayjs.extend(req('dayjs/plugin/isoWeek'));
const d3 = req('d3');

const seed = Number(process.argv[2] || 1);
const count = Number(process.argv[3] || 3000);
const out = process.argv[4] || 'tests/corpus/gantt-dates.json';
let s = seed * 2654435761 >>> 0;
const rnd = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
const pick = (a) => a[Math.floor(rnd() * a.length)];
const int = (a, b) => a + Math.floor(rnd() * (b - a + 1));

// the clock dayjs reads for the fields a format leaves out
const NOW = Date.UTC(2024, 5, 15, 12, 34, 56, 789);
const RealDate = Date;
globalThis.Date = class extends RealDate {
  constructor(...a) { if (a.length === 0) super(NOW); else super(...a); }
  static now() { return NOW; }
};

const FORMATS = ['YYYY-MM-DD', 'YYYY-MM-DD HH:mm', 'YYYY-MM-DD HH:mm:ss', 'DD/MM/YYYY', 'MM/DD/YY', 'YYYY/M/D', 'HH:mm', 'h:mm A', 'hh:mm a', 'D MMM YYYY', 'MMMM Do, YYYY',
  'YYYYMMDD', '[Q]Q YYYY', 'x', 'X', 'YYYY-MM-DDTHH:mm:ssZ', 'YYYY-MM-DD HH:mm:ss.SSS', 'dddd', 'YY-M-D', 'Do MMMM', 'MMM', 'D', 'DD', 'YYYY-MM', 'H:m:s', 'L', 'YYYY-ww',
  'ZZ', 'YYYY-MM-DD HH:mm Z', 'MMM D, YYYY h:mm a', 'YYYY.MM.DD', 'DD-MM-YYYY HH:mm', 'dd/MM/yyyy', 'yyyy-mm-dd', 'MM', 'YYYY', 'YY', 'M/D', 'hA', 'ha', 'SSS', 'SS', 'S',
  'YYYY[W]WW', 'GGGG-WW', 'k:mm', 'Y', 'YYYY-MM-DD[T]HH:mm', 'YYYY-MM-DD HH:mm:ss.SSSZ', 'DD MMMM', 'MMMM YYYY', 'zzz', 'z', 'LT', 'HH[h]mm', '[x]YYYY', 'wo', 'YYYY-DDD', 'a', 'A', 'Q'];
const DJ = ['YYYY', 'YY', 'M', 'MM', 'MMM', 'MMMM', 'D', 'DD', 'd', 'dd', 'ddd', 'dddd', 'H', 'HH', 'h', 'hh', 'a', 'A', 'm', 'mm', 's', 'ss', 'SSS', 'Z', 'ZZ', 'Q', 'Do', 'X', 'x', 'W', 'WW', 'k', 'kk', 'GGGG', 'gggg', 'w', 'ww', 'wo', 'z', 'zzz', '[lit]', 'S', 'SS', 'T', '-', '/', ':', ' ', ',', '.', 'L', 'LL', 'YYY'];
const D3 = ['a', 'A', 'b', 'B', 'c', 'd', 'e', 'f', 'g', 'G', 'H', 'I', 'j', 'L', 'm', 'M', 'p', 'q', 'Q', 's', 'S', 'u', 'U', 'V', 'w', 'W', 'x', 'X', 'y', 'Y', 'Z', '%', 'k', 'l', 'h', 'n', 't', 'E', 'O', '-d', '_d', '0e', '-m', '_H', '-j', '0Y', '-Y', '_y'];
const randTime = () => {
  const r = rnd();
  const base = r < 0.6 ? Date.UTC(int(1990, 2040), int(0, 11), int(1, 31), int(0, 23), int(0, 59), int(0, 59), int(0, 999))
    : r < 0.8 ? Date.UTC(int(1, 3000), int(0, 11), int(1, 28)) : r < 0.9 ? int(-1e13, 1e13) : Date.UTC(int(1999, 2001), int(0, 1), int(1, 5), int(0, 23));
  return base;
};
const mutate = (str) => {
  let t = str;
  for (let k = int(0, 3); k > 0 && t.length; k--) {
    const i = int(0, t.length);
    const r = rnd();
    if (r < 0.3) t = t.slice(0, i) + t.slice(i + 1);
    else if (r < 0.6) t = t.slice(0, i) + pick('0123456789-/: .,T+ZAPMapm') + t.slice(i);
    else if (r < 0.8) t = t.slice(0, i) + pick('0123456789') + t.slice(i + 1);
    else t = t + pick([' ', '1', 'Z', ' 10:00', 'th']);
  }
  return t;
};

const recs = [];
const tryJ = (f) => { try { return f(); } catch { return null; } };
for (let n = 0; n < count; n++) {
  const op = pick(['parse', 'parse', 'parse', 'format', 'd3', 'jsdate', 'auto', 'every']);
  if (op === 'parse') {
    const fmt = rnd() < 0.8 ? pick(FORMATS) : Array.from({ length: int(1, 4) }, () => pick(DJ)).join(pick(['', '-', '/', ' ', ':']));
    const t = randTime();
    let input = tryJ(() => dayjs(t).format(fmt));
    if (input == null || rnd() < 0.15) input = pick(['2024-01-05', '10:30', '5', 'Jan', '2024', '01/02/2024', '12', '0', '31 Dec 2023', '2024-02-30', 'x1', '']);
    if (rnd() < 0.3) input = mutate(input);
    const r = tryJ(() => { const d = dayjs(input, fmt, true); return d.isValid() ? d.toDate().getTime() : null; });
    recs.push(['parse', input, fmt, NOW, r]);
  } else if (op === 'format') {
    const fmt = Array.from({ length: int(1, 5) }, () => pick(DJ)).join(pick(['', '-', '/', ' ', ':']));
    const t = randTime();
    recs.push(['format', t, fmt, tryJ(() => dayjs(t).format(fmt))]);
  } else if (op === 'd3') {
    const spec = Array.from({ length: int(1, 4) }, () => '%' + pick(D3)).join(pick(['', '-', '/', ' ', ':'])) + (rnd() < 0.1 ? '%' : '');
    const t = randTime();
    recs.push(['d3', spec, t, d3.timeFormat(spec)(new RealDate(t))]);
  } else if (op === 'jsdate') {
    const base = pick(['2024-01-05', '2024-1-5', '2024-01-05T10:00', '2024-01-05 10:00:00', '2024-01-05T10:00:00.123Z', '2024-01-05T10:00:00+02:00', 'Jan 5, 2024', '5 Jan 2024',
      'January 5, 2024 10:00', '1/5/2024', '2024/01/05', '10', '1000', 'Mon Jan 5 2024', '5 Jan 2024 10:00 PM', 'Jan 5 2024 10:00 GMT+0200', '2024-01-05T10:00 EST', '12/31/99', 'Dec 25',
      '2024-01-05T24:00', '2024.01.05', '10:30', '10:30:15.5 pm', 'Sat, 06 Jan 2024 10:00:00 GMT', '2024-01-05Z', '+002024-01-05', '2024', '2024-01', '1e3', 'abc', 'Jan', '(c) 2024-01-05']);
    const text = rnd() < 0.6 ? mutate(base) : base;
    const v = new RealDate(text).getTime();
    recs.push(['jsdate', text, Number.isNaN(v) ? null : v]);
  } else if (op === 'auto') {
    const start = randTime();
    const span = Math.floor(Math.exp(rnd() * Math.log(1e13)));
    const stop = rnd() < 0.05 ? start - span : start + span;
    if (!Number.isFinite(stop) || Math.abs(stop) > 8.64e15) continue;
    const t = d3.scaleTime().domain([new RealDate(start), new RealDate(stop)]).ticks();
    recs.push(['auto', start, stop, t.map((d) => +d)]);
  } else {
    const unit = pick(['millisecond', 'second', 'minute', 'hour', 'day', 'week', 'month']);
    const step = pick([1, 1, 2, 3, 4, 5, 6, 7, 10, 12, 15, 30, 45, 60, 100]);
    const weekday = pick(['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday']);
    const start = randTime();
    const unitMs = { millisecond: 1, second: 1e3, minute: 6e4, hour: 3.6e6, day: 8.64e7, week: 6.048e8, month: 2.6e9 }[unit];
    const stop = start + Math.floor(rnd() * 40 * step * unitMs);
    const interval = unit === 'week' ? d3['time' + weekday[0].toUpperCase() + weekday.slice(1)] : d3['time' + unit[0].toUpperCase() + unit.slice(1)];
    const t = d3.scaleTime().domain([new RealDate(start), new RealDate(stop)]).ticks(interval.every(step));
    recs.push(['every', unit, step, weekday, start, stop, t.length > 500 ? null : t.map((d) => +d)]);
  }
}
fs.writeFileSync(out, JSON.stringify(recs));
console.error(`${recs.length} records`);
