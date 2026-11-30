# The fixture `todos-snapshot`

The command line of this repository wrote this store, the store `items`,
with the commands below, and wrote `../todos-snapshot.list.json` with
`prodrome list --json --at 2027-01-10T09:00:00` over it. A second store,
`claims`, was written first and is not kept: no row of `items` needs it,
because a snapshot holds no reference. The commands ran with
`PRODROME_ACTOR=ada`. `init` draws a random nonce, so the commands write
another genesis each time they run, and the objects here are the ones that
the first run wrote.

```console
$ prodrome init claims
$ prodrome init todos-snapshot
$ prodrome --store claims define not "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))" --start-definitions --at 2027-01-04T09:00:00
$ prodrome --store claims define or "Call(definition='not', args=(Conj(terms=(Call(definition='not', args=(Arg(index=0, sort='term'),)), Call(definition='not', args=(Arg(index=1, sort='term'),))), p=0.0),))" --at 2027-01-04T09:00:00
$ prodrome --store claims define claim "Call(definition='or', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='not', args=(Flat(value=Arg(index=1, sort='unit')),))))" --at 2027-01-04T09:00:00
$ prodrome --store claims add claim-9 --body "a claim" --call claim --arg 0.7 --arg 0.4 --at 2027-01-04T09:00:00
$ prodrome --store todos-snapshot add base --body "a todo of this store" --priority 40 --at 2027-01-04T09:00:00
$ prodrome --store todos-snapshot add item-3 --body "the claim as it stands" --snapshot-of claims/claim-9 --at 2027-01-05T09:00:00
$ prodrome --store todos-snapshot add item-4 --body "the claim as it changes" --as claims/claim-9 --at 2027-01-05T09:00:00
$ prodrome --store todos-snapshot add frozen --body "base as it stands" --snapshot-of base --at 2027-01-05T09:00:00
$ prodrome --store todos-snapshot add written --body "a term" --term "Flat(value=0.705)" --at 2027-01-05T09:00:00
$ prodrome --store todos-snapshot revise base --priority 20 --at 2027-01-06T09:00:00
```

The rows, and why each is here:

- `item-3` is the snapshot of `claim-9`, the call `claim(0.7, 0.4)` of the
  other store: its 32-node expansion, with no call. It reads
  0.6535898384862245 with `claims` absent.
- `item-4` follows `claim-9` with a `RefIn`. With `claims` absent it reads
  `∅`, and its line says that it waits on a store not read.
- `frozen` is the snapshot of `base` on 5 January, when `base` read 0.4.
  `base` is revised to 0.2 on 6 January, and `frozen` still reads 0.4.
- `base` reads 0.2 from its revise on.
- `written` is priced by `--term`, and reads 0.705.

`cli/tests/snapshot.rs::a_store_with_snapshots_lists_as_recorded` checks
that the command line gives the recorded answer, and
`wasm/src/defined.rs::the_module_reads_each_snapshot_as_the_command_line`
checks that the WebAssembly module reads each row alike.
