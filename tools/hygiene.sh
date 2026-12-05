#!/bin/sh
# tools/hygiene.local lists sibling names as one extended regular expression per line.
# Blank lines and lines starting with # are ignored.
set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo_root"

local_paths='/(Users|home|Documents|workspace|Projects|repos)/|~/|(^|[^[:alnum:]])[A-Za-z]:[\\/]'
forbidden_paths="$local_paths"'|\.\./\.\.'
failed=0
sibling_pattern=
if [ -f tools/hygiene.local ]; then
    sibling_pattern=$(grep -vE '^(#|[[:space:]]*$)' tools/hygiene.local | paste -sd'|' -)
else
    echo "hygiene: no tools/hygiene.local; the sibling scan is skipped" >&2
fi
# T25 exempts a whole import line. The suite test resolves its specifier.
identifier='[[:alpha:]_$][[:alnum:]_$]*'
space='[[:space:]]*'
bindings="(\{[[:alnum:]_$,[:space:]]*\}|\*${space}as[[:space:]]+${identifier})"
clause="(${space}${bindings}|[[:space:]]+(type[[:space:]]+)?(${bindings}|${identifier}(${space},${space}${bindings})?))"
specifier="(\"\.\.?/[^\"]*\"|'\.\.?/[^']*')"
relative_import="^${space}import(${clause}${space}from)?${space}${specifier}${space};?${space}$"

file_list=$(mktemp "${TMPDIR:-/tmp}/subscript-typegpu-hygiene.XXXXXX")
trap 'rm -f "$file_list"' EXIT HUP INT TERM
git ls-files --cached --others --exclude-standard >"$file_list"
while IFS= read -r file; do
    case "$file" in
        tools/hygiene.sh|HANDOFF.md|REPORT.md|third_party/*|target/*)
            continue
            ;;
    esac

    mode=$(git ls-files -s -- "$file" | sed -n '1s/ .*//p')
    if [ "$mode" = "160000" ]; then
        continue
    fi
    if [ ! -f "$file" ]; then
        continue
    fi

    case "$file" in
        programs/*.typegpu.ts)
            echo "hygiene: generated support module exists: $file" >&2
            failed=1
            ;;
        programs/m[0-9][0-9]/*)
            if ! printf '%s\n' "$file" | grep -Eq '^programs/m[0-9]{2}/([a-z0-9-]+/)*[a-z0-9-]+(\.ts|\.[A-Za-z_][A-Za-z0-9_]*\.wgsl)$'; then
                echo "hygiene: invalid suite module: $file" >&2
                failed=1
            fi
            ;;
        programs/*.ts)
            if ! printf '%s\n' "$file" | grep -Eq '^programs/[abmx][0-9]{2}-[a-z0-9-]+\.ts$'; then
                echo "hygiene: invalid program or module name: $file" >&2
                failed=1
            fi
            ;;
    esac

    pattern=$forbidden_paths
    case "$file" in
        programs/*.ts|crates/harness/tests/fixtures/shared-library/*.ts)
            pattern=$local_paths
            if grep -Ev "$relative_import" "$file" | grep -Eq '\.\./\.\.'; then
                echo "hygiene: forbidden parent segments in $file" >&2
                failed=1
            fi
            ;;
    esac
    if grep -nE "$pattern" "$file"; then
        echo "hygiene: forbidden text in $file" >&2
        failed=1
    fi

    if [ -n "$sibling_pattern" ] && grep -nE -e "$sibling_pattern" "$file" >&2; then
        echo "hygiene: sibling reference in $file" >&2
        failed=1
    fi

    if grep -nE 'claude\.ai/code/' "$file"; then
        echo "hygiene: agent session link in $file" >&2
        failed=1
    fi

    case "$file" in
        crates/*|docs/*|examples/*|lib/*|tools/*|programs/*|README*)
            if grep -niE 'handoff|review round|proof of concept|as requested|the owner|slice [0-9]' "$file"; then
                echo "hygiene: review residue in $file" >&2
                failed=1
            fi
            case "$file" in
                docs/from-typegpu.md)
                    ;;
                *)
                    if grep -niE '(^|[^a-z])(sgpu|stgpu|tgpu)' "$file"; then
                        echo "hygiene: banned prefix in $file" >&2
                        failed=1
                    fi
                    ;;
            esac
            ;;
    esac
done <"$file_list"

commit_messages=$(mktemp "${TMPDIR:-/tmp}/subscript-typegpu-hygiene-log.XXXXXX")
trap 'rm -f "$file_list" "$commit_messages"' EXIT HUP INT TERM
git log --all --format='%h %B' >"$commit_messages"
if grep -nE "$forbidden_paths" "$commit_messages"; then
    echo "hygiene: forbidden text in a commit message" >&2
    failed=1
fi
if [ -n "$sibling_pattern" ] && grep -nE -e "$sibling_pattern" "$commit_messages" >&2; then
    echo "hygiene: sibling reference in a commit message" >&2
    failed=1
fi
if grep -nE 'Claude-Session:|claude\.ai/code/' "$commit_messages"; then
    echo "hygiene: agent session link in a commit message" >&2
    failed=1
fi

if find crates -name build.rs -type f -print | grep .; then
    echo "hygiene: build.rs exists" >&2
    failed=1
fi

if { grep -nH '^\[features\]' Cargo.toml || find crates -name Cargo.toml -type f -exec grep -nH '^\[features\]' {} +; }; then
    echo "hygiene: a features table exists" >&2
    failed=1
fi

for tests_dir in crates/*/tests; do
    if [ ! -d "$tests_dir" ]; then
        continue
    fi
    count=$(find "$tests_dir" -maxdepth 1 -name '*.rs' -type f | wc -l | tr -d ' ')
    if [ "$count" -gt 1 ]; then
        echo "hygiene: more than one Rust test file in $tests_dir" >&2
        failed=1
    fi
done

exit "$failed"
