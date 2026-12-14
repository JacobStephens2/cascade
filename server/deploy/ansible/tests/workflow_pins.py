# Run with Python 3 and GNU sha256sum on PATH. Offline: reads workflow and
# lock files only, plus one sha256sum run on a temp fixture. Guards the
# issue #95 pins so a future edit cannot silently unpin a deploy or release
# tool install. Exit 1 lists every gap.
import re
import subprocess
import sys
import tempfile
from pathlib import Path

repo = (
    Path(sys.argv[1]).resolve()
    if len(sys.argv) > 1
    else Path(__file__).resolve().parents[4]
)
gaps = []


def read(rel):
    path = repo / rel
    return path.read_text() if path.exists() else ""


def check(name, ok, detail=""):
    print(f"{'PASS' if ok else 'FAIL'} {name} {detail}".rstrip())
    if not ok:
        gaps.append(name)


sync = read(".github/workflows/deploy-sync.yml")
web = read(".github/workflows/deploy-web.yml")
rel_android = read(".github/workflows/release-android.yml")
rel_win = read(".github/workflows/release-windows.yml")
ci_android = read(".github/workflows/android.yml")
galaxy_req = read("server/deploy/ansible/requirements.yml")
pip_req = read("server/deploy/ansible/requirements.txt")
manifest = read("server/deploy/ansible/collections.sha256")
deploy_readme = read("server/deploy/README.md")

# Ansible: hash-locked pip install, version still asserted.
check(
    "ansible-pip-require-hashes",
    bool(re.search(r"pip install --require-hashes \S+ -r \S*requirements\.txt", sync)),
)
check("ansible-pip-no-bare-install", not re.search(r'pip install "ansible-core==', sync))
if pip_req:
    pkgs = re.findall(r"^([A-Za-z0-9_.-]+)==([^\s;\\]+)", pip_req, re.M)
    hashes = pip_req.count("--hash=sha256:")
    check(
        "ansible-lock-has-ansible-core-2.21.6",
        ("ansible-core", "2.21.6") in pkgs,
        str(pkgs[:3]),
    )
    check(
        "ansible-lock-every-package-hashed",
        hashes >= len(pkgs) and len(pkgs) >= 5,
        f"packages={len(pkgs)} hashes={hashes}",
    )
else:
    check(
        "ansible-lock-file-exists",
        False,
        "server/deploy/ansible/requirements.txt missing",
    )
check(
    "ansible-version-assert-kept",
    "ansible-playbook [core $ANSIBLE_CORE_VERSION]" in sync,
)

# Galaxy: versions in requirements.yml + digest manifest verified before install.
entries = re.findall(r'- name: (\S+)\n\s+version: "([^"]+)"', galaxy_req)
check("galaxy-versions-present", len(entries) == 4, str(entries))
check(
    "galaxy-sha256-verified-in-workflow",
    "sha256sum --strict -c" in sync and "collections.sha256" in sync,
)
check(
    "galaxy-download-no-cache-no-deps",
    "ansible-galaxy collection download --no-cache --no-deps" in sync,
)
check("galaxy-install-no-deps", "ansible-galaxy collection install --no-deps" in sync)
check(
    "manual-sequence-is-the-workflow-sequence",
    "dir=$(mktemp -d)" in galaxy_req
    and "*.tar.gz | LC_ALL=C sort" in galaxy_req
    and "ansible-galaxy collection install --no-deps" in galaxy_req,
)
if manifest:
    files = re.findall(r"^[0-9a-f]{64}  (\S+\.tar\.gz)$", manifest, re.M)
    expect = sorted(f"{name.replace('.', '-')}-{ver}.tar.gz" for name, ver in entries)
    check(
        "galaxy-manifest-matches-requirements",
        sorted(files) == expect,
        f"manifest={sorted(files)} expect={expect}",
    )
else:
    check("galaxy-manifest-exists", False, "collections.sha256 missing")
check(
    "no-bare-galaxy-install-instruction",
    "ansible-galaxy collection install -r" not in galaxy_req
    and "ansible-galaxy collection install -r" not in deploy_readme,
)

# The digest check must fail closed on a malformed manifest line. Run the
# workflow's own sha256sum flags against a fixture whose second hash is
# truncated; without --strict, sha256sum only warns and exits 0.
flag_match = re.search(r"sha256sum\s+((?:--\w+\s+)*)-c", sync)
flags = flag_match.group(1).split() if flag_match else []
with tempfile.TemporaryDirectory(prefix="cascade-workflow-pins-") as tmp:
    coll = Path(tmp) / "coll"
    coll.mkdir()
    (coll / "a-1.tar.gz").write_text("x")
    (coll / "b-2.tar.gz").write_text("y")
    bad_manifest = Path(tmp) / "collections.sha256"
    try:
        good = subprocess.run(
            ["sha256sum", "a-1.tar.gz"], cwd=coll, capture_output=True, text=True
        ).stdout
        bad_manifest.write_text(good + "abc123  b-2.tar.gz\n")
        proc = subprocess.run(
            ["sha256sum", *flags, "-c", str(bad_manifest)],
            cwd=coll,
            capture_output=True,
            text=True,
        )
        check(
            "galaxy-digest-check-fails-closed",
            proc.returncode != 0,
            f"flags={flags} exit={proc.returncode}",
        )
    except FileNotFoundError:
        check("galaxy-digest-check-fails-closed", False, "sha256sum not on PATH")

# wasm-pack: fixed version single-sourced in an env var, asserted after
# install, no curl|sh installer.
check("wasm-pack-fixed-version", web.count("0.13.1") == 1 and 'WASM_PACK_VERSION: "0.13.1"' in web)
check(
    "wasm-pack-install-and-assert",
    'cargo install wasm-pack --locked --version "$WASM_PACK_VERSION"' in web
    and '"wasm-pack $WASM_PACK_VERSION"' in web,
)
check("wasm-pack-no-curl-sh", "init.sh" not in web)

# cargo-ndk: fixed version in release and CI android workflows, single
# literal per file, asserted after install.
for label, body in (("release", rel_android), ("ci", ci_android)):
    check(
        f"cargo-ndk-{label}-fixed-version",
        body.count("4.1.2") == 1 and 'CARGO_NDK_VERSION: "4.1.2"' in body,
    )
    check(
        f"cargo-ndk-{label}-install-and-assert",
        'cargo install cargo-ndk --locked --version "$CARGO_NDK_VERSION"' in body
        and '"cargo-ndk $CARGO_NDK_VERSION"' in body,
    )
check(
    "cargo-ndk-ci-no-bare",
    not re.search(r"cargo install cargo-ndk --locked\s*$", ci_android, re.M),
)

# SignPath: full 40-hex SHA, not a tag.
m = re.search(r"signpath/github-action-submit-signing-request@(\S+)", rel_win)
ref = m.group(1) if m else ""
check("signpath-sha-pinned", bool(re.fullmatch(r"[0-9a-f]{40}", ref)), ref)
check("signpath-sha-is-v1.3", ref == "ced31329c0317e779dad2eec2a7c3bb46ea1343e", ref)

print(f"gaps={len(gaps)}")
sys.exit(1 if gaps else 0)
