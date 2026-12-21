// Optional foreground watcher. On macOS fs.watch uses native FSEvents.
import {watch} from "node:fs";
import {spawn} from "node:child_process";
import {fileURLToPath} from "node:url";

const command = fileURLToPath(new URL("./aether-context", import.meta.url));
const ignored = /(?:^|\/)(?:\.git|target|node_modules|build|\.venv|dist|__pycache__)(?:\/|$)/;
let running = false;
let dirty = false;
let timer;

function schedule() {
    dirty = true;
    clearTimeout(timer);
    timer = setTimeout(sync, 1500);
}

function sync() {
    if (running || !dirty) return;
    running = true;
    dirty = false;
    const child = spawn(command, ["sync"], {stdio: "inherit"});
    child.on("exit", code => {
        running = false;
        if (code !== 0) console.error("Sync incomplete. Run aether-context sync to reconcile.");
        if (dirty) schedule();
    });
}

watch(process.argv[2], {recursive: true}, (_, name) => {
    if (!name || !ignored.test(name)) schedule();
});
schedule();
