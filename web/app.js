import init, { run_shell_command } from "./pkg/cli_shell.js";

const statusEl = document.getElementById("wasmStatus");
const terminalEl = document.getElementById("terminalOut");
const cmdEl = document.getElementById("cmdInput");
const stageBadge = document.getElementById("stageBadge");
const mTok = document.getElementById("mTok");
const mStages = document.getElementById("mStages");
let ready = false;

function run() {
  if (!ready) return;
  const res = JSON.parse(run_shell_command(cmdEl.value));
  if (!res.ok) {
    stageBadge.textContent = "Parse Error";
    terminalEl.textContent = `cli-shell: ${res.error}`;
    return;
  }
  stageBadge.textContent = `${res.stages} stage${res.stages === 1 ? "" : "s"}`;
  mTok.textContent = String(res.tokens);
  mStages.textContent = String(res.stages);
  terminalEl.textContent = res.output;
}

for (const btn of document.querySelectorAll("[data-cmd]")) {
  btn.addEventListener("click", () => {
    cmdEl.value = btn.dataset.cmd;
    run();
  });
}
cmdEl.addEventListener("keydown", (e) => {
  if (e.key === "Enter") run();
});
document.getElementById("runBtn").addEventListener("click", run);

init().then(() => {
  ready = true;
  statusEl.textContent = "Rust WASM Ready";
  statusEl.classList.add("ready");
  run();
}).catch((err) => {
  statusEl.textContent = "WASM Load Error";
  terminalEl.textContent = String(err);
});
