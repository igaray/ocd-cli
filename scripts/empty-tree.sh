#!/usr/bin/env bash
# Run from the directory to mirror: empty-tree.sh OUTPUT_DIRECTORY
# Copy names only. Symlinks and other non-directories become empty files.
set -euo pipefail
unset GLOBIGNORE
shopt -s dotglob nullglob

if [[ $# != 1 || -z ${1:-} ]]; then
    printf 'Usage: %s OUTPUT_DIRECTORY\n' "$0" >&2
    exit 2
fi

output=$1
[[ $output == /* ]] || output=./$output
mkdir -p "$output"
entries=("$output"/*)
if [[ ! -r $output || ! -x $output || ${#entries[@]} != 0 || $output -ef . ]]; then
    printf 'Use a new or empty output directory distinct from the source: %s\n' "$output" >&2
    exit 1
fi

mirror() {
    local source=$1 destination=$2 entry target
    if [[ ! -r $source || ! -x $source ]]; then
        printf 'Cannot list directory: %s\n' "$source" >&2
        exit 1
    fi

    for entry in "$source"/*; do
        target=$destination/${entry##*/}
        if [[ -d $entry && ! -L $entry ]]; then
            # The caller may have chosen an output directory inside the tree.
            [[ $entry -ef $output ]] && continue
            mkdir "$target"
            mirror "$entry" "$target"
        else
            touch "$target"
        fi
    done
}

mirror . "$output"
