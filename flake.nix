{
  description = "Prodrome — a temporal, content-addressed event database with fulfillment-priority semantics";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    crane.url = "github:ipetkov/crane";
    # GHC for wasm32-wasi, for `prodrome-conformance-wasm` alone. The revision
    # is the newest whose GHC 9.12 has the Unicode 16.0.0 data that SPEC
    # section 2 fixes: later ones have 17.0.0, and the vector check refuses it.
    ghc-wasm-meta = {
      url = "git+https://gitlab.haskell.org/haskell-wasm/ghc-wasm-meta.git?rev=cacae474e4abb8b41effa5e3170734d53c811954";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, flake-utils, crane, ghc-wasm-meta }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        inherit (nixpkgs) lib;
        pkgs = import nixpkgs { inherit system; };

        # THE VERSION IS READ, NEVER TYPED TWICE. Two places to write a version
        # is one place to forget it, so this comes out of the workspace
        # manifest — the one file cargo also reads it from.
        version =
          let
            line = lib.findFirst (lib.hasPrefix "version = ")
              (throw "flake.nix: no version line in Cargo.toml")
              (lib.splitString "\n" (builtins.readFile ./Cargo.toml));
          in
          lib.removeSuffix "\"" (lib.removePrefix "version = \"" line);

        craneLib = crane.mkLib pkgs;

        # Panic messages carry the path of the source they come from. Crane
        # vendors crates into the store, so without this every artefact would
        # name the vendored sources — bytes in the wasm, and all of them in
        # its closure — where nixpkgs' vendoring left `/build/…`.
        remapVendorDir = ''
          for registry in "$cargoVendorDir"/*/; do
            export CARGO_BUILD_RUSTFLAGS="--remap-path-prefix=''${registry%/}=/build/cargo-vendor-dir"
          done
        '';

        # WHAT A BUILD IS ALLOWED TO SEE. Narrowed with `fileset` rather than
        # handed `./.`, so an edit to a file that no build reads does not
        # change a derivation's hash, and narrowed per derivation, so each
        # rebuilds only for its own
        # crates. Every member's manifest is always in: cargo loads the whole
        # workspace to build any part of it. `conformance/` is in the
        # workspace check because the tests read those vectors: a check that
        # cannot reach its evidence is a check that passes for the wrong
        # reason. For the same reason the workspace check holds
        # `docs/guide-a-store-you-can-share-later.md`: `cli/tests/guide.rs`
        # runs its commands, and `prodrome-core`'s documentation tests run
        # its Rust samples. It holds `docs/kernel.md` too: `prodrome-term`'s
        # documentation tests run its Rust example. It holds `docs/UPGRADING.md` too: `cli/tests/upgrading.rs`
        # runs its commands. It holds `docs/guide.md` too: `prodrome-core`'s
        # documentation tests run its Rust samples. It holds `docs/book` too: `cli/tests/book.rs` runs
        # its commands and compares its curves. It holds `README.md` too: `prodrome-core`'s
        # documentation tests run its Rust example, so a README edit rebuilds
        # the workspace check. It also holds `.github/scripts/verify-roadmap.sh`:
        # `cli/tests/roadmap_check.rs` runs the script over fixture stores.
        # The roadmap is not in any of them: it lives on the
        # `roadmap-data` branch, DATA the binary reads and not source the
        # binary is built from, so a todo appended to it rebuilds nothing,
        # and CI runs `prodrome verify` against that branch's checkout.
        rustSrc = paths: lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions ([
            ./Cargo.toml
            ./Cargo.lock
            ./cli/Cargo.toml
            ./core/Cargo.toml
            ./dag/Cargo.toml
            ./data/Cargo.toml
            ./declared/Cargo.toml
            ./digest/Cargo.toml
            ./memo/Cargo.toml
            ./nest/Cargo.toml
            ./slot/Cargo.toml
            ./store/Cargo.toml
            ./tags/Cargo.toml
            ./term/Cargo.toml
            ./fpl/Cargo.toml
            ./todo/Cargo.toml
            ./reading/Cargo.toml
            ./wire/Cargo.toml
            ./derive/Cargo.toml
            ./json/Cargo.toml
            ./github/Cargo.toml
            ./wasm/Cargo.toml
            ./wasm/exports/Cargo.toml
          ] ++ paths);
        };

        common = {
          inherit version;
          cargoVendorDir = craneLib.vendorCargoDeps { cargoLock = ./Cargo.lock; };
          preBuild = remapVendorDir;
          strictDeps = true;
          # No debuginfo in the dev and test profiles: no check runs a
          # debugger or prints a backtrace, and a panic names its line
          # without it. Here, so that the deps are built to match.
          CARGO_PROFILE_DEV_DEBUG = "0";
        };

        # THE DEPENDENCY TREE, BUILT ONCE. `buildDepsOnly` compiles it against
        # a dummy of the workspace made from the manifests alone, so this
        # rebuilds when Cargo.toml or Cargo.lock does and never for a `.rs`
        # edit. Everything native below starts from its target directory.
        cargoArtifacts = craneLib.buildDepsOnly (common // {
          pname = "prodrome";
          src = rustSrc [ ./cli ./core ./dag ./data ./declared ./derive ./digest ./json ./memo ./nest ./slot ./store ./tags ./term ./fpl ./todo ./reading ./wire ./github ./wasm ];
          doCheck = false;
          # One cargo invocation per consumer below: features unify across
          # the packages an invocation selects, so each needs its own build.
          buildPhaseCargoCommand = ''
            cargo check --locked --workspace --all-targets
            cargo test --locked --workspace --no-run
            cargo build --release --locked -p prodrome-cli
            cargo build --release --locked -p prodrome-github
          '';
        });

        # THE CORE, FOR THE BROWSER (`nix build .#prodrome-wasm`).
        #
        # `wasm/` compiled to WebAssembly, so a tab runs the same evaluator a
        # server does instead of a second reading of the same spec. Built
        # purely: the dependencies are vendored from `Cargo.lock`, nothing here
        # reaches the network, and the output is the two glues (`web/` for a
        # bundler, `nodejs/` for a script) beside the one `.wasm` each.
        #
        # THE wasm32 TARGET COMES FROM NIXPKGS. `rustc --print target-list` has
        # wasm32-unknown-unknown and `$(rustc --print sysroot)/lib/rustlib/`
        # carries its std, so there is no rust-overlay and no fenix input to
        # keep in step — one fewer flake input for a toolchain the pinned
        # nixpkgs already ships. `lld` is on the PATH because that rustc links
        # wasm with the system one rather than a bundled rust-lld.
        #
        # THE TWO wasm-bindgen HALVES ARE PINNED TOGETHER. The crate is
        # `=0.2.127` in wasm/Cargo.toml and the generator is
        # `wasm-bindgen-cli_0_2_127` here — they negotiate over a schema
        # version compiled into both, so a drift is a loud failure at bindgen
        # time, and pinning only one of them would make that failure a
        # `nix flake update` away.
        wasmArgs = profile: common // {
          src = rustSrc [ ./core/src ./dag/src ./data/src ./declared/src ./digest/src ./memo/src ./nest/src ./slot/src ./store/src ./tags/src ./term/src ./fpl/src ./todo/src ./reading/src ./wire/src ./derive/src ./json/src ./wasm/src ./wasm/exports/src ];
          nativeBuildInputs = [ pkgs.lld ];
          doCheck = false;
          buildPhaseCargoCommand = ''
            cargo build --offline --frozen \
              --profile ${profile} --target wasm32-unknown-unknown -p prodrome-wasm
          '';
        };

        bindgen = pkgs.wasm-bindgen-cli_0_2_127;

        prodrome-wasm =
          let
            wasmArgs' = wasmArgs "wasm-release";
          in
          craneLib.mkCargoDerivation (wasmArgs' // {
            pname = "prodrome-wasm";
            cargoArtifacts = craneLib.buildDepsOnly (wasmArgs' // { pname = "prodrome-wasm"; });

            nativeBuildInputs = [
              pkgs.lld
              bindgen
              pkgs.binaryen # wasm-opt: -Os over what bindgen emits
            ];

            doInstallCargoArtifacts = false;

            # One glue per host. `web/` is the ES module an application imports
            # at runtime; `nodejs/` is a CommonJS glue that reads the file off
            # disk, which is what lets a test run the SAME module the browser
            # does under node.
            installPhaseCommand = ''
                wasm=target/wasm32-unknown-unknown/wasm-release/prodrome_wasm.wasm
                # The proposals rustc's wasm32-unknown-unknown baseline already
                # emits. wasm-opt's own default is an older baseline, so it
                # REFUSES a module using bulk memory rather than quietly
                # dropping it — named here so the set is a decision and not a
                # flag copied off an error message.
                features="--enable-bulk-memory --enable-bulk-memory-opt --enable-sign-ext"
                features="$features --enable-nontrapping-float-to-int --enable-mutable-globals"
                features="$features --enable-multivalue --enable-reference-types"
                for target in web nodejs; do
                  wasm-bindgen --target "$target" --out-dir "$out/$target" --out-name prodrome "$wasm"
                  # shellcheck disable=SC2086
                  wasm-opt -Os $features -o "$out/$target/prodrome_bg.wasm" "$out/$target/prodrome_bg.wasm"
                done
                echo "prodrome.wasm: $(stat -c %s "$out/web/prodrome_bg.wasm") bytes"
            '';

            meta = {
              description = "The Prodrome's core as WebAssembly, with the JS glue a page loads";
              license = with lib.licenses; [ mit asl20 ];
            };
          });

        # THE CORE FOR THE BROWSER, AS A CHECK: that it compiles for wasm32
        # and that bindgen makes both glues of it, in the dev profile, with no
        # wasm-opt. Fat LTO and one codegen unit buy the published module its
        # size and cost the check most of its time; they are the published
        # package's concern, and `nix build .#prodrome-wasm` builds that. No wasm32 artefact is
        # shared with `prodrome-wasm`: cargo keeps each profile's apart.
        prodrome-wasm-check = craneLib.mkCargoDerivation (wasmArgs "dev" // {
          pname = "prodrome-wasm-check";
          cargoArtifacts = craneLib.buildDepsOnly (wasmArgs "dev" // { pname = "prodrome-wasm-check"; });
          nativeBuildInputs = [ pkgs.lld bindgen ];
          doInstallCargoArtifacts = false;
          installPhaseCommand = ''
            for target in web nodejs; do
              wasm-bindgen --target "$target" --out-dir "$out/$target" --out-name prodrome \
                target/wasm32-unknown-unknown/debug/prodrome_wasm.wasm
            done
          '';
        });

        # THE CORE AND THE CLI IN RELEASE, COMPILED ONCE. `prodrome-github`
        # links the same two crates with the same features, so both packages
        # start from this target directory: the CLI's binary is already built
        # and the mirror compiles only its own crate.
        cliArtifacts = craneLib.cargoBuild (common // {
          pname = "prodrome-cli";
          src = rustSrc [ ./core/src ./dag/src ./data/src ./declared/src ./digest/src ./memo/src ./nest/src ./slot/src ./store/src ./tags/src ./term/src ./fpl/src ./todo/src ./reading/src ./wire/src ./derive/src ./json/src ./cli/src ];
          inherit cargoArtifacts;
          cargoExtraArgs = "--locked -p prodrome-cli";
          doCheck = false;
        });

        # THE BINARY (`nix build .#prodrome-cli`): what CI points at the
        # roadmap. Its tests ran in `prodrome-workspace`, not again here.
        prodrome-cli = craneLib.buildPackage (common // {
          pname = "prodrome-cli";
          src = rustSrc [ ./core/src ./dag/src ./data/src ./declared/src ./digest/src ./memo/src ./nest/src ./slot/src ./store/src ./tags/src ./term/src ./fpl/src ./todo/src ./reading/src ./wire/src ./derive/src ./json/src ./cli/src ];
          cargoArtifacts = cliArtifacts;
          cargoExtraArgs = "--locked -p prodrome-cli";
          doCheck = false;
          meta = {
            description = "A command line over a Prodrome store";
            license = with lib.licenses; [ mit asl20 ];
            mainProgram = "prodrome";
          };
        });

        # THE GITHUB MIRROR (`nix build .#prodrome-github`), an integration kept
        # apart from the core and its CLI. Its fixture tests and laws ran in
        # `prodrome-workspace`.
        prodrome-github = craneLib.buildPackage (common // {
          pname = "prodrome-github";
          src = rustSrc [ ./core/src ./dag/src ./data/src ./declared/src ./digest/src ./memo/src ./nest/src ./slot/src ./store/src ./tags/src ./term/src ./fpl/src ./todo/src ./reading/src ./wire/src ./derive/src ./json/src ./cli/src ./github/src ];
          cargoArtifacts = cliArtifacts;
          cargoExtraArgs = "--locked -p prodrome-github";
          doCheck = false;
          meta = {
            description = "Mirror GitHub issues into a Prodrome store";
            license = with lib.licenses; [ mit asl20 ];
            mainProgram = "prodrome-github";
          };
        });

        # THE CATALOGUE (`nix build .#catalogue`): the list of the public
        # items of the libraries, computed from their sources. `$out` is the
        # file itself. The generator fails when the text passes its limit.
        catalogue = pkgs.runCommand "prodrome-catalogue" {
          nativeBuildInputs = [ pkgs.python3 ];
          src = rustSrc [ ./core/src ./dag/src ./data/src ./declared/src ./digest/src ./memo/src ./nest/src ./slot/src ./store/src ./tags/src ./term/src ./fpl/src ./todo/src ./reading/src ./wire/src ./derive/src ./json/src ./scripts/catalogue.py ./scripts/rust_items.py ];
        } ''
          cd $src
          python3 scripts/catalogue.py > $out
        '';

        # The Rust tests read every file of `conformance/` but the Haskell
        # program, so an edit to that program does not rebuild them.
        vectors = lib.fileset.difference ./conformance ./conformance/haskell;

        # THE SECOND IMPLEMENTATION (`nix build .#prodrome-conformance`), as
        # conformance/haskell/README.md describes. The compiler is GHC 9.12,
        # because its `base` has the Unicode 16.0.0 data that SPEC section 2
        # fixes. It is a package and not a check: its own CI job builds it, so
        # it does not slow `nix flake check`.
        haskell = pkgs.haskell.packages.ghc912;
        prodrome-conformance = haskell.mkDerivation {
          pname = "prodrome-conformance";
          version = "0";
          src = ./conformance/haskell;
          isLibrary = false;
          isExecutable = true;
          executableHaskellDepends = with haskell; [ QuickCheck base bytestring containers cryptohash-sha256 cryptohash-sha512 directory filepath generics-sop process recursion-schemes sop-core text transformers ];
          license = with lib.licenses; [ mit asl20 ];
        };
      in
      {
        packages = {
          inherit prodrome-cli prodrome-github prodrome-wasm catalogue prodrome-conformance;
          default = prodrome-cli;
        };

        # THE MEASUREMENT OF THE TWO IMPLEMENTATIONS, native and as
        # WebAssembly (conformance/haskell/README.md). It is in
        # `legacyPackages`, which `nix build .#…` resolves and `nix flake check`
        # does not build or evaluate, so no CI job fetches its toolchain.
        legacyPackages.prodrome-conformance-wasm = import ./conformance/haskell/measure/package.nix {
          inherit pkgs lib system ghc-wasm-meta haskell craneLib rustSrc cargoArtifacts prodrome-wasm vectors;
          rustCommon = common;
        };

        checks = {
          # A CHECK IS A VERDICT, NOT AN ARTEFACT — hence `touch $out`. What
          # `nix develop -c cargo …` runs by hand, in one target directory:
          # every crate's suites — SPEC §9 against `conformance/*.json` and
          # the laws over generated logs and DAGs — and clippy at `-D
          # warnings` over `--all-targets`, which is the tests too. The dev
          # profile: it compiles the suites in a fraction of release's time,
          # and they run no slower.
          prodrome-workspace = craneLib.mkCargoDerivation (common // {
            pname = "prodrome-workspace";
            src = rustSrc [ ./cli ./core ./dag ./data ./declared ./derive ./digest ./json ./memo ./nest ./slot ./store ./tags ./term ./fpl ./todo ./reading ./wire ./github ./wasm vectors ./README.md ./docs/guide-a-store-you-can-share-later.md ./docs/guide.md ./docs/kernel.md ./docs/UPGRADING.md ./docs/book ./.github/scripts/verify-roadmap.sh ];
            inherit cargoArtifacts;
            nativeBuildInputs = [ pkgs.rustfmt pkgs.clippy ];
            buildPhaseCargoCommand = ''
              cargo fmt --all --check
              cargo clippy --locked --workspace --all-targets -- -D warnings
              cargo test --locked --workspace
            '';
            doInstallCargoArtifacts = false;
            installPhaseCommand = "touch $out";
          });
          # The wasm as a check is the cheap wasm build: the published module
          # differs only in the profile and in wasm-opt.
          prodrome-wasm = prodrome-wasm-check;
          inherit prodrome-cli prodrome-github;
          # The catalogue is built here too, so that a source that the
          # generator cannot read, or a broken rule, fails the check.
          prodrome-catalogue = catalogue;
        };

        # `nix develop` — the toolchain the checks above use, plus the editor's
        # server. `lld` is what the wasm32 target links with: nixpkgs' rustc
        # carries that target's std but expects the linker on PATH rather than
        # bundling rust-lld, and without it a wasm build stops at
        # "linker `lld` not found".
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc rustfmt clippy lld rust-analyzer ];
          RUST_BACKTRACE = "1";
        };
      });
}
