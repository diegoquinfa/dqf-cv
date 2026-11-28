#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
trap 'exit 1' HUP INT TERM

case "$(uname -m)" in
    x86_64) target=x86_64-unknown-linux-musl ;;
    aarch64) target=aarch64-unknown-linux-musl ;;
    *) echo 'Installer tests require a supported Linux architecture.' >&2; exit 1 ;;
esac

asset=dqf-cv-v1.2.3-$target.tar.gz
mirror=$scratch/mirror
bin=$scratch/bin
stage=$scratch/stage
mkdir -p "$mirror" "$stage"

make_archive() {
    printf '#!/bin/sh\n[ "$1" = --version ] || exit 2\nprintf "%%s\\n" "%s"\n' "$1" > "$stage/dqf-cv"
    tar -czf "$mirror/$asset" -C "$stage" dqf-cv
}

run_installer() {
    env -i PATH="$PATH" TMPDIR="$scratch" \
        DQF_CV_BASE_URL="file://$mirror" DQF_CV_INSTALL_DIR="$bin" \
        sh "$root/install.sh"
}

make_archive 'dqf-cv 1.2.3'
(cd "$mirror" && sha256sum "$asset" > SHA256SUMS.txt)

if env -i PATH="$PATH" TMPDIR="$scratch" DQF_CV_BASE_URL="file://$scratch/missing" \
    sh "$root/install.sh" > "$scratch/no-home.out" 2> "$scratch/no-home.err"; then
    echo 'FAIL: the installer accepted a missing HOME and install directory' >&2
    exit 1
fi
test ! -s "$scratch/no-home.out"
grep -F 'set DQF_CV_INSTALL_DIR or HOME' "$scratch/no-home.err" > /dev/null
echo 'PASS: missing HOME and install directory rejected before download'

env -i PATH="$PATH" TMPDIR="$scratch" HOME="$scratch/home" DQF_CV_BASE_URL="file://$mirror" \
    sh "$root/install.sh" > "$scratch/default.out"
default_bin=$scratch/home/.local/bin/dqf-cv
test -x "$default_bin"
test "$("$default_bin" --version)" = 'dqf-cv 1.2.3'
grep -F "$default_bin" "$scratch/default.out" > /dev/null
echo 'PASS: default install directory follows HOME'

run_installer > "$scratch/valid.out"
test -x "$bin/dqf-cv"
test "$("$bin/dqf-cv" --version)" = 'dqf-cv 1.2.3'
grep -F 'dqf-cv 1.2.3' "$scratch/valid.out" > /dev/null
echo 'PASS: valid archive installed and version verified'

make_archive 'dqf-cv 9.9.9'
if run_installer > "$scratch/invalid.out" 2> "$scratch/invalid.err"; then
    echo 'FAIL: a valid tarball with a mismatched checksum was accepted' >&2
    exit 1
fi
test ! -s "$scratch/invalid.out"
grep -iF 'checksum' "$scratch/invalid.err" > /dev/null
test "$("$bin/dqf-cv" --version)" = 'dqf-cv 1.2.3'
echo 'PASS: checksum mismatch rejected without replacing the installed binary'
