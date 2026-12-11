#!/bin/sh
# Put a store's objects beside the viewer's app, making a site.
#
#   .github/scripts/assemble-site.sh APP STORE SITE PRODROME
#
# APP is the output of the Prosopon viewer's build (`prosopon-viewer`, see
# .github/workflows/pages.yml), STORE a Prodrome store (the
# `roadmap/` directory of the roadmap-data branch), SITE the directory to
# write, PRODROME the command line (`nix build .#prodrome-cli`'s
# `bin/prodrome`). The objects are copied as they are on disk — each file
# named by the hash of its bytes, so a cache can keep each one for ever —
# and `prodrome manifest` writes `index.json`, which lists
# their names. The Pages workflow runs exactly this.
set -eu

app=$1 store=$2 site=$3 prodrome=$4
[ -d "$store/objects" ] || { echo "$store has no objects/ directory" >&2; exit 1; }
rm -rf "$site"
mkdir -p "$site/objects"
cp -r "$app"/. "$site"/
chmod -R u+w "$site"
cp "$store"/objects/*.py "$site/objects/"
"$prodrome" manifest --store "$site" > /dev/null
# The command takes the store's lock, which leaves the lock file behind.
rm -f "$site/.lock"
touch "$site/.nojekyll"
echo "site: $(ls "$site/objects" | wc -l) objects"
