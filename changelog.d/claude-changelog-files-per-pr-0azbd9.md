### Changed: each pull request writes its own changelog file

- **A pull request writes its entries in `changelog.d/<branch>.md`, and only a
  release changes `CHANGELOG.md`.** `python3 scripts/changelog.py release
  <version>` joins the files under the heading of the version, and
  `scripts/check.sh lint` fails on any other edit of `CHANGELOG.md`. See
  `CONTRIBUTING.md`.
