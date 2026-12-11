#!/usr/bin/env bash
# The figures of section 10 of `docs/design-table-store.md`: a store of
# files kept in git, at a given size, with `objects/` flat or fanned out.
# Run BY HAND, with the example built in release:
#
#   cargo build --release --example store_doors -p prodrome-core
#   core/examples/store_scale.sh flat 100000 /scratch/flat-100k
#   core/examples/store_scale.sh fan  100000 /scratch/fan-100k
#
# The arguments are the layout (`flat` or `fan`), the number of objects, and
# a directory that does not exist yet. The script lays out the store with
# `store_doors gen`, and in the `fan` layout it moves each file into the
# subdirectory of the first two hex digits of its name
# (`objects/ab/<name>.py`). It commits the store in git, and it prints one
# line of medians of 5 runs, in milliseconds, with the page cache warm. It
# removes nothing: delete the directory by hand when you no longer need it.
#
# The library reads only a flat store. So the script runs the library's
# first read and its `Doors::Alone` append on the `flat` layout alone.
set -euo pipefail

layout=${1:?usage: store_scale.sh flat|fan <objects> <new directory>}
objects=${2:?usage: store_scale.sh flat|fan <objects> <new directory>}
dir=${3:?usage: store_scale.sh flat|fan <objects> <new directory>}
runs=5

case "$layout" in
flat | fan) ;;
*)
    echo "the layout is flat or fan" >&2
    exit 2
    ;;
esac

root=$(cd "$(dirname "$0")/../.." && pwd)
doors=$root/target/release/examples/store_doors
[ -x "$doors" ] || {
    echo "build the example first: cargo build --release --example store_doors -p prodrome-core" >&2
    exit 2
}
[ ! -e "$dir" ] || {
    echo "$dir exists: give a new directory" >&2
    exit 2
}

# The median of the numbers on the lines of the input.
median() { sort -g | awk '{ v[NR] = $1 } END { print v[int((NR + 1) / 2)] }'; }

# The milliseconds that the command given as arguments takes.
millis() {
    local start end
    start=$(date +%s%N)
    "$@" >/dev/null
    end=$(date +%s%N)
    echo $(((end - start) / 1000000))
}

# The median milliseconds of $runs runs of the command given as arguments.
repeat() {
    local run
    for run in $(seq "$runs"); do millis "$@"; done | median
}

# A git command in the repository, with a neutral author.
git_in() { git -C "$dir" -c user.name=ada -c user.email=ada@example.invalid "$@"; }

"$doors" gen "$dir" "$objects" >/dev/null
if [ "$layout" = fan ]; then
    cd "$dir/objects"
    for high in 0 1 2 3 4 5 6 7 8 9 a b c d e f; do
        for low in 0 1 2 3 4 5 6 7 8 9 a b c d e f; do
            prefix=$high$low
            mkdir "$prefix"
            # The glob can match nothing at a small size.
            for file in "$prefix"*.py; do
                if [ -e "$file" ]; then mv "$file" "$prefix/"; fi
            done
        done
    done
    cd "$root"
fi
sync

git -C "$dir" init --quiet
git_in config gc.auto 0
git_in add -A
git_in commit --quiet -m "the store"
git_in gc --quiet
sync

objects_du=$(du -sk "$dir/objects" | cut -f1)
git_du=$(du -sk "$dir/.git" | cut -f1)

list=$(for _ in $(seq "$runs"); do "$doors" list "$dir" | cut -d' ' -f1; done | median)
status=$(repeat git -C "$dir" status --porcelain)

# The library reads a store whose files are all objects, so this runs before
# the commits below add files that are not.
first_read=-
first_append=-
if [ "$layout" = flat ]; then
    results=$(for _ in $(seq "$runs"); do "$doors" first "$dir" alone; done)
    first_read=$(printf '%s\n' "$results" | cut -d' ' -f1 | median)
    first_append=$(printf '%s\n' "$results" | cut -d' ' -f2 | median)
fi

# One new object for each run: a file of the mean print size, named by the
# hash of its bytes.
commits=()
tree_bytes=0
for run in $(seq "$runs"); do
    body=$(head -c 354 /dev/urandom | base64 -w0)
    name=$(printf '%s' "$body" | sha256sum | cut -d' ' -f1)
    if [ "$layout" = fan ]; then
        mkdir -p "$dir/objects/${name:0:2}"
        file=objects/${name:0:2}/$name.py
    else
        file=objects/$name.py
    fi
    printf '%s\n' "$body" >"$dir/$file"
    start=$(date +%s%N)
    git_in add "$file"
    git_in commit --quiet -m "one object"
    end=$(date +%s%N)
    commits+=($(((end - start) / 1000000)))
    # The trees that this commit wrote: the root tree, and each tree on the
    # path of the file. The sizes are those of `git cat-file -s`.
    tree_bytes=$(git_in cat-file -s 'HEAD^{tree}')
    for tree in $(git_in diff-tree -r -t --no-commit-id HEAD~1 HEAD | awk '$2 == "040000" { print $4 }'); do
        tree_bytes=$((tree_bytes + $(git_in cat-file -s "$tree")))
    done
done
commit=$(printf '%s\n' "${commits[@]}" | median)

echo "layout=$layout objects=$objects commit_ms=$commit tree_bytes=$tree_bytes" \
    "objects_du_kib=$objects_du git_du_kib=$git_du list_ms=$list status_ms=$status" \
    "first_read_ms=$first_read first_append_ms=$first_append"
