import init, { Game, version } from './pkg/mecha_clash.js';

const TARGET_W = 512;
const TARGET_H = 288;
const STORAGE_KEY = 'mecha_clash_champion_v4';

const canvas = document.getElementById('game');
const loading = document.getElementById('loading');
const fullscreenBtn = document.getElementById('fullscreen');
const resetBtn = document.getElementById('reset-ai');

let game = null;

function resize() {
  const maxW = Math.min(window.innerWidth - 32, 1360);
  const maxH = Math.max(220, window.innerHeight - 270);
  let s = Math.min(maxW / TARGET_W, maxH / TARGET_H);
  if (s >= 1) s = Math.floor(s);
  s = Math.max(s, 0.55);
  canvas.style.width = `${Math.round(TARGET_W * s)}px`;
  canvas.style.height = `${Math.round(TARGET_H * s)}px`;
}

const GAME_CODES = new Set([
  'Space', 'Enter', 'Escape',
  'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight',
  'ShiftLeft', 'ShiftRight',
  'KeyA', 'KeyD', 'KeyW', 'KeyS', 'KeyJ', 'KeyK', 'KeyL', 'KeyU', 'KeyI', 'KeyP',
  'Comma', 'Period', 'Slash', 'Semicolon', 'Quote',
  'Digit1', 'Digit2', 'Digit3', 'KeyT', 'KeyR',
]);

window.addEventListener('keydown', (e) => {
  if (GAME_CODES.has(e.code)) e.preventDefault();
  if (game) game.key(e.code, true);
});

window.addEventListener('keyup', (e) => {
  if (GAME_CODES.has(e.code)) e.preventDefault();
  if (game) game.key(e.code, false);
});

window.addEventListener('blur', () => {
  if (!game) return;
  for (const code of GAME_CODES) game.key(code, false);
});

function canvasPos(e) {
  const r = canvas.getBoundingClientRect();
  return [
    ((e.clientX - r.left) / r.width) * TARGET_W,
    ((e.clientY - r.top) / r.height) * TARGET_H,
  ];
}

canvas.addEventListener('mousemove', (e) => {
  if (!game) return;
  const [x, y] = canvasPos(e);
  game.mouse_move(x, y);
});

canvas.addEventListener('mousedown', (e) => {
  e.preventDefault();
  if (!game) return;
  const [x, y] = canvasPos(e);
  game.mouse_down(x, y);
});

canvas.addEventListener('contextmenu', (e) => e.preventDefault());

fullscreenBtn.addEventListener('click', () => {
  const host = document.getElementById('crt');
  if (!document.fullscreenElement) {
    host.requestFullscreen?.().catch(() => {});
  } else {
    document.exitFullscreen?.().catch(() => {});
  }
});

resetBtn.addEventListener('click', () => {
  localStorage.removeItem(STORAGE_KEY);
  window.location.reload();
});

document.addEventListener('fullscreenchange', () => {
  setTimeout(resize, 60);
});

window.addEventListener('resize', resize);
resize();

let last = performance.now();

function loop(now) {
  const dt = Math.min((now - last) / 1000, 0.05);
  last = now;
  if (game) {
    game.tick(dt);
    game.render();
    const save = game.drain_save();
    if (save) {
      try { localStorage.setItem(STORAGE_KEY, save); } catch (_) {}
    }
  }
  requestAnimationFrame(loop);
}

async function boot() {
  try {
    await init();
    game = new Game(canvas);
    window.__game = game;
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved) {
      try { game.load_data(saved); } catch (_) {}
    }
    loading.classList.add('is-hidden');
    document.body.dataset.version = version();
    requestAnimationFrame(loop);
  } catch (err) {
    loading.innerHTML = `<p style="color:#ff5d8f">机甲核心装载失败：${String(err)}</p>`;
    console.error(err);
  }
}

boot();
