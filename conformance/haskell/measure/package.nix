# The measurement of the two implementations, native and as WebAssembly
# (`nix build .#prodrome-conformance-wasm`, then `./result/bin/measure`).
# `../README.md` describes it. The build compiles the vector check to
# WebAssembly and runs it over every vector.
{ pkgs
, lib
, system
, ghc-wasm-meta
, haskell
, craneLib
, rustCommon
, rustSrc
, cargoArtifacts
, prodrome-wasm
, vectors
}:

let
  # GHC 9.12 for wasm32-wasi. The revision of `ghc-wasm-meta` is pinned in
  # flake.nix: its GHC has the Unicode 16.0.0 data that SPEC section 2 fixes.
  wasmToolchain = ghc-wasm-meta.packages.${system}.all_9_12;

  # The sources of the dependencies that GHC does not ship, and of theirs.
  # Both builds compile them from these, so the native and the WebAssembly
  # programs have the same. A package that GHC ships is `null` in the set.
  libraries =
    let
      entry = p: { key = p.pname; package = p; };
      named = with haskell; [ cryptohash-sha256 cryptohash-sha512 generics-sop recursion-schemes sop-core QuickCheck random splitmix ];
    in
    map (e: e.package) (builtins.genericClosure {
      startSet = map entry named;
      operator = e: map entry (lib.filter (d: d != null) e.package.getCabalDeps.libraryHaskellDepends);
    });

  dependencies = pkgs.runCommand "prodrome-conformance-dependencies" { } ''
    mkdir $out
    for source in ${lib.concatMapStringsSep " " (p: "${p.src}") libraries}; do
      tar -xzf "$source" -C $out
    done
  '';

  haskellPrograms = pkgs.stdenv.mkDerivation {
    name = "prodrome-conformance-haskell-programs";
    src = lib.fileset.toSource {
      root = ../../..;
      fileset = lib.fileset.unions [ vectors ../../../wasm/conformance ../../../docs/book ../. ];
    };
    nativeBuildInputs = [ haskell.ghc pkgs.cabal-install ];
    dontConfigure = true;
    dontFixup = true;
    buildPhase = ''
      export HOME=$TMPDIR/home
      mkdir -p $HOME project/hs
      cp -r conformance/haskell/. project/hs/
      cp -r ${dependencies} project/deps
      chmod -R u+w project
      modules=$(cd project/hs/src && ls *.hs | sed 's/\.hs$//' | tr '\n' ' ')
      sed "s/@modules of src@/$modules/" project/hs/measure/stanzas.cabal >> project/hs/prodrome-conformance.cabal
      printf 'packages: hs deps/*/\nallow-newer: all\n' > project/cabal.project
      cd project

      # The native programs: the one that answers, and the same with profiling.
      mkdir -p $HOME/native
      touch $HOME/native/config
      CABAL_DIR=$HOME/native cabal build --offline --builddir=$TMPDIR/native prodrome-questions prodrome-again
      CABAL_DIR=$HOME/native cabal build --offline --builddir=$TMPDIR/profiled \
        --enable-profiling --profiling-detail=toplevel-functions --ghc-options=-rtsopts prodrome-questions

      # The WebAssembly modules. Template Haskell loads shared libraries there.
      export PATH=${wasmToolchain}/bin:$PATH
      mkdir -p $HOME/wasm
      printf 'shared: True\nexecutable-stripping: False\nlibrary-stripping: False\nlibrary-for-ghci: False\n' > $HOME/wasm/config
      CABAL_DIR=$HOME/wasm wasm32-wasi-cabal build --offline --builddir=$TMPDIR/wasm \
        exe:prodrome-conformance todos.wasm questions.wasm again.wasm empty.wasm
      cd ..
    '';
    doCheck = true;
    checkPhase = ''
      wasmtime run --dir . "$(find $TMPDIR/wasm -type f -name prodrome-conformance.wasm)" conformance
    '';
    installPhase = ''
      mkdir -p $out
      cp "$(find $TMPDIR/native -type f -name prodrome-questions)" $out/prodrome-questions
      cp "$(find $TMPDIR/native -type f -name prodrome-again)" $out/prodrome-again
      cp "$(find $TMPDIR/profiled -type f -name prodrome-questions)" $out/prodrome-questions-profiled
      libdir=$(wasm32-wasi-ghc --print-libdir)
      cp "$(find $TMPDIR/wasm -type f -name prodrome-conformance.wasm)" $out/check.wasm
      for module in todos questions again empty; do
        cp "$(find $TMPDIR/wasm -type f -name $module.wasm)" $out/$module.wasm
        node "$libdir/post-link.mjs" -i $out/$module.wasm -o $out/$module.js
      done
      {
        wasm32-wasi-ghc --version | sed 's/.*version /GHC (wasm) /'
        ghc --version | sed 's/.*version /GHC (native) /'
        wasmtime --version
      } > $out/versions
    '';
  };

  # The published Rust module, with the module that wasm-opt reads kept beside
  # it: the size "as linked".
  rustModule = prodrome-wasm.overrideAttrs (old: {
    installPhase = old.installPhase + ''
      wasm-bindgen --target web --out-dir $out/linked --out-name prodrome "$wasm"
    '';
  });

  # `wasm/src/measure.rs`, the program that measures.
  rustMeasure = craneLib.mkCargoDerivation (rustCommon // {
    pname = "prodrome-measure";
    src = rustSrc [ ../../../core/src ../../../dag/src ../../../data/src ../../../declared/src ../../../derive/src ../../../digest/src ../../../json/src ../../../memo/src ../../../nest/src ../../../slot/src ../../../store/src ../../../tags/src ../../../term/src ../../../fpl/src ../../../todo/src ../../../reading/src ../../../wire/src ../../../wasm vectors ];
    inherit cargoArtifacts;
    nativeBuildInputs = [ pkgs.jq ];
    doInstallCargoArtifacts = false;
    buildPhaseCargoCommand = ''
      cargo test --release --locked -p prodrome-wasm --lib --no-run --message-format=json > messages
    '';
    installPhaseCommand = ''
      mkdir -p $out
      cp "$(jq -r 'select(.executable != null and .target.name == "prodrome_wasm") | .executable' messages)" $out/measure
      rustc --version > $out/version
    '';
  });
in
pkgs.runCommand "prodrome-conformance-wasm"
{
  meta.mainProgram = "measure";
} ''
  mkdir -p $out/bin $out/rust
  cp -r ${haskellPrograms} $out/haskell
  cp -r ${rustModule}/web $out/rust/web
  cp ${rustModule}/linked/prodrome_bg.wasm $out/rust/linked.wasm
  cp ${./calls.mjs} $out/calls.mjs
  cp ${./again.mjs} $out/again.mjs
  cp ${./haskell.mjs} $out/haskell.mjs
  cat ${haskellPrograms}/versions ${rustMeasure}/version > $out/versions
  program() {
    cat > $out/bin/$1 <<END
  #!${pkgs.runtimeShell}
  export PRODROME_MEASURE=$out
  export PATH=${lib.makeBinPath (with pkgs; [ nodejs binaryen gzip brotli time coreutils ])}
  exec ${rustMeasure}/measure --ignored --exact $2 --nocapture
  END
    chmod +x $out/bin/$1
  }
  program measure measure::the_measurement
  program measure-again measure::again::the_list_asked_again
''
