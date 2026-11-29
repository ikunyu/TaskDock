import re, sys, pathlib

if len(sys.argv) != 2:
    sys.exit("usage: python scripts/bump-version.py <new-version>  e.g. 1.2.3")
NEW = sys.argv[1].strip()
if not re.fullmatch(r"\d+\.\d+\.\d+", NEW):
    sys.exit(f"bad version: {NEW!r}")
root = pathlib.Path(__file__).resolve().parent.parent
OLD = re.search(r'"version": "([^"]+)"', (root / "package.json").read_text(encoding="utf-8")).group(1)
if OLD == NEW:
    sys.exit(f"version already {NEW}")
print(f"{OLD} -> {NEW}")


def sub_exact(path, old, new, count=1):
    p = root / path
    s = p.read_text(encoding="utf-8")
    n = s.count(old)
    if n < count:
        sys.exit(f"{path}: expected {count} match(es) of {old!r}, found {n}")
    s = s.replace(old, new, count)
    p.write_text(s, encoding="utf-8")
    print(f"{path}: {count} replaced")


# package.json: only the top-level version (first "version" key in the file)
sub_exact("package.json", f'"version": "{OLD}"', f'"version": "{NEW}"', 1)

# package-lock.json: root version + packages[""] version (first two occurrences)
p = root / "package-lock.json"
s = p.read_text(encoding="utf-8")
old_key = f'"version": "{OLD}"'
if s.count(old_key) < 2:
    sys.exit("package-lock.json: expected at least 2 version keys")
p.write_text(s.replace(old_key, f'"version": "{NEW}"', 2), encoding="utf-8")
print("package-lock.json: 2 entries")

# Cargo.toml: [package] version near top
p = root / "src-tauri/Cargo.toml"
s = p.read_text(encoding="utf-8")
head = s.split("[dependencies]")[0]
if f'version = "{OLD}"' not in head:
    sys.exit("Cargo.toml: package version not found in header")
p.write_text(s.replace(f'version = "{OLD}"', f'version = "{NEW}"', 1), encoding="utf-8")
print("Cargo.toml: package version")

# Cargo.lock: taskdock block only
p = root / "src-tauri/Cargo.lock"
s = p.read_text(encoding="utf-8")
s2, n = re.subn(r'(name = "taskdock"\nversion = ")' + re.escape(OLD) + r'"', r"\g<1>" + NEW + '"', s)
if n != 1:
    sys.exit(f"Cargo.lock: rewrote {n} taskdock entries, expected 1")
p.write_text(s2, encoding="utf-8")
print("Cargo.lock: taskdock entry")

sub_exact("src-tauri/tauri.conf.json", f'"version": "{OLD}"', f'"version": "{NEW}"')
sub_exact("src/stores/app.ts", f"const appVersion = ref('{OLD}');", f"const appVersion = ref('{NEW}');")
sub_exact("src/services/bridge.ts", f"appVersion: '{OLD}',", f"appVersion: '{NEW}',")
sub_exact("release-config.json", f'"appVersion":  "{OLD}"', f'"appVersion":  "{NEW}"')
print("done")
