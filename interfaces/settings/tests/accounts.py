#!/usr/bin/env python3
"""See who may use an account and take it back, through the window.

usage: accounts.py CLI OUTPUT_DIR

Nothing appears on screen. HOME is a new private directory with two synthetic
accounts, so no account of this Mac is read or changed.
"""
import json, os, shutil, subprocess, sys, tempfile
from pathlib import Path
from gui import Window

cli, output = str(Path(sys.argv[1]).resolve()), Path(sys.argv[2]).resolve()
os.environ["AETHER_SETTINGS_HIDDEN"] = "1"
os.umask(0o077)
output.mkdir(parents=True, exist_ok=True)
home = Path(tempfile.mkdtemp(prefix="aether-settings-")).resolve()
index = home / "Library/Application Support/Aether/accounts/index.tsv"


def told(*command):
    out = subprocess.run([cli, "accounts", *command, "--json"], env=dict(os.environ, HOME=str(home)),
                         capture_output=True, text=True, check=True).stdout
    return [json.loads(line) for line in out.splitlines()]


def allowed():
    return sorted((row["name"], row["package"], row["token"]) for row in told("allowed"))


window = None
try:
    index.parent.mkdir(parents=True, mode=0o700)
    index.write_text('dev.type\tann "a"\tdev.owner\t\t0\t\tdev.mail=read,dev.mail=send,dev.chat=read\n'
                     "dev.type\tbob\x01\tdev.owner\t\t0\t\tdev.mail=read\n")
    before = allowed()
    assert len(before) == 4, before
    window = Window(home, cli)
    window.until("Privacy & Security")
    window.do("side Accounts")
    access = 'Remove access of dev.mail to ann "a"'
    text = window.until(f"<{access}>", "<Remove access of dev.mail to bob\x01>", '<Remove access of dev.chat to ann "a">')
    assert text.count(f"<{access}>") == 1, text
    window.shot(output / "accounts.png")

    window.do(f"press {access}")
    window.until("sheet: Remove the access of “dev.mail”")
    window.do("answer Cancel")
    window.ask("text")
    assert allowed() == before

    # It loses every token of this account, and only of this one.
    window.do(f"press {access}")
    window.until("sheet: Remove the access of “dev.mail”")
    window.do("answer Remove Access")
    limit = 60
    while f"<{access}>" in window.ask("text") or allowed() == before:
        limit -= 1
        assert limit, "nothing changed"
        window.ask("text")
        subprocess.run(["sleep", "0.1"], check=True)
    assert allowed() == [('ann "a"', "dev.chat", "read"), ("bob\x01", "dev.mail", "read")]
    assert len(told("list")) == 2
    window.until('<Remove access of dev.chat to ann "a">', "<Remove access of dev.mail to bob\x01>")
    window.shot(output / "revoked.png")

    # A failed reading is not an empty list.
    index.unlink()
    index.mkdir()
    window.do("reload")
    text = window.until("could not read the accounts")
    assert "No Android account" not in text
    index.rmdir()
    window.do("reload")
    window.until("No Android account")

    # The microG option has its own page, with the warning before any click.
    window.do("side microG")
    text = window.until("AVISO (ADR 104", "Desativada por padrão")
    window.shot(output / "microg.png")
    window.do("press Compatibilidade de assinatura do microG")
    window.until("sheet: Ativar compatibilidade")
    window.do("answer Cancelar")
    window.until("Desativada por padrão")
    window.do("side Privacy & Security")
    assert "microG" not in window.until("Photos and Videos").split("<Search>")[0]
    window.do("side Developer Options")
    window.until("QuickCore, the only engine")
    window.shot(output / "developer.png")
    window.close()
    window = None
    print("accounts: ok")
finally:
    if window:
        window.process.kill()
    shutil.rmtree(home)
