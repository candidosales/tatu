// Run through motion-e2e.sh, which starts the server and sets these.
const { chromium } = require(process.env.PLAYWRIGHT);
const fs = require('fs'), crypto = require('crypto');
const W = process.env.WORK, B = process.env.URL, OUT = __dirname;
const totp = (b32) => { const a='ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'; let bits=''; for (const c of b32.replace(/\s|=/g,'')) bits += a.indexOf(c).toString(2).padStart(5,'0');
  const key = Buffer.from(bits.match(/.{8}/g).map(b=>parseInt(b,2))); const ctr=Buffer.alloc(8); ctr.writeBigUInt64BE(BigInt(Math.floor(Date.now()/30000)));
  const h = crypto.createHmac('sha1', key).update(ctr).digest(); const o=h[19]&15; return String((h.readUInt32BE(o)&0x7fffffff)%1e6).padStart(6,'0'); };
const results = []; const ok = (name, cond, info = '') => { results.push(`${cond ? 'PASS' : 'FAIL'}  ${name}${info ? '  (' + info + ')' : ''}`) };
const sleep = ms => new Promise(r => setTimeout(r, ms));
(async () => {
  for (let i = 0; i < 60; i++) { try { if ((await fetch(B + '/_ping')).ok) break } catch {} await sleep(500) }
  const b = await chromium.launch({ channel: 'chrome', args: ['--window-size=1280,1000'] });
  const ctx = await b.newContext({ viewport: { width: 1280, height: 800 }, locale: 'en-US' });
  await ctx.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: B });
  const p = await ctx.newPage();
  const errs = []; p.on('pageerror', e => errs.push(e.message));
  const cdp = await ctx.newCDPSession(p); let n = 0; const times = [];
  cdp.on('Page.screencastFrame', async f => { fs.writeFileSync(`${W}/frames/${String(n).padStart(5, '0')}.jpg`, Buffer.from(f.data, 'base64')); times.push(f.metadata.timestamp); n++; await cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {}) });
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 85, everyNthFrame: 1 });

  // 5 · sign-in: step slides in, wrong code shakes, digits pop
  await p.goto(B + '/login'); await sleep(600);
  await p.fill('input[type=email]', 'motion@tatu.test'); await p.fill('input[type=password]', 'motion-pass-123'); await p.keyboard.press('Enter');
  await p.waitForSelector('p.font-mono'); const secret = (await p.textContent('p.font-mono')).replace(/\s/g, '');
  ok('login: enroll step animates in', await p.evaluate(() => getComputedStyle(document.querySelector('form > div')).animationName === 'step'));
  await sleep(700);
  await p.click('input[name=code]'); await p.keyboard.type('000000', { delay: 120 });
  await p.waitForSelector('p.text-bad'); await sleep(60);
  ok('login: wrong code shakes the boxes', await p.evaluate(() => document.querySelector('input[name=code]').parentElement.getAnimations().length > 0));
  await sleep(900);
  await p.click('input[name=code]'); await p.keyboard.type('4');
  ok('login: typed digit pops', await p.evaluate(() => getComputedStyle(document.querySelector('input[name=code]').parentElement.querySelector('span > span')).animationName === 'digit'));
  await p.keyboard.press('Backspace'); await sleep(200);
  // 3 · copy, on the account key
  const copy = await p.getByRole('button', { name: 'Copy' }).first().elementHandle();
  const w0 = (await copy.boundingBox()).width; await copy.click(); await sleep(250);
  const w1 = (await copy.boundingBox()).width;
  ok('copy: width stays the same', Math.abs(w0 - w1) < 0.5, `${w0.toFixed(1)} → ${w1.toFixed(1)}`);
  ok('copy: shows Copied', await copy.evaluate(b => b.children[1].getAttribute('aria-hidden') === 'false'));
  ok('copy: clipboard has the key', (await p.evaluate(() => navigator.clipboard.readText())).replace(/\s/g, '') === secret);
  await sleep(1600);
  ok('copy: returns to Copy after 1.5 s', await copy.evaluate(b => b.children[0].getAttribute('aria-hidden') === 'false'));
  await p.click('input[name=code]'); await p.keyboard.type(totp(secret), { delay: 120 });
  await p.waitForURL(B + '/'); await sleep(300);

  // 6 · first app: tatu waves, tiles rise staggered
  const first = await p.evaluate(() => ({ img: getComputedStyle(document.querySelector('img[src*="tatu-hi"]')).animationName,
    delays: [...document.querySelectorAll('.grid-cols-3 > button')].map(t => getComputedStyle(t).animationDelay) }));
  ok('first app: tatu waves', first.img === 'hello'); ok('first app: tiles staggered', first.delays.join() === '0.26s,0.31s,0.375s', first.delays.join());
  await sleep(1600);

  // 1A · deploy finishes (apps mocked; deploy flips running -> success)
  const apps = JSON.parse(fs.readFileSync(`${W}/apps.json`, 'utf8'));
  const now = new Date().toISOString(); let phase = 'running';
  const running = { id: 99, status: 'running', trigger: 'manual', commit: '4f2a9c1', created_at: now, started_at: now, finished_at: null };
  await p.route(B + '/api/apps', r => r.fulfill({ json: apps.map((a, i) => i ? a : { ...a, deployments: [phase === 'idle' ? null : { ...running, status: phase === 'done' ? 'success' : 'running', finished_at: phase === 'done' ? new Date().toISOString() : null }, ...a.deployments].filter(Boolean) }) }));
  await p.route(B + '/api/server', r => r.fulfill({ json: JSON.parse(fs.readFileSync(`${W}/checks.json`, 'utf8')) }));
  await p.route(/\/api\/deployments\/\d+\/log/, r => r.fulfill({ body: '$ git fetch origin main\nHEAD is now at 4f2a9c1\n$ docker compose up --build --wait\n ✔ Container shop-web-1  Started\n' }));
  await p.route(/\/api\/apps\/storefront\/deploy/, r => r.fulfill({ json: {} }));
  phase = 'idle'; await p.goto(B + '/'); await sleep(1000);
  const card = p.locator('section').first();
  ok('apps: squares seen on load do not animate', await card.evaluate(s => [...s.querySelectorAll('.rounded-sm')].every(q => getComputedStyle(q).animationName === 'none')));
  phase = 'running'; await card.getByRole('button', { name: 'Deploy' }).click();
  await p.evaluate(() => window.dispatchEvent(new Event('focus'))); await sleep(2500);
  const logOpen = await card.evaluate(s => s.querySelector('.grid.transition-\\[grid-template-rows\\]').getBoundingClientRect().height);
  ok('deploy: live log opens', logOpen > 40, `${Math.round(logOpen)}px`);
  ok('deploy: new square lands', await card.evaluate(s => getComputedStyle(s.querySelector('.rounded-sm')).animationName === 'land'));
  await sleep(1500);
  await card.evaluate(s => { const g = s.querySelector('.grid.transition-\\[grid-template-rows\\]'); window.__h = [];
    const tick = () => { window.__h.push(Math.round(g.getBoundingClientRect().height)); if (window.__h.length < 120) requestAnimationFrame(tick) }; tick() });
  phase = 'done'; await p.evaluate(() => window.dispatchEvent(new Event('focus')));
  await card.locator('.animate-done').waitFor({ timeout: 8000 }).then(() => ok('deploy: dot pulses once', true), () => ok('deploy: dot pulses once', false));
  await sleep(1200);
  const hs = await p.evaluate(() => window.__h); const between = [...new Set(hs.filter(h => h > 0 && h < logOpen))];
  ok('deploy: log closes gradually', between.length >= 4, `${between.length} in-between frames: ${between.slice(0, 8).join(', ')}…`);
  ok('deploy: log unmounted after close', await card.evaluate(s => !s.querySelector('.grid.transition-\\[grid-template-rows\\] .font-mono')));
  ok('deploy: pulse removed after it ran', await card.evaluate(s => !s.querySelector('.animate-done')));

  // 4 · tooltip
  const sq = card.locator('.rounded-sm').nth(2); await sq.hover(); await sleep(40);
  const tipMid = await card.evaluate(s => +getComputedStyle(s.querySelectorAll('.rounded-sm')[2].nextElementSibling).opacity);
  await sleep(250);
  const tipEnd = await card.evaluate(s => +getComputedStyle(s.querySelectorAll('.rounded-sm')[2].nextElementSibling).opacity);
  ok('tooltip: fades in', tipMid > 0 && tipMid < 1 && tipEnd === 1, `opacity ${tipMid.toFixed(2)} → ${tipEnd}`);
  await p.mouse.move(5, 5); await sleep(400);

  // 2 · press
  const btn = card.getByRole('button', { name: 'Deploy' }); const bb = await btn.boundingBox();
  await p.mouse.move(bb.x + bb.width / 2, bb.y + bb.height / 2); await p.mouse.down(); await sleep(220);
  ok('button: shrinks while pressed', await btn.evaluate(e => getComputedStyle(e).scale === '0.97'), await btn.evaluate(e => getComputedStyle(e).scale));
  await p.mouse.move(5, 5); await p.mouse.up(); await sleep(400);

  ok('no page errors', errs.length === 0, errs.join(' | '));
  await cdp.send('Page.stopScreencast'); await b.close();
  const list = times.map((t, i) => `file '${W}/frames/${String(i).padStart(5, '0')}.jpg'\nduration ${((times[i + 1] ?? t + 0.5) - t).toFixed(3)}`).join('\n');
  fs.writeFileSync(`${W}/list.txt`, list);
  fs.writeFileSync(`${OUT}/motion-e2e.txt`, results.join('\n') + '\n');
  console.log(results.join('\n'));
  process.exitCode = results.some(r => r.startsWith('FAIL')) ? 1 : 0;
})();
