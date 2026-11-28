#!/bin/sh
set -eu

fail() {
    printf 'dqf-cv installer: %s\n' "$*" >&2
    exit 1
}

cleanup() {
    if [ -n "$staged" ]; then rm -f -- "$staged"; fi
    rm -rf -- "$workdir"
}

download() {
    curl --disable --fail --silent --show-error --location --output "$2" -- "$1"
}

select_checksum() {
    awk -v target="$target" -v version="$version" '
        BEGIN {
            prefix = "dqf-cv-"
            suffix = "-" target ".tar.gz"
        }
        NF == 2 && length($1) == 64 && $1 ~ /^[[:xdigit:]]+$/ &&
            $2 ~ /^dqf-cv-v[A-Za-z0-9._-]+$/ &&
            substr($2, length($2) - length(suffix) + 1) == suffix {
            tag = substr($2, length(prefix) + 1, length($2) - length(prefix) - length(suffix))
            if (version == "latest" || version == tag) {
                count++
                record = $1 "  " $2
            }
        }
        END {
            if (count != 1) exit 1
            print record
        }
    ' "$workdir/SHA256SUMS.txt"
}

main() {
    repo=${DQF_CV_REPO:-diegoquinfa/dqf-cv}
    version=${DQF_CV_VERSION:-latest}
    install_dir=${DQF_CV_INSTALL_DIR:-}
    mirror=${DQF_CV_BASE_URL:-}

    if [ -z "$install_dir" ]; then
        [ -n "${HOME:-}" ] || fail 'set DQF_CV_INSTALL_DIR or HOME to choose an install directory'
        install_dir=${HOME}/.local/bin
    fi

    [ "$(uname -s)" = Linux ] || fail 'only Linux is supported'
    case "$(uname -m)" in
        x86_64) target=x86_64-unknown-linux-musl ;;
        aarch64) target=aarch64-unknown-linux-musl ;;
        *) fail 'only x86_64 and aarch64 are supported' ;;
    esac
    case "$version" in
        *[!A-Za-z0-9._-]*) fail 'invalid release tag' ;;
        latest|v*.*.*) ;;
        *) fail 'set DQF_CV_VERSION to latest or a v-prefixed release tag' ;;
    esac
    case "$install_dir" in
        /*) ;;
        *) install_dir=./$install_dir ;;
    esac

    staged=
    workdir=$(mktemp -d)
    trap cleanup EXIT
    trap 'exit 1' HUP INT TERM

    releases=https://github.com/$repo/releases
    if [ -n "$mirror" ]; then
        base=${mirror%/}
    elif [ -n "${GITHUB_TOKEN:-}" ]; then
        command -v gh >/dev/null 2>&1 || fail 'GitHub CLI (gh) is required for private releases'
        set --
        if [ "$version" != latest ]; then set -- "$version"; fi
        GH_HOST=github.com GH_TOKEN="$GITHUB_TOKEN" GH_PROMPT_DISABLED=1 \
            gh release download "$@" --repo "github.com/$repo" --dir "$workdir" \
            --pattern SHA256SUMS.txt --pattern "dqf-cv-*-$target.tar.gz" ||
            fail 'could not download private release assets'
        base=
    elif [ "$version" = latest ]; then
        base=$releases/latest/download
    else
        base=$releases/download/$version
    fi

    if [ -n "$base" ]; then
        download "$base/SHA256SUMS.txt" "$workdir/SHA256SUMS.txt" ||
            fail 'could not download SHA256SUMS.txt'
    fi
    checksum=$(select_checksum) || fail "expected one checksum for $version on $target"
    asset=${checksum##* }
    if [ -z "$mirror" ] && [ -n "$base" ] && [ "$version" = latest ]; then
        # Pin the archive to the release that supplied the checksum.
        tag=${asset#dqf-cv-}
        tag=${tag%-$target.tar.gz}
        base=$releases/download/$tag
    fi
    if [ -n "$base" ]; then
        download "$base/$asset" "$workdir/$asset" || fail "could not download $asset"
    fi
    (cd "$workdir" && printf '%s\n' "$checksum" | sha256sum -c - >/dev/null) ||
        fail "checksum verification failed for $asset"

    # Stream only the expected member to a file we control, never extract archive paths.
    tar -xOzf "$workdir/$asset" --no-recursion -- dqf-cv > "$workdir/dqf-cv" ||
        fail 'could not extract dqf-cv'
    mkdir -p -- "$install_dir"
    staged=$(mktemp "$install_dir/.dqf-cv.XXXXXXXX")
    cat "$workdir/dqf-cv" > "$staged"
    chmod 0755 "$staged"
    installed_version=$(unset GITHUB_TOKEN GH_TOKEN; "$staged" --version) ||
        fail 'downloaded binary failed its version check'
    [ -n "$installed_version" ] || fail 'downloaded binary did not report a version'
    mv -fT -- "$staged" "$install_dir/dqf-cv"
    staged=
    printf 'Installed %s at %s\n' "$installed_version" "$install_dir/dqf-cv"
}

main "$@"
