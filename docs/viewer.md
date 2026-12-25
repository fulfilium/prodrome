# The viewer: Prodrome in the browser

The site <https://fulfilium.github.io/prodrome/> shows this crate's
[roadmap](roadmap.md), and any public store whose address is in the page's
own address. The page is the Prosopon store viewer, a program of the
repository `fulfilium/prosopon`. The page downloads the objects of a store,
checks each one against its name, and computes each item's current value in
the browser, with the Prodrome core compiled to WebAssembly. No server
computes anything. For how the viewer works, see the documentation of
Prosopon.

This repository holds no viewer code. It holds the store, the command
`prodrome manifest` that writes the listing the viewer needs, and the
workflow that publishes the site.

## Show your own store

Write a link to the viewer with your store's address after `#/?`: either
`gh:owner/repository[@branch][/directory]` for a store in a public
repository on GitHub, or the URL under which `objects/` lies, on a host that
sends `Access-Control-Allow-Origin`. Separate several stores with `&`. For
example:

```
https://fulfilium.github.io/prodrome/#/?gh:owner/repository@roadmap-data/roadmap
```

[`design-viewer-stores.md`](design-viewer-stores.md), section 1, describes
the grammar of the address. The published viewer differs from that grammar.
For example, it has no `#/in/<label>` route, and it accepts plain `http` from
this machine. After the stores, a link can end with `&+<genesis>/<id>`, which
names the group under which the list is priced.

## The listing of a store

The page needs the names of the store's objects. It reads them from
`index.json` beside `objects/`, a JSON array of the names. For a store on
GitHub with no `index.json`, the page asks GitHub's API for a listing.
GitHub allows a visitor who is not signed in a small number of these
listings an hour. To avoid the limit, publish an `index.json`. The command
`prodrome manifest` writes the file in the store's directory, with the
names of all objects, sorted:

```console
$ prodrome manifest --store roadmap
index.json: 276 names
```

Commit `index.json` beside `objects/`, and run the command again after each
change to the store. A name that the file lacks is an object that the page
does not show. When the store has an `index.json`, `prodrome verify`
reports each object that the file does not list (`unlisted`), and each name
that the file lists and the store does not hold (`unheld`). A store with no
`index.json` verifies as before.

## GitHub Pages

The workflow `.github/workflows/pages.yml` builds the viewer from Prosopon at
one revision, which the workflow names by its full hash. It copies the
objects of the `roadmap-data` branch beside the page, and writes
`index.json` with `prodrome manifest`. It runs `prodrome verify` on the store
before it publishes. It runs on every push to `main`, and after every push
to `roadmap-data` that passes `verify`. To publish a newer viewer, change
the hash in the workflow.

To make the same site on your machine, run these commands with a checkout
of `roadmap-data`:

```console
$ nix build github:fulfilium/prosopon/<revision>#prosopon-viewer -o result-viewer
$ nix build .#prodrome-cli -o result-cli
$ git worktree add ../roadmap-data roadmap-data
$ sh .github/scripts/assemble-site.sh result-viewer ../roadmap-data/roadmap site result-cli/bin/prodrome
$ python3 -m http.server -d site 8000     # then open http://localhost:8000/
```

Use the hash that `pages.yml` names for `<revision>`. The script works on
any store, so you can use the same commands to show your own store.

## The core does not depend on the viewer

`core/` and `cli/` do not depend on the viewer, and no code in them assumes
that the text in a store is in a markup language. The commands `list` and
`show` print plain text.
