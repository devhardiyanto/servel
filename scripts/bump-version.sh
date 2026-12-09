#!/usr/bin/env bash
# Naikkan versi Kova di kelima file yang diperiksa job CI `release-ready`.
# Pakai: scripts/bump-version.sh 3.37.0   (dari root repo)
set -euo pipefail
NEW="${1:?usage: scripts/bump-version.sh X.Y.Z}"
[[ "$NEW" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "version must be X.Y.Z" >&2; exit 1; }
python3 - "$NEW" <<'PY'
import json, re, sys
new = sys.argv[1]
old = json.load(open('src-tauri/tauri.conf.json'))['version']
if old == new:
    sys.exit(f'already at {new}')

def sub(path, pattern, repl, count=1):
    s = open(path, encoding='utf-8').read()
    out, n = re.subn(pattern, repl, s, count=count, flags=re.M)
    if n != count:
        sys.exit(f'{path}: expected {count} replacement(s), got {n}')
    open(path, 'w', encoding='utf-8').write(out)

v = re.escape(old)
sub('package.json', rf'^(  "version": ")({v})(")', rf'\g<1>{new}\g<3>')
# package-lock: versi root dan packages[""]
sub('package-lock.json', rf'^(  "version": ")({v})(")', rf'\g<1>{new}\g<3>')
sub('package-lock.json', rf'^(      "version": ")({v})(")', rf'\g<1>{new}\g<3>')
sub('src-tauri/Cargo.toml', rf'^(version = ")({v})(")', rf'\g<1>{new}\g<3>')
sub('src-tauri/tauri.conf.json', rf'^(  "version": ")({v})(")', rf'\g<1>{new}\g<3>')
sub('src-tauri/Cargo.lock', rf'^(name = "servel"\nversion = ")({v})(")', rf'\g<1>{new}\g<3>')
print(f'{old} -> {new}')
PY
echo "Jangan lupa: docs/releases/v$NEW.md"
