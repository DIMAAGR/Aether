import hashlib
import json
import subprocess
import sys
from pathlib import Path

cli = Path(sys.argv[1]).resolve()
print("CLI", hashlib.sha256(cli.read_bytes()).hexdigest(), flush=True)
for n, a in json.loads(Path("index.json").read_text()).items():
    if sys.argv[2:] and n not in sys.argv[2:]:
        continue
    f = Path(n + ".apk")
    with f.open("rb") as h:
        assert hashlib.file_digest(h, "sha256").hexdigest() == a["hash"]
    r = subprocess.run(
        [cli, "install", "--preflight", f], capture_output=True, check=False
    )
    print("===", n, r.returncode, flush=True)
    sys.stdout.buffer.write(r.stdout)
    sys.stdout.flush()
    sys.stderr.buffer.write(r.stderr)
    sys.stderr.flush()
    item = {
        "exit": r.returncode,
        "reason": r.stderr.decode().strip() if r.returncode else "OK",
    }
    if not r.returncode:
        assert a["hash"].encode() in r.stdout
    item["auth"] = b"autenticado" in r.stdout
    item["reason"] = (
        " | ".join(
            s[14:]
            for s in r.stdout.decode().splitlines()
            if s.startswith("incompatível: ")
        )
        or item["reason"]
    )
    Path("proof", n + ".pre").write_text(json.dumps(item, ensure_ascii=False))
