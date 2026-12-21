#!/bin/sh
# Static battery for an external APK (ADR 076, AET-062 and AET-118).
# Never executes APK code. Without a reviewed row (admitted-apps.lock), the
# run and install attempts must be refused before any worker, volume or
# temporary environment exists. With one, only the static install check runs
# (expected to pass); opening the app belongs to the functional battery.
# usage: external_battery.sh <app.apk> <label>
# Result: tasks/evidencias/118/external/<label>.jsonl
set -u
cd "$(dirname "$0")/../../.." || exit 2
APK=${1:?usage: external_battery.sh <app.apk> <label>}
LABEL=${2:?label}
E=$HOME/.local/share/aether-context-tools/bin/evidence-run
CLI=target/release/aether
OUT=tasks/evidencias/118/external/$LABEL.jsonl
mkdir -p tasks/evidencias/118/external
# Private copy in its own directory, outside the input folder.
SHA=$(shasum -a 256 "$APK" | cut -d' ' -f1)
WORK=target/differential/external/$SHA
mkdir -p "$WORK" && chmod 700 "$WORK"
# Reuse the read-only copy from an earlier round only if its digest matches.
if [ -f "$WORK/input.apk" ] && [ "$(shasum -a 256 "$WORK/input.apk" | cut -d' ' -f1)" = "$SHA" ]; then :
else rm -f "$WORK/input.apk"; cp "$APK" "$WORK/input.apk" && chmod 400 "$WORK/input.apk" || exit 2
fi
COPY=$WORK/input.apk
: > "$OUT"
environments() { find target/differential -maxdepth 1 \( -name 'temporary-*' -o -name 'activity-*' -o -name 'installed-*' \) | sort; }
json() { python3 -I -c 'import json,sys; print(json.dumps(sys.argv[1]))' "$1"; }
# step <name> <expected exit codes, comma separated> <command...>
step() {
  name=$1; expect=$2; shift 2
  before=$(environments)
  log=$("$E" "$@" 2>&1 | sed -n 's/^Evidência completa: //p')
  rc=$(cat "$log/exit.txt")
  after=$(environments)
  case ",$expect," in *",$rc,"*) status=APPROVED ;; *) status=FAILED ;; esac
  side=false
  [ "$before" = "$after" ] || { side=true; status=FAILED; }
  last=$(tail -1 "$log/stderr.log" 2>/dev/null; tail -1 "$log/stdout.log" 2>/dev/null)
  printf '{"label":"%s","sha256":"%s","step":"%s","status":"%s","exit":%s,"expected":"%s","new_environment":%s,"evidence":%s,"last":%s}\n' \
    "$LABEL" "$SHA" "$name" "$status" "$rc" "$expect" "$side" "$(json "$log")" "$(json "$last")" >> "$OUT"
}
step version 0 "$CLI" --version
step inspect 0 "$CLI" inspect "$COPY"
step signature 0 "$CLI" inspect --signature "$COPY"
step doctor 0,7 "$CLI" doctor "$COPY"
step zip-listing 0 unzip -l "$COPY"
if grep -q "^$SHA " src/subsystems/android/admitted-apps.lock; then
  step install-check 0 "$CLI" install --check "$COPY"
else
  step install-refused 3 "$CLI" install --check "$COPY"
  step run-refused 3 "$CLI" run "$COPY" --hold 1
fi
# Contract summary against the current profile (Android 15, API 35, ARM64,
# 16 KiB pages) and the admission registry (AET-062: signed fixtures plus the
# reviewed rows of admitted-apps.lock).
inspect=$(sed -n 's/.*"step":"inspect".*"evidence":"\([^"]*\)".*/\1/p' "$OUT")
signature=$(sed -n 's/.*"step":"signature".*"evidence":"\([^"]*\)".*/\1/p' "$OUT")
python3 -I - "$inspect/stdout.log" "$signature/stdout.log" "$LABEL" "$SHA" tests/fixtures/visual-probes/verified.lock src/subsystems/android/admitted-apps.lock >> "$OUT" <<'PY'
import json, re, sys
text, sig, label, sha, pins = open(sys.argv[1]).read(), open(sys.argv[2]).read(), *sys.argv[3:5], open(sys.argv[5]).read() + open(sys.argv[6]).read()
admitted = [row.split(" ") for row in pins.splitlines() if row and not row.startswith("#")]
field = lambda key: (re.search(rf"^{key}: (.+)$", text, re.M) or [None, None])[1]
sdk = re.search(r"SDK: mínimo (\d+), alvo (\d+)", text)
launcher = field("Activity inicial")
aliases = re.findall(r"^  activity-alias: (\S+)(?: -> \S+)?(?: \(desabilitada\))?$", text, re.M)
permissions = re.findall(r"^  uses-permission: (\S+)$", text, re.M)
components = re.search(r"^componentes: (\d+) service, (\d+) provider, (\d+) receiver$", text, re.M)
dex = re.findall(r"^DEX: (\S+) \((\d+) bytes, versão (\d+), (\d+) classe", text, re.M)
abis = (field("ABIs nativas") or "").split(", ") if field("ABIs nativas") else []
arm64 = re.findall(r"^  lib/arm64-v8a/(\S+): .*$", text, re.M)
arm64_16k = re.findall(r"^  lib/arm64-v8a/\S+: .*alinhados a 16 KiB", text, re.M)
signers = re.findall(r"signer=([0-9a-f]{64})", sig)
print(json.dumps({"label": label, "sha256": sha, "step": "contracts",
    "package": field("pacote"), "version": field("versão"),
    "min_sdk": int(sdk[1]) if sdk else None, "target_sdk": int(sdk[2]) if sdk else None,
    "target_above_reference_api35": bool(sdk and int(sdk[2]) > 35),
    "launcher": launcher, "launcher_is_alias": launcher in aliases,
    "permissions": permissions, "shared_user_id": field("sharedUserId"),
    "processes": re.findall(r"^android:process: (\S+)$", text, re.M),
    "services_providers_receivers": [int(n) for n in components.groups()] if components else None,
    "dex_files": len(dex), "dex_classes": sum(int(d[3]) for d in dex), "dex_bytes": sum(int(d[1]) for d in dex),
    "abis": abis, "arm64": "arm64-v8a" in abis or not abis,
    "arm64_libraries": len(arm64), "arm64_16k_aligned": len(arm64_16k),
    "signers": signers, "signer_pinned": any(s in pins for s in signers),
    "admission": "reviewed row" if any(row[0] == sha for row in admitted)
                 else "no reviewed row (AET-062)"}, ensure_ascii=False))
PY
cat "$OUT"
