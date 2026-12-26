// Chrome'u başsız açıp sayfadan kare alır. node cek.mjs <chrome> <url> <en> <boy> <çıktı.png | klasör> [kare sayısı]
// Çok kareli kipte sayfanın window.kare(t) işlevi 0..1 arası zamanla çağrılır.
import { spawn } from 'node:child_process'; import { mkdtempSync, writeFileSync, mkdirSync } from 'node:fs'; import { tmpdir } from 'node:os'; import { join } from 'node:path'
const [chrome, url, w, h, out, n] = process.argv.slice(2), port = 9300 + process.pid % 600
const p = spawn(chrome, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'cek-'))}`, '--hide-scrollbars', '--force-device-scale-factor=1', '--allow-file-access-from-files', '--no-first-run', 'about:blank'], { stdio: 'ignore' })
let t; for (let i = 0; i < 100 && !t; i++) { await new Promise(r => setTimeout(r, 100)); t = await fetch(`http://127.0.0.1:${port}/json`).then(r => r.json()).then(l => l.find(x => x.type == 'page')).catch(() => 0) }
const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r); let id = 0; const wait = {}; ws.onmessage = m => { m = JSON.parse(m.data); wait[m.id]?.(m.result ?? m) }
const c = (method, params = {}) => new Promise(r => { wait[++id] = r; ws.send(JSON.stringify({ id, method, params })) })
await c('Emulation.setDeviceMetricsOverride', { width: +w, height: +h, deviceScaleFactor: 1, mobile: false }); await c('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } }); await c('Page.navigate', { url })
await new Promise(r => setTimeout(r, 700)); await c('Runtime.evaluate', { expression: 'Promise.all([document.fonts.ready,...[...document.images].map(i=>i.decode().catch(()=>0))])', awaitPromise: true })
const shot = async f => writeFileSync(f, Buffer.from((await c('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
if (n) { mkdirSync(out, { recursive: true }); for (let i = 0; i < +n; i++) { const r = await c('Runtime.evaluate', { expression: `kare(${i / +n})` }); if (r.exceptionDetails) console.log(r.exceptionDetails.exception.description); await shot(join(out, String(i).padStart(3, '0') + '.png')) } } else await shot(out)
ws.close(); p.kill()
