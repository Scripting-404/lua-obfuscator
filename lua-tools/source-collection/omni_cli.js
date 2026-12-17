#!/usr/bin/env node
// OMNI_CLI_REV 4
/**
* OmniDBF CLI bridge for Dex bot.py
* Usage:
* node omni_cli.js detect <input.lua>
* node omni_cli.js <engine> <input.lua> <output.lua>
*
* Engines: prometheus|prom, moonsec|ms3, ironbrew2|ib2, hercules|hcs,
* clyde, goofyscator|goofy, psu, moonveil|mv, luaobfuscator|lo,
* 77fuscator|77, ironveil|iv, luraphv146|lph146|lph14.6,
* luraphv147|lph147|lph14.7, luraphv148|lph148|lph14.8,
* luraphv149|lph149|lph14.9, luraphv15|lph15|lph,
* envlogger|dump|l
*/
'use strict';

const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, 'omnidbf');
const DEOB = path.join(ROOT, 'deobfuscators');

function die(msg, code = 1) {
process.stderr.write(String(msg) + '\n');
process.exit(code);
}

function readInput(p) {
try {
return fs.readFileSync(p, 'utf8');
} catch (e) {
die('read failed: ' + e.message);
}
}

function writeOutput(p, text) {
fs.mkdirSync(path.dirname(p), { recursive: true });
fs.writeFileSync(p, text, 'utf8');
}

function safeRequire(rel) {
const full = path.join(DEOB, rel);
try {
return require(full);
} catch (e) {
return null;
}
}

// ── detectors (best-effort, pure JS) ──────────────────────────────────────
function detectPrometheus(content) {
let score = 0;
const reasons = [];
const hit = (n, w) => { score += n; reasons.push(w); };
if (/wearedevs\.net\/obfuscator/i.test(content) || /v1\.0\.0.*wearedevs/i.test(content)) hit(10, 'wearedevs prometheus watermark');
if (/return\s*\(\s*function\s*\(\s*\.\.\.\s*\)/.test(content)) hit(5, 'return (function(...) entry');
if (/local\s+\w+\s*=\s*\{[^}]{0,400}?\\0[0-9]{2,3}/.test(content)) hit(3, 'escaped-byte table');
if (/ipairs\s*\(\s*\{\s*\{/.test(content)) hit(4, 'nested ipairs');
if (/getfenv\s+and\s+getfenv\(\)\s*or\s*_ENV/.test(content)) hit(3, 'getfenv/_ENV guard');
if (/newproxy/.test(content)) hit(2, 'newproxy');
return { type: 'prometheus', label: 'Prometheus', pass: score >= 8, score, reasons };
}

function detectLuaObfuscator(content) {
let score = 0;
const reasons = [];
const hit = (n, w) => { score += n; reasons.push(w); };
if (/LuaObfuscator\.com/.test(content)) hit(10, 'LuaObfuscator.com watermark');
if (/bit32[^\n]{0,200}bxor|bit\.bxor/.test(content)) hit(3, 'bxor');
if (/string\.char\([^^]{0,200}?\^[^)]{0,200}?\)/.test(content)) hit(3, 'string.char xor');
if (/\blocal\s+v\d+\s*=/.test(content)) hit(1, 'v-numbered locals');
return { type: 'luaobfuscator', label: 'LuaObfuscator', pass: score >= 5, score, reasons };
}

function tryDetect(modName, fnName, type, label, floor) {
return (content) => {
const mod = safeRequire(modName);
if (!mod || typeof mod[fnName] !== 'function') {
return { type, label, pass: false, score: 0, reasons: ['detector unavailable'] };
}
try {
const r = mod[fnName](content);
const score = (r && r.score) || 0;
const pass = !!(r && (r.pass || r['is' + label.replace(/\s/g, '')] || r.isIronBrew2 || r.isMoonsec || r.isHercules || r.isClyde || r.is77fuscator || r.isGoofyscator || r.isPsu || r.isMoonVeil || r.isIronveil || r.isLuraphV15 || score >= floor));
// normalize common flags
const flags = r || {};
const yes = !!(flags.is77fuscator || flags.isIronBrew2 || flags.isMoonsec || flags.isHercules || flags.isClyde || flags.isIronveil || flags.isGoofyscator || flags.isPsu || flags.isMoonVeil || flags.isLuraphV15 || flags.isLuraphV146 || flags.isLuraphV147 || flags.isLuraphV148 || flags.isLuraphV149 || flags.pass || (score >= floor));
return { type, label, pass: yes, score: score || (yes ? floor : 0), reasons: flags.reasons || flags.matches || [] };
} catch (e) {
return { type, label, pass: false, score: 0, reasons: [String(e.message || e)] };
}
};
}

const DETECTORS = [
tryDetect('77fuscator_deob.js', 'detect77fuscator', '77fuscator', '77fuscator', 8),
tryDetect('ironbrew2_deob.js', 'detectIronBrew2', 'ironbrew2', 'IronBrew2', 5),
(c) => detectPrometheus(c),
(c) => detectLuaObfuscator(c),
tryDetect('moonsec_deob.js', 'detectMoonsec', 'moonsec', 'MoonSec V3', 5),
tryDetect('hercules_deob.js', 'detectHercules', 'hercules', 'Hercules', 5),
tryDetect('clyde_static_deob.js', 'detectClyde', 'clyde', 'Clyde', 5),
tryDetect('ironveil_deob.js', 'detectIronveil', 'ironveil', 'Ironveil', 5),
tryDetect('goofyscator_deob.js', 'detectGoofyscator', 'goofyscator', 'Goofyscator', 5),
tryDetect('psu_deob.js', 'detectPsu', 'psu', 'PSU', 5),
tryDetect('moonveil_deob.js', 'detectMoonVeil', 'moonveil', 'MoonVeil', 5),
tryDetect('luraph_v15_deob.js', 'detectLuraphV15', 'luraphv15', 'Luraph v15', 5),
tryDetect('luraph_v14_deob.js', 'detectLuraphV146', 'luraphv146', 'Luraph v14.6', 5),
tryDetect('luraph_v14_deob.js', 'detectLuraphV147', 'luraphv147', 'Luraph v14.7', 5),
tryDetect('luraph_v14_deob.js', 'detectLuraphV148', 'luraphv148', 'Luraph v14.8', 5),
tryDetect('luraph_v14_deob.js', 'detectLuraphV149', 'luraphv149', 'Luraph v14.9', 5),
];

function runDetect(content) {
const ranked = [];
for (const det of DETECTORS) {
try {
const r = det(content);
if (r) ranked.push(r);
} catch (_) {}
}
ranked.sort((a, b) => (b.score || 0) - (a.score || 0));
const best = ranked[0] || { type: 'unknown', label: 'Unknown', pass: false, score: 0, reasons: [] };
const alts = ranked.slice(1, 4).filter(x => x.score > 0);
return {
best,
alternatives: alts,
all: ranked.filter(x => x.score > 0),
};
}

// ── engine runners ────────────────────────────────────────────────────────
const ENGINE_ALIASES = {
prom: 'prometheus', prometheus: 'prometheus',
ms3: 'moonsec', moonsec: 'moonsec', ms: 'moonsec',
ms2: 'moonsec', // omni moonsec handles v3 primarily; alias accepted
ib2: 'ironbrew2', ironbrew2: 'ironbrew2',
hcs: 'hercules', hercules: 'hercules',
clyde: 'clyde',
goofy: 'goofyscator', goofyscator: 'goofyscator', omnigoofy: 'goofyscator',
psu: 'psu',
mv: 'moonveil', moonveil: 'moonveil',
lo: 'luaobfuscator', luaobfuscator: 'luaobfuscator',
'77': '77fuscator', '77fuscator': '77fuscator', fuscator77: '77fuscator',
iv: 'ironveil', ironveil: 'ironveil',
wyn: 'ironveil', wynfuscate: 'ironveil', // closest available in package
lph: 'luraphv15', lph15: 'luraphv15', luraphv15: 'luraphv15',
'lph14.6': 'luraphv146', lph146: 'luraphv146', luraphv146: 'luraphv146',
'lph14.7': 'luraphv147', lph147: 'luraphv147', luraphv147: 'luraphv147',
'lph14.8': 'luraphv148', lph148: 'luraphv148', luraphv148: 'luraphv148',
'lph14.9': 'luraphv149', lph149: 'luraphv149', luraphv149: 'luraphv149',
dump: 'envlogger', envlogger: 'envlogger', l: 'envlogger',
};

async function runEngine(engine, content, filename) {
const type = ENGINE_ALIASES[String(engine || '').toLowerCase()] || String(engine || '').toLowerCase();

const call = async (modRel, fn, args) => {
const mod = safeRequire(modRel);
if (!mod || typeof mod[fn] !== 'function') {
return { success: false, error: `Omni engine module missing: ${modRel}:${fn}` };
}
try {
const res = await mod[fn](...args);
return res;
} catch (e) {
return { success: false, error: String(e && e.message || e) };
}
};

switch (type) {
case 'prometheus': {
// Prefer ProstoneDeobf pdeobf.js via child process
const pdeobf = path.join(DEOB, 'ProstoneDeobf', 'bin', 'pdeobf.js');
if (!fs.existsSync(pdeobf)) return { success: false, error: 'Omni Prometheus (pdeobf) not installed' };
const tmpIn = path.join(require('os').tmpdir(), 'omni_prom_in_' + process.pid + '.lua');
const tmpOut = path.join(require('os').tmpdir(), 'omni_prom_out_' + process.pid + '.lua');
fs.writeFileSync(tmpIn, content);
try {
const { runProcess } = require(path.join(DEOB, 'proc.js'));
await runProcess(process.execPath, [pdeobf, tmpIn, '-o', tmpOut], { timeout: 180000, maxBuffer: 50 * 1024 * 1024 });
if (!fs.existsSync(tmpOut)) return { success: false, error: 'Prometheus produced no output' };
const output = fs.readFileSync(tmpOut, 'utf8');
return { success: true, output };
} catch (e) {
return { success: false, error: String(e && (e.stderr || e.message) || e).slice(0, 1500) };
} finally {
try { fs.unlinkSync(tmpIn); } catch (_) {}
try { fs.unlinkSync(tmpOut); } catch (_) {}
}
}
case 'moonsec':
return call('moonsec_deob.js', 'deobfuscateMoonsec', [content]);
case 'ironbrew2':
return call('ironbrew2_deob.js', 'deobfuscateIronBrew2', [content]);
case 'hercules':
return call('hercules_deob.js', 'deobfuscateHercules', [content]);
case 'clyde':
return call('clyde_static_deob.js', 'deobfuscateClyde', [content]);
case 'goofyscator':
return call('goofyscator_deob.js', 'deobfuscateGoofyscator', [content]);
case 'psu':
return call('psu_deob.js', 'deobfuscatePsu', [content]);
case 'moonveil':
return call('moonveil_deob.js', 'deobfuscateMoonVeil', [content, filename || 'script.lua', {}]);
case 'luaobfuscator': {
const modPath = path.join(DEOB, 'LuaObf-Deobf', 'deobf.js');
if (!fs.existsSync(modPath)) return { success: false, error: 'Premium LuaObfuscator engine not installed (LuaObf-Deobf/deobf.js missing)' };
let lo;
try { lo = require(modPath); } catch (e) { return { success: false, error: 'LuaObfuscator engine failed to load: ' + String(e.message || e).slice(0, 300) }; }
if (typeof lo.deobf !== 'function') return { success: false, error: 'LuaObfuscator engine has no deobf() export' };
try {
const r = await lo.deobf(content, { log: false });
const out = r && (r.reconstructed || r.lua);
if (typeof out === 'string' && out.trim().length) return { success: true, output: out };
const fam = r && r.detection && r.detection.family;
return { success: false, error: 'LuaObfuscator produced no output' + (fam ? ' (detected: ' + fam + ')' : ' (not a Chaotic Good/Evil script?)') };
} catch (e) {
return { success: false, error: 'LuaObfuscator failed: ' + String(e && e.message || e).slice(0, 400) };
}
}
case '77fuscator':
return call('77fuscator_deob.js', 'deobfuscate77fuscator', [content]);
case 'ironveil':
return call('ironveil_deob.js', 'deobfuscateIronveil', [content]);
case 'luraphv15':
return call('luraph_v15_deob.js', 'deobfuscateLuraphV15', [content, filename || 'script.lua']);
case 'luraphv146':
case 'luraphv147':
case 'luraphv148':
case 'luraphv149':
return call('luraph_v14_deob.js', 'deobfuscateLuraphV14', [content, filename || 'script.lua']);
case 'envlogger': {
const elPath = path.join(ROOT, 'envlogger.js');
if (!fs.existsSync(elPath)) return { success: false, error: 'Omni env logger not installed: omnidbf/envlogger.js missing' };
let el = null, loadErr = null;
let elSrc = ''; try { elSrc = fs.readFileSync(elPath, 'utf8'); } catch (_) {}
const exportStyle = /module\.exports|\bexports\.\w+\s*=|\bexports\[/.test(elSrc);
if (exportStyle) { try { el = require(elPath); } catch (e) { loadErr = e; } }
const fnNames = ['runDump', 'run', 'runEnvLogger', 'runEnvlogger', 'envlog', 'envLogger', 'dump', 'log', 'execute', 'process'];
let fn = null;
if (typeof el === 'function') fn = el;
else if (el) {
for (const n of fnNames) if (typeof el[n] === 'function') { fn = el[n]; break; }
if (!fn && el.default && typeof el.default === 'function') fn = el.default;
}
if (fn) {
try {
let r = await fn(content, { filename: filename || 'script.lua', timeout: Number(process.env.OMNI_ENV_TIMEOUT) || 120, maxTimeout: 600 });
if (r && r.success === false) return { success: false, error: String(r.error || 'env logger failed') };
if (r && typeof r.dump === 'string' && r.dump.length) return { success: true, output: r.dump };
if (typeof r === 'string') return { success: true, output: r };
if (r && typeof r.output === 'string') return { success: true, output: r.output };
if (r && typeof r.result === 'string') return { success: true, output: r.result };
if (r && typeof r.log === 'string') return { success: true, output: r.log };
return r || { success: false, error: 'envlogger empty result' };
} catch (e) {
return { success: false, error: String(e && e.message || e) };
}
}
// last resort: run envlogger.js as a CLI (node envlogger.js <in> <out>)
const os = require('os');
const tmpIn = path.join(os.tmpdir(), 'omni_el_in_' + process.pid + '.lua');
const tmpOut = path.join(os.tmpdir(), 'omni_el_out_' + process.pid + '.lua');
fs.writeFileSync(tmpIn, content);
try {
const cp = require('child_process');
const r = cp.spawnSync(process.execPath, [elPath, tmpIn, tmpOut], { timeout: 170000, maxBuffer: 50 * 1024 * 1024, cwd: ROOT, encoding: 'utf8' });
if (fs.existsSync(tmpOut) && fs.statSync(tmpOut).size > 0) return { success: true, output: fs.readFileSync(tmpOut, 'utf8') };
if (r.status === 0 && r.stdout && r.stdout.trim()) return { success: true, output: r.stdout };
return { success: false, error: 'envlogger.js exports no run function' + (loadErr ? ' (load error: ' + loadErr.message + ')' : '') + '; CLI mode gave no output: ' + String(r.stderr || '').slice(0, 800) };
} catch (e) {
return { success: false, error: String(e.message || e).slice(0, 1500) };
} finally {
try { fs.unlinkSync(tmpIn); } catch (_) {}
try { fs.unlinkSync(tmpOut); } catch (_) {}
}
}
default:
return { success: false, error: 'Unknown Omni engine: ' + type };
}
}

function normalizeResult(res) {
if (!res) return { success: false, error: 'empty result' };
if (res.success === true && res.output) return res;
if (typeof res === 'string' && res.length > 0) return { success: true, output: res };
if (res.output && !res.error) return { success: true, output: res.output };
if (res.success === false) return res;
if (res.code === 0 && res.stdout) return { success: true, output: res.stdout };
return { success: false, error: res.error || res.message || 'engine failed' };
}


// ── engine availability check (used by bot.py at startup) ─────────────────
const ENGINE_REQS = {
prometheus: { files: ['ProstoneDeobf/bin/pdeobf.js', 'proc.js'] },
moonsec: { mod: 'moonsec_deob.js', fn: 'deobfuscateMoonsec' },
ironbrew2: { mod: 'ironbrew2_deob.js', fn: 'deobfuscateIronBrew2' },
hercules: { mod: 'hercules_deob.js', fn: 'deobfuscateHercules' },
clyde: { mod: 'clyde_static_deob.js', fn: 'deobfuscateClyde' },
goofyscator: { mod: 'goofyscator_deob.js', fn: 'deobfuscateGoofyscator' },
psu: { mod: 'psu_deob.js', fn: 'deobfuscatePsu' },
moonveil: { mod: 'moonveil_deob.js', fn: 'deobfuscateMoonVeil' },
luaobfuscator: { mod: 'LuaObf-Deobf/deobf.js', fn: 'deobf' },
'77fuscator': { mod: '77fuscator_deob.js', fn: 'deobfuscate77fuscator' },
ironveil: { mod: 'ironveil_deob.js', fn: 'deobfuscateIronveil' },
luraphv15: { mod: 'luraph_v15_deob.js', fn: 'deobfuscateLuraphV15' },
luraphv146: { mod: 'luraph_v14_deob.js', fn: 'deobfuscateLuraphV14' },
luraphv147: { mod: 'luraph_v14_deob.js', fn: 'deobfuscateLuraphV14' },
luraphv148: { mod: 'luraph_v14_deob.js', fn: 'deobfuscateLuraphV14' },
luraphv149: { mod: 'luraph_v14_deob.js', fn: 'deobfuscateLuraphV14' },
envlogger: { envlogger: true },
};

function checkEngines() {
const out = {};
for (const [eng, rq] of Object.entries(ENGINE_REQS)) {
const r = { ok: false, detail: '' };
try {
if (rq.mod) {
const full = path.join(DEOB, rq.mod);
if (!fs.existsSync(full)) { r.detail = 'file missing: deobfuscators/' + rq.mod; }
else {
const m = safeRequire(rq.mod);
if (!m) r.detail = rq.mod + ' found but fails to load (require error)';
else if (typeof m[rq.fn] !== 'function') r.detail = rq.mod + ' loads but has no ' + rq.fn + '()';
else { r.ok = true; r.detail = rq.mod + ' → ' + rq.fn + '()'; }
}
} else if (rq.envlogger) {
const full = path.join(ROOT, 'envlogger.js');
if (!fs.existsSync(full)) r.detail = 'file missing: omnidbf/envlogger.js';
else {
let m = null, err = null;
let src = ''; try { src = fs.readFileSync(full, 'utf8'); } catch (_) {}
if (/module\.exports|\bexports\.\w+\s*=|\bexports\[/.test(src)) { try { m = require(full); } catch (e) { err = e; } }
const names = ['runDump', 'run', 'runEnvLogger', 'runEnvlogger', 'envlog', 'envLogger', 'dump', 'log', 'execute', 'process'];
const has = typeof m === 'function' ? '(module)' : (m && names.find((n) => typeof m[n] === 'function')) || (m && m.default && typeof m.default === 'function' ? 'default' : '');
if (has) {
r.ok = true; r.detail = 'envlogger.js → ' + has + '()';
try { if (m && typeof m.isAvailable === 'function') { const av = m.isAvailable(); if (!av.ok) { r.ok = false; r.detail = 'envlogger.js loads but dump engine unavailable: ' + av.reason; } else r.detail += ' + Lune + envlogger/src ok'; } } catch (e) {}
}
else { r.ok = true; r.detail = 'envlogger.js present, no known export' + (err ? ' (load error: ' + String(err.message).slice(0, 80) + ')' : '') + ' — will run as CLI'; r.warn = true; }
}
} else {
const missing = (rq.files || []).filter((f) => !fs.existsSync(path.join(DEOB, f)));
if (rq.anyFiles && !rq.anyFiles.some((f) => fs.existsSync(path.join(DEOB, f)))) missing.push(rq.anyFiles.join(' | '));
if (missing.length) r.detail = 'file missing: ' + missing.join(', ');
else { r.ok = true; r.detail = (rq.files || []).concat(rq.anyFiles ? [rq.anyFiles.find((f) => fs.existsSync(path.join(DEOB, f)))] : []).join(' + '); }
}
} catch (e) { r.detail = 'check error: ' + String(e.message || e).slice(0, 120); }
out[eng] = r;
}
return out;
}

async function main() {
const args = process.argv.slice(2);
if (args[0] && args[0].toLowerCase() === 'check') {
process.stdout.write(JSON.stringify({ root: ROOT, deob: DEOB, engines: checkEngines() }));
process.exit(0);
}
if (args.length < 2) {
die('usage: node omni_cli.js detect <input> | node omni_cli.js <engine> <input> <output>');
}
const cmd = args[0].toLowerCase();
if (cmd === 'detect') {
const content = readInput(args[1]);
const result = runDetect(content);
process.stdout.write(JSON.stringify(result));
return;
}
if (args.length < 3) die('usage: node omni_cli.js <engine> <input> <output>');
const engine = cmd;
const content = readInput(args[1]);
const outPath = args[2];
const res = normalizeResult(await runEngine(engine, content, path.basename(args[1])));
if (!res.success) {
process.stderr.write(JSON.stringify({ ok: false, error: res.error || 'failed' }) + '\n');
process.exit(2);
}
writeOutput(outPath, res.output);
process.stdout.write(JSON.stringify({ ok: true, bytes: Buffer.byteLength(res.output, 'utf8') }) + '\n', () => process.exit(0));
}

main().catch((e) => die(e && e.stack || e));
