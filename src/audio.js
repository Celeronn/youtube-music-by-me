// The only hand-written JavaScript: the webview's audio element, driven from Rust.
const audio = window.__crimson || (window.__crimson = new Audio());
let volume = 0.8, fade = 2, last = 0;
function level() {
  let v = volume;
  if (fade > 0 && audio.duration) {
    v *= Math.max(0, Math.min(1, audio.currentTime / fade, (audio.duration - audio.currentTime) / fade));
  }
  audio.volume = v;
}
audio.ontimeupdate = () => {
  level();
  const now = Date.now();
  if (now - last > 450) { // a few updates a second is enough and keeps CPU low
    last = now;
    dioxus.send({ kind: "time", pos: audio.currentTime || 0, dur: audio.duration || 0 });
  }
};
audio.onended = () => dioxus.send({ kind: "ended", pos: 0, dur: 0 });
audio.onerror = () => dioxus.send({ kind: "error", pos: 0, dur: 0 });
while (true) {
  const c = await dioxus.recv();
  if (c.cmd === "load") { audio.src = c.url; audio.volume = fade > 0 ? 0 : volume; audio.play().catch(() => {}); }
  if (c.cmd === "toggle") { audio.paused ? audio.play().catch(() => {}) : audio.pause(); }
  if (c.cmd === "stop") { audio.pause(); audio.removeAttribute("src"); }
  if (c.cmd === "seek" && audio.duration) audio.currentTime = c.value * audio.duration;
  if (c.cmd === "set") { volume = c.volume; fade = c.fade; level(); }
}
